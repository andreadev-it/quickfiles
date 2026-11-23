//! The file picker (`ctrl-p`): finds a file or folder anywhere under the
//! current folder by fuzzy matching its path, then opens the folder, or
//! shows the file selected in the folder that contains it.

use std::path::{MAIN_SEPARATOR, PathBuf};
use gpui::{AnyElement, App, AppContext, Entity, FontWeight, ParentElement, SharedString, Styled, Window, actions, div, prelude::*, px};
use quickfiles_core::files::{WalkOptions, WalkedItem};
use crate::structs::ThemeExtension;
use crate::components::{Picker, PickerDelegate, highlighted_text, icon};
use crate::daemon;
use crate::features::fuzzy::{FuzzyMatch, highlight_ranges};
use crate::structs::{StateExtension, TabData};

actions!(quickfiles, [OpenFilePicker]);

/// The files and folders under `root`, which a tab shows.
pub struct FilePicker {
    root: PathBuf,
    tab: Entity<TabData>,
}

impl PickerDelegate for FilePicker {
    type Item = WalkedItem;

    fn title(&self) -> SharedString {
        "Files".into()
    }

    fn match_text(&self, item: &WalkedItem) -> String {
        item.relative_path.to_string_lossy().into_owned()
    }

    fn matches_paths(&self) -> bool {
        true
    }

    /// The name first, then the folder it is in, dimmed.
    fn render_item(&self, item: &WalkedItem, item_match: &FuzzyMatch, _: bool, _: &mut Window, cx: &mut App) -> AnyElement {
        let theme = *cx.theme();
        let path = self.match_text(item);
        let (folder, name) = match path.rfind(MAIN_SEPARATOR) {
            Some(i) => (&path[..i], &path[i + MAIN_SEPARATOR.len_utf8()..]),
            None => ("", path.as_str()),
        };
        let name_start = path.chars().count() - name.chars().count();
        let name_ranges = highlight_ranges(name, &item_match.positions, name_start);
        let folder_ranges = highlight_ranges(folder, &item_match.positions, 0);
        let is_dir = item.is_dir();
        let color = if is_dir { theme.folder_text } else { theme.text };

        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .overflow_hidden()
            .whitespace_nowrap()
            .child(icon(if is_dir { "folder" } else { "file" }).color(color))
            .child(
                div()
                    .flex_none()
                    .text_color(color)
                    .when(is_dir, |el| el.font_weight(FontWeight::BOLD))
                    .child(highlighted_text(name.to_string(), name_ranges, cx))
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .text_size(px(11.0))
                    .text_color(theme.text_muted)
                    .child(highlighted_text(folder.to_string(), folder_ranges, cx))
            )
            .into_any_element()
    }

    /// Opens a folder on its first item, or the folder containing a file with
    /// the file as the current one.
    fn confirm(&mut self, item: &WalkedItem, _: &mut Window, cx: &mut App) {
        let path = self.root.join(&item.relative_path);
        if item.is_dir() {
            self.tab.update(cx, |tab, cx| tab.navigate_to_first_item(path, cx));
            return;
        }
        let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else { return };
        let (folder, name) = (folder.to_path_buf(), name.to_string_lossy().into_owned());
        self.tab.update(cx, |tab, cx| tab.navigate_to_item(folder, Some(name), cx));
    }
}

/// A file picker on the folder of `tab`, which starts looking for the files at once.
pub fn new_file_picker(tab: Entity<TabData>, window: &mut Window, cx: &mut App) -> Entity<Picker<FilePicker>> {
    let root = tab.read(cx).path();
    let state = cx.state();
    let config = state.config.read(cx).file_picker.clone();
    let options = WalkOptions {
        include_hidden: *state.show_hidden.read(cx),
        respect_ignore_files: config.respect_ignore_files,
        excluded_folders: config.excluded_folders,
        max_items: config.max_items,
    };
    let picker = cx.new(|cx| Picker::new(FilePicker { root: root.clone(), tab }, window, cx));

    // The items are shown, and searched, while the daemon is still finding them
    let mut walk = daemon::walk(root, options, cx);
    let weak_picker = picker.downgrade();
    cx.spawn(async move |cx| {
        while let Some(result) = walk.next().await {
            let updated = weak_picker.update(cx, |picker, cx| match result {
                Ok(batch) => {
                    picker.add_items(batch.items, cx);
                    if batch.truncated {
                        let note = format!("Stopped looking after {} items: some are missing", config.max_items);
                        picker.set_note(Some(note.into()), cx);
                    }
                    if batch.done {
                        picker.finish_loading(cx);
                    }
                }
                Err(e) => picker.set_error(format!("Could not read the folder: {e}"), cx),
            });
            // The picker was closed: dropping the walk stops it
            if updated.is_err() {
                break;
            }
        }
    }).detach();
    picker
}
