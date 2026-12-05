use std::path::PathBuf;
use gpui::{AppContext, AsyncApp, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Point, Render, Styled, Subscription, Task, WeakEntity, Window, div};
use quickfiles_core::config::SortOrder;
use quickfiles_core::files::{ItemDetails, QuickItem};
use quickfiles_core::protocol::JobStatus;
use crate::structs::{Theme, ThemeExtension};
use crate::components::{OperationsDismissed, OperationsPopup, ProgressRing, button, icon};
use crate::features::operations::jobs_percent;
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
    /// The file operations running, from every window
    jobs: Entity<Vec<JobStatus>>,
    operations: Option<OpenOperations>,
    /// Where the press that closed the operations was: the same press on the
    /// indicator must not open them again
    closed_at: Option<Point<Pixels>>,
}

/// The popup of the operations, while open.
struct OpenOperations {
    popup: Entity<OperationsPopup>,
    /// Focused again when the popup closes
    previous_focus: Option<FocusHandle>,
    _dismissed: Subscription,
}

impl StatusBar {
    pub fn new(cur_folder: Entity<CurrentFolder>, cx: &mut Context<Self>) -> Self {
        cx.observe(&cur_folder, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&cur_folder, |this, _, SelectedItemChanged(item), cx| {
            this.inspect(item.as_ref(), cx);
        }).detach();
        let jobs = daemon::jobs(cx);
        cx.observe(&jobs, |_, _, cx| cx.notify()).detach();
        let selected = cur_folder.read(cx).selected_item(cx);
        let mut view = Self {
            cur_folder,
            details: None,
            inspect_task: Task::ready(()),
            jobs,
            operations: None,
            closed_at: None,
        };
        view.inspect(selected.as_ref(), cx);
        view
    }

    /// Shows the operations running above the status bar, focused, or hides them.
    pub fn toggle_operations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.operations.is_some() {
            self.close_operations(window, cx);
            return;
        }
        let popup = cx.new(|cx| OperationsPopup::new(window, cx));
        let previous_focus = window.focused(cx);
        window.focus(&popup.focus_handle(cx), cx);
        self.operations = Some(OpenOperations {
            _dismissed: cx.subscribe_in(&popup, window, |this, _, _: &OperationsDismissed, window, cx| this.close_operations(window, cx)),
            popup,
            previous_focus,
        });
        cx.notify();
    }

    /// Hides the operations; the focus goes back where it was, unless it has
    /// already moved elsewhere, like to an item clicked.
    fn close_operations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.operations.take() else { return };
        if open.popup.focus_handle(cx).contains_focused(window, cx)
            && let Some(previous) = open.previous_focus
        {
            window.focus(&previous, cx);
        }
        cx.notify();
    }

    /// The progress of the operations, faded while there are none, and their
    /// popup when open, which a press anywhere else closes.
    fn render_operations(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let jobs = self.jobs.read(cx);
        let indicator = div()
            .id("statusbar-operations")
            .flex()
            .items_center()
            .px_1()
            .child(ProgressRing::new(jobs_percent(jobs)).disabled(jobs.is_empty()))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &MouseDownEvent, window, cx| {
                if this.closed_at.take() != Some(event.position) {
                    this.toggle_operations(window, cx);
                }
            }));
        let popup = self.operations.as_ref().map(|open| {
            div()
                .absolute()
                .bottom_full()
                .right_0()
                .mb_1()
                .occlude()
                .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.closed_at = Some(event.position);
                    this.close_operations(window, cx);
                }))
                .child(open.popup.clone())
        });
        div()
            .relative()
            .child(indicator)
            .children(popup)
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
                    .child(self.render_operations(cx))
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
