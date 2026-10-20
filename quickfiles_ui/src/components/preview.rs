use std::path::PathBuf;
use gpui::{App, Entity, FontWeight, Render, UniformListScrollHandle, Window, div, prelude::*, px};
use crate::colors;
use crate::components::current_folder::{CurrentFolder, SelectedItemChanged};
use crate::components::item_list::{item_list, set_scroll_offset};
use crate::features::files::load_dir;
use crate::features::tabs::TabExtension;
use crate::structs::QuickItem;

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
}

impl Preview {
    pub fn new() -> Self {
        Self {
            content: PreviewContent::Nothing,
            scroll_handle: UniformListScrollHandle::new(),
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
                    Ok(items) => PreviewContent::Folder { path, items: cx.new(|_| items) },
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

        // The current folder may have selected its item already: show it now
        let selected = cur_folder.read(cx).selected_item(cx);
        view.show(selected, cx);

        cx.subscribe(cur_folder, |this: &mut Preview, _, evt: &SelectedItemChanged, cx| {
            this.show(evt.0.clone(), cx);
        }).detach();

        view
    })
}
