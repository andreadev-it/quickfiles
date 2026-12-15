//! The folder picker (`ctrl-space`): jumps to one of the folders the user
//! goes to, those visited most often and most recently first, like zoxide.
//! The daemon keeps them, counting the folders the tabs go to.

use std::env::home_dir;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};
use gpui::{AnyElement, App, AppContext, Entity, FontWeight, ParentElement, SharedString, Styled, Window, actions, div, prelude::*};
use crate::components::{AfterAction, OrderStrategy, Picker, PickerAction, PickerDelegate, highlighted_text, icon, secondary_text};
use crate::daemon;
use crate::features::fuzzy::{FuzzyMatch, MatchOn, highlight_ranges};
use crate::features::tabs::TabExtension;
use crate::structs::{TabData, ThemeExtension};

actions!(quickfiles, [OpenFolderPicker]);

actions!(folder_picker, [
    /// Removes the folder under the cursor from the frequent folders
    Forget,
]);

const KEY_CONTEXT: &str = "FolderPicker";

/// The frequent folders, to go to one in `tab`.
pub struct FolderPicker {
    tab: Entity<TabData>,
}

impl PickerDelegate for FolderPicker {
    type Item = PathBuf;

    fn title(&self) -> SharedString {
        "Folders".into()
    }

    fn match_text(&self, path: &PathBuf) -> String {
        path.to_string_lossy().into_owned()
    }

    fn match_on(&self) -> MatchOn {
        MatchOn::PathSegments
    }

    // The daemon's order is the best first: typing only narrows it
    fn order_strategy(&self) -> OrderStrategy {
        OrderStrategy::Preserve
    }

    fn key_context(&self) -> Option<&'static str> {
        Some(KEY_CONTEXT)
    }

    fn actions(&self) -> Vec<PickerAction<Self>> {
        vec![PickerAction {
            label: "Forget",
            action: Box::new(Forget),
            run: |_, path, _, cx| {
                daemon::forget_folder(path.clone(), cx);
                AfterAction::RemoveItem
            },
        }]
    }

    /// The name, then the folder it is in, dimmed, with "~" for the home folder.
    fn render_item(&self, path: &PathBuf, item_match: &FuzzyMatch, _: bool, _: &mut Window, cx: &mut App) -> AnyElement {
        let theme = *cx.theme();
        let text = self.match_text(path);
        let name_start = text.rfind(MAIN_SEPARATOR).map_or(0, |i| i + MAIN_SEPARATOR.len_utf8());
        let (parent, name) = text.split_at(name_start);
        let name_offset = parent.chars().count();
        let name_ranges = highlight_ranges(name, &item_match.positions, name_offset);
        let (parent, parent_positions) = shorten_home(parent, &item_match.positions, home_dir().as_deref());
        let parent_ranges = highlight_ranges(&parent, &parent_positions, 0);

        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .overflow_hidden()
            .whitespace_nowrap()
            .child(icon("folder").color(theme.folder_text))
            .child(
                div()
                    .flex_none()
                    .text_color(theme.folder_text)
                    .font_weight(FontWeight::BOLD)
                    .child(highlighted_text(name.to_string(), name_ranges, cx))
            )
            .child(
                secondary_text(&theme)
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(highlighted_text(parent, parent_ranges, cx))
            )
            .into_any_element()
    }

    fn confirm(&mut self, path: &PathBuf, _: &mut Window, cx: &mut App) {
        // The selection is the one the tab remembers for the folder
        let path = path.clone();
        self.tab.update(cx, |tab, cx| tab.navigate_to_item(path, None, cx));
    }
}

/// `parent` with the home folder at its start written "~", and the character
/// `positions` of the whole path moved to match it. The positions inside the
/// home folder itself are left out.
fn shorten_home(parent: &str, positions: &[u32], home: Option<&Path>) -> (String, Vec<u32>) {
    let home = home.map(|home| home.to_string_lossy().into_owned());
    let rest = home.as_deref().filter(|home| !home.is_empty()).and_then(|home| {
        let rest = parent.strip_prefix(home)?;
        // "/home/me" is not the home of "/home/meg"
        (rest.is_empty() || rest.starts_with(MAIN_SEPARATOR)).then_some((home.chars().count(), rest))
    });
    let Some((home_len, rest)) = rest else {
        return (parent.to_string(), positions.to_vec());
    };
    let moved = positions
        .iter()
        .filter(|&&position| position as usize >= home_len)
        .map(|&position| position - home_len as u32 + 1)
        .collect();
    (format!("~{rest}"), moved)
}

/// A folder picker for the current tab. The folders arrive from the daemon,
/// without the tab's own folder.
pub fn new_folder_picker(window: &mut Window, cx: &mut App) -> Entity<Picker<FolderPicker>> {
    let tab = cx.get_cur_tab();
    let current = tab.read(cx).path();
    let picker = cx.new(|cx| Picker::new(FolderPicker { tab }, window, cx));
    let weak_picker = picker.downgrade();
    cx.spawn(async move |cx| {
        let result = daemon::frequent_folders(cx).await;
        let _ = weak_picker.update(cx, |picker, cx| match result {
            Ok(mut folders) => {
                folders.retain(|folder| *folder != current);
                picker.add_items(folders, cx);
                picker.finish_loading(cx);
            }
            Err(e) => picker.set_error(format!("Could not get the folders: {e}"), cx),
        });
    }).detach();
    picker
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn the_home_folder_becomes_a_tilde() {
        // "/home/me/Projects/" then the name: "e" at 6, "P" at 9
        let (parent, positions) = shorten_home("/home/me/Projects/", &[6, 9, 10], Some(Path::new("/home/me")));
        assert_eq!(parent, "~/Projects/");
        assert_eq!(positions, [2, 3]);
    }

    #[cfg(unix)]
    #[test]
    fn only_the_whole_home_folder_is_shortened() {
        let (parent, positions) = shorten_home("/home/meg/", &[1], Some(Path::new("/home/me")));
        assert_eq!(parent, "/home/meg/");
        assert_eq!(positions, [1]);
        assert_eq!(shorten_home("/home/me/", &[], Some(Path::new("/home/me"))).0, "~/");
        assert_eq!(shorten_home("/srv/", &[], None).0, "/srv/");
    }
}
