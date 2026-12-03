use std::path::PathBuf;
use gpui::{AsyncApp, Context, Entity, IntoElement, ParentElement, Render, Styled, Task, WeakEntity, Window, div};
use quickfiles_core::config::SortOrder;
use quickfiles_core::files::{ItemDetails, QuickItem};
use crate::structs::{Theme, ThemeExtension};
use crate::components::{button, icon};
use crate::features::help::OpenHelp;
use crate::components::current_folder::{CurrentFolder, SelectedItemChanged};
use crate::daemon;
use crate::features::files::{format_date, format_mode, format_size, sort_key_icon};

pub struct StatusBar {
    cur_folder: Entity<CurrentFolder>,
    /// The last details received: until the next answer they may be the previous item's
    details: Option<ItemDetails>,
    /// Replacing it drops the request for the previous item
    inspect_task: Task<()>,
}

impl StatusBar {
    pub fn new(cur_folder: Entity<CurrentFolder>, cx: &mut Context<Self>) -> Self {
        cx.observe(&cur_folder, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&cur_folder, |this, _, SelectedItemChanged(item), cx| {
            this.inspect(item.as_ref(), cx);
        }).detach();
        let selected = cur_folder.read(cx).selected_item(cx);
        let mut view = Self { cur_folder, details: None, inspect_task: Task::ready(()) };
        view.inspect(selected.as_ref(), cx);
        view
    }

    // Asked again on every change, so that permissions changed outside the app show up
    fn inspect(&mut self, item: Option<&QuickItem>, cx: &mut Context<Self>) {
        let Some(item) = item else {
            self.details = None;
            self.inspect_task = Task::ready(());
            cx.notify();
            return;
        };
        let path = item.path.clone();
        self.inspect_task = cx.spawn(async move |this, cx| Self::load_details(this, path, cx).await);
    }

    async fn load_details(this: WeakEntity<Self>, path: PathBuf, cx: &mut AsyncApp) {
        let result = daemon::inspect_item(path, cx).await;
        let _ = this.update(cx, |this, cx| {
            this.details = result.ok();
            cx.notify();
        });
    }
}

impl Render for StatusBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let cur_folder = self.cur_folder.read(cx);
        let item_count = cur_folder.item_count(cx).map(|count| match count {
            1 => "1 item".to_string(),
            count => format!("{count} items"),
        });
        let selection_count = Some(cur_folder.selection_count(cx))
            .filter(|count| *count > 0)
            .map(|count| format!("{count} selected"));
        let sort = cur_folder.sort_order(cx);
        let selected_item = cur_folder.selected_item(cx);
        let details = self.details.as_ref();
        let mode = details.and_then(|details| details.mode).map(format_mode);
        let owner = details
            .map(|details| [details.owner.as_deref(), details.group.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" "))
            .filter(|owner| !owner.is_empty());
        let size = selected_item.as_ref()
            .filter(|item| !item.is_dir())
            .map(|item| format_size(item.size));
        let modified = selected_item.and_then(|item| item.modified).map(format_date);

        div()
            .w_full()
            .flex()
            .flex_row()
            .justify_between()
            .border_t_1()
            .border_color(theme.border)
            .px_1()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(sort_indicator(sort, &theme))
                    .children(size)
                    .children(modified)
                    .children(mode)
                    .children(owner)
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .children(selection_count)
                    .children(item_count)
                    .child(
                        button("statusbar-help")
                            .icon("question-mark")
                            .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenHelp), cx))
                    )
            )
    }
}

fn sort_indicator(sort: SortOrder, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .border_r_1()
        .px_2()
        .border_color(theme.border)
        .child(icon(sort_key_icon(sort.key)))
        .child(icon(if sort.descending { "arrow-down" } else { "arrow-up" }))
}
