use gpui::{Action, App};
use schemars::JsonSchema;
use serde::Deserialize;
use crate::features::tabs::TabExtension;
use crate::structs::{AppState, Marker};

/// Remembers the current folder and selection under `letter`.
#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = markers)]
pub struct SetMarker {
    pub letter: char,
}

/// Navigates to the marker saved under `letter`, selecting its item.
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
pub fn init(cx: &mut App) {
    cx.on_action(set_marker);
    cx.on_action(go_to_marker);
    cx.on_action(delete_marker);
}

fn delete_marker(action: &DeleteMarker, cx: &mut App) {
    let markers = cx.global::<AppState>().markers.clone();
    markers.update(cx, |markers, cx| markers.delete(action.letter, cx));
}

fn set_marker(action: &SetMarker, cx: &mut App) {
    let tab = cx.get_cur_tab();
    let tab = tab.read(cx);
    let Some(path) = tab.path() else { return };
    let marker = Marker { path, selected: tab.selected() };
    let markers = cx.global::<AppState>().markers.clone();
    markers.update(cx, |markers, cx| markers.set(action.letter, marker, cx));
}

fn go_to_marker(action: &GoToMarker, cx: &mut App) {
    navigate_to_marker(action.letter, cx);
}

/// Navigates the current tab to the marker saved under `letter`, if any.
pub fn navigate_to_marker(letter: char, cx: &mut App) {
    let markers = cx.global::<AppState>().markers.read(cx);
    let Some(marker) = markers.get(letter).cloned() else {
        return;
    };
    cx.get_cur_tab().update(cx, |tab, cx| tab.navigate_to_item(marker.path, marker.selected, cx));
}
