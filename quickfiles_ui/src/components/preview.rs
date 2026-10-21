use std::path::PathBuf;
use gpui::{App, Entity, FontWeight, Render, Subscription, UniformListScrollHandle, Window, div, prelude::*, px};
use crate::colors;
use crate::components::current_folder::{CurrentFolder, SelectedItemChanged};
use crate::components::item_list::{item_list, set_scroll_offset};
use quickfiles_core::files::{QuickItem, load_dir};
use crate::features::files::sort_items;
use crate::features::tabs::TabExtension;
use crate::structs::{AppState, TabEvent};

/// What the preview shows for the selected item.
enum PreviewContent {
    /// No item is selected
    Nothing,
    /// A file: its preview is not implemented yet
    File,
    Folder { path: PathBuf, items: Entity<Vec<QuickItem>> },
    UnreadableFolder { path: PathBuf, error: String },
}

/// Preview of the selected item: the children of a folder, or an empty
/// panel for files.
pub struct Preview {
    content: PreviewContent,
    scroll_handle: UniformListScrollHandle,
    /// Subscription to the current tab, for its sort order
    tab_sub: Option<Subscription>,
}

impl Preview {
    pub fn new() -> Self {
        Self {
            content: PreviewContent::Nothing,
            scroll_handle: UniformListScrollHandle::new(),
            tab_sub: None,
        }
    }

    // Follows the current tab, whose sort order applies to the shown folder.
    // Replacing the subscription drops the one on the previous tab.
    fn watch_cur_tab(&mut self, cx: &mut Context<Self>) {
        let tab = cx.get_cur_tab();
        self.sort_shown_folder(cx);
        self.tab_sub = Some(cx.subscribe(&tab, |this: &mut Preview, _, evt, cx| {
            if *evt == TabEvent::SortChanged {
                this.sort_shown_folder(cx);
            }
        }));
    }

    /// Sorts the items of the shown folder by the current tab's order.
    fn sort_shown_folder(&mut self, cx: &mut Context<Self>) {
        if let PreviewContent::Folder { items, .. } = &self.content {
            let order = cx.get_cur_tab().read(cx).sort();
            items.update(cx, |items, _| sort_items(items, &order));
            cx.notify();
        }
    }

    /// Shows `item`. A folder is read again only when it differs from the
    /// one already shown.
    pub fn show(&mut self, item: Option<QuickItem>, cx: &mut Context<Self>) {
        let content = match item {
            None => PreviewContent::Nothing,
            Some(item) if !item.is_dir() => PreviewContent::File,
            Some(QuickItem { path, .. }) => {
                if self.shown_folder() == Some(&path) {
                    return;
                }
                set_scroll_offset(&self.scroll_handle, px(0.0));
                match load_dir(&path) {
                    Ok(mut items) => {
                        sort_items(&mut items, &cx.get_cur_tab().read(cx).sort());
                        PreviewContent::Folder { path, items: cx.new(|_| items) }
                    },
                    Err(e) => PreviewContent::UnreadableFolder { path, error: e.to_string() },
                }
            }
        };
        self.content = content;
        cx.notify();
    }

    fn shown_folder(&self) -> Option<&PathBuf> {
        match &self.content {
            PreviewContent::Folder { path, .. } | PreviewContent::UnreadableFolder { path, .. } => Some(path),
            PreviewContent::Nothing | PreviewContent::File => None,
        }
    }
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = div()
            .flex()
            .flex_col()
            .flex_grow_1()
            .flex_basis(px(0.0));

        match &self.content {
            PreviewContent::Nothing | PreviewContent::File => panel,
            PreviewContent::UnreadableFolder { error, .. } => panel.child(
                div()
                    .bg(colors::BACKGROUND_MARK)
                    .child(error.clone())
            ),
            PreviewContent::Folder { items, .. } => {
                let selection = cx.get_cur_tab().read(cx).selection().clone();
                
                panel.when(items.read(cx).is_empty(), |el| el.child(
                    div().font_weight(FontWeight::BOLD).child("This folder is empty")
                ))
                .child(
                    item_list("preview_files", items.clone())
                        .selection(selection)
                        .track_scroll(&self.scroll_handle)
                )
            }
        }
    }
}

/// Creates the preview of the item selected in `cur_folder`, and keeps it updated.
pub fn preview_view(cur_folder: &Entity<CurrentFolder>, cx: &mut App) -> Entity<Preview> {
    cx.new(|cx| {
        let mut view = Preview::new();
        view.watch_cur_tab(cx);

        // The current folder may have selected its item already: show it now
        let selected = cur_folder.read(cx).selected_item(cx);
        view.show(selected, cx);

        cx.subscribe(cur_folder, |this: &mut Preview, _, evt: &SelectedItemChanged, cx| {
            this.show(evt.0.clone(), cx);
        }).detach();

        let cur_tab_id = cx.global::<AppState>().curtab.clone();
        cx.observe(&cur_tab_id, |this: &mut Preview, _, cx| {
            this.watch_cur_tab(cx);
        }).detach();

        view
    })
}
