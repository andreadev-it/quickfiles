use std::path::Path;
use gpui::{App, Entity, FontWeight, Render, Subscription, UniformListScrollHandle, Window, div, prelude::*, px};
use crate::colors;
use crate::components::current_folder::{CurrentFolder, SelectedItemChanged};
use crate::components::item_list::{item_list, set_scroll_offset};
use quickfiles_core::files::QuickItem;
use crate::features::files::sort_items;
use crate::features::tabs::TabExtension;
use crate::structs::{AppState, Folder, FolderContent, TabEvent, load_folder};

/// What the preview shows for the selected item.
enum PreviewContent {
    /// No item is selected
    Nothing,
    /// A file: its preview is not implemented yet
    File,
    Folder {
        folder: Entity<Folder>,
        /// The items of `folder` sorted by the tab's order: a view of the
        /// folder, rebuilt when it or the order changes
        items: Entity<Vec<QuickItem>>,
        /// Redraws the items when the folder changes
        _folder_sub: Subscription,
    },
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
        self.rebuild_items(cx);
        self.tab_sub = Some(cx.subscribe(&tab, |this: &mut Preview, _, evt, cx| {
            if *evt == TabEvent::SortChanged {
                this.rebuild_items(cx);
            }
        }));
    }

    /// Rebuilds the items of the shown folder in the current tab's order.
    fn rebuild_items(&mut self, cx: &mut Context<Self>) {
        if let PreviewContent::Folder { folder, items, .. } = &self.content {
            let mut sorted = folder.read(cx).items().to_vec();
            sort_items(&mut sorted, &cx.get_cur_tab().read(cx).sort());
            items.update(cx, |items, _| *items = sorted);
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
                if self.shown_folder(cx) == Some(path.as_path()) {
                    return;
                }
                set_scroll_offset(&self.scroll_handle, px(0.0));
                let folder = load_folder(path, cx);
                PreviewContent::Folder {
                    _folder_sub: cx.observe(&folder, |this: &mut Preview, _, cx| this.rebuild_items(cx)),
                    folder,
                    items: cx.new(|_| vec![]),
                }
            }
        };
        self.content = content;
        self.rebuild_items(cx);
        cx.notify();
    }

    fn shown_folder<'a>(&'a self, cx: &'a App) -> Option<&'a Path> {
        match &self.content {
            PreviewContent::Folder { folder, .. } => Some(folder.read(cx).path()),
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
            PreviewContent::Folder { folder, items, .. } => {
                let folder = folder.read(cx);
                if let Some(error) = folder.error() {
                    return panel.child(
                        div()
                            .bg(colors::BACKGROUND_MARK)
                            .child(error.to_string())
                    );
                }
                // While loading the folder is not empty yet
                let is_empty = matches!(folder.content(), FolderContent::Loaded(items) if items.is_empty());
                let selection = cx.get_cur_tab().read(cx).selection().clone();

                panel.when(is_empty, |el| el.child(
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
