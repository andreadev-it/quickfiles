use std::path::PathBuf;
use gpui::{Action, AnyElement, App, AppContext, Entity, IntoElement, ParentElement, SharedString, Styled, Window, actions, div};
use quickfiles_core::protocol::AppEvent;
use schemars::JsonSchema;
use serde::Deserialize;
use crate::daemon;
use crate::features::devices::{device_index, navigate_to_device};
use crate::features::tabs::TabExtension;
use crate::components::{Picker, PickerDelegate, highlighted_text, icon, secondary_text};
use crate::features::fuzzy::{FuzzyMatch, highlight_ranges};
use crate::features::toasts::{ToastExtension, item_name};
use crate::structs::{Marker, MarkerAdded, StateExtension, ThemeExtension, Toast};

actions!(quickfiles, [OpenMarkerPicker]);

/// Marks the current folder, under `letter` or without a letter.
#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = markers)]
pub struct AddMarker {
    #[serde(default)]
    pub letter: Option<char>,
}

/// Navigates to the marker saved under `letter`, or to the device of a digit.
#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = markers)]
pub struct GoToMarker {
    pub letter: char,
}

/// Deletes the marker saved under `letter`.
#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = markers)]
pub struct DeleteMarker {
    pub letter: char,
}

/// Markers are app-wide, so their actions are handled globally.
/// Another window that changes them has them read again here.
pub fn init(cx: &mut App) {
    cx.on_action(add_marker_action);
    cx.on_action(go_to_marker);
    cx.on_action(delete_marker);
    daemon::on_event(cx, |event, cx| {
        if event == AppEvent::MarkersChanged {
            let markers = cx.state().markers.clone();
            markers.update(cx, |markers, cx| markers.reload(cx));
        }
    });
}

fn delete_marker(action: &DeleteMarker, cx: &mut App) {
    let markers = cx.state().markers.clone();
    markers.update(cx, |markers, cx| {
        if let Some(id) = markers.by_letter(action.letter).map(|marker| marker.id) {
            markers.remove(id, cx);
        }
    });
}

fn add_marker_action(action: &AddMarker, cx: &mut App) {
    let path = cx.get_cur_tab().read(cx).path();
    add_marker(action.letter, path, cx);
}

/// Marks `path`, under `letter` or without one, telling when a folder
/// marked without a letter already had a marker.
pub fn add_marker(letter: Option<char>, path: PathBuf, cx: &mut App) {
    let markers = cx.state().markers.clone();
    let added = markers.update(cx, |markers, cx| markers.add(letter, path.clone(), cx));
    if let Some(MarkerAdded::AlreadyMarked(_)) = added {
        cx.toast(Toast::info(format!("{} already has a marker", item_name(&path))));
    }
}

fn go_to_marker(action: &GoToMarker, cx: &mut App) {
    match device_index(action.letter) {
        Some(index) => navigate_to_device(index, cx),
        None => navigate_to_marker(action.letter, cx),
    }
}

/// Navigates the current tab to the marker saved under `letter`, if any.
pub fn navigate_to_marker(letter: char, cx: &mut App) {
    let markers = cx.state().markers.read(cx);
    if let Some(path) = markers.get(letter).cloned() {
        open_marker(path, cx);
    }
}

/// Navigates the current tab to a marker's folder.
pub fn open_marker(path: PathBuf, cx: &mut App) {
    // The selection is the one the tab remembers for the folder
    cx.get_cur_tab().update(cx, |tab, cx| tab.navigate_to_item(path, None, cx));
}

/// The markers, to go to one by its name.
pub struct MarkerPicker;

impl PickerDelegate for MarkerPicker {
    type Item = Marker;

    fn title(&self) -> SharedString {
        "Markers".into()
    }

    fn match_text(&self, marker: &Marker) -> String {
        marker.name()
    }

    /// The name, then the whole path, dimmed.
    fn render_item(&self, marker: &Marker, item_match: &FuzzyMatch, _: bool, _: &mut Window, cx: &mut App) -> AnyElement {
        let name = marker.name();
        let ranges = highlight_ranges(&name, &item_match.positions, 0);
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .overflow_hidden()
            .whitespace_nowrap()
            .child(icon(marker.icon_name().to_string()))
            .child(div().flex_none().child(highlighted_text(name, ranges, cx)))
            .child(
                secondary_text(cx.theme())
                    .flex_1()
                    // Without it the path never shrinks below its own width, so the ellipsis never appears
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis_middle()
                    .child(marker.path.to_string_lossy().into_owned())
            )
            .into_any_element()
    }

    fn confirm(&mut self, marker: &Marker, _: &mut Window, cx: &mut App) {
        open_marker(marker.path.clone(), cx);
    }
}

pub fn new_marker_picker(window: &mut Window, cx: &mut App) -> Entity<Picker<MarkerPicker>> {
    let markers = cx.state().markers.read(cx).iter().cloned().collect();
    cx.new(|cx| Picker::with_items(MarkerPicker, markers, window, cx))
}
