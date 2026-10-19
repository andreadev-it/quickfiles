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

/// Markers are app-wide, so their actions are handled globally.
pub fn init(cx: &mut App) {
    cx.on_action(set_marker);
    cx.on_action(go_to_marker);
}

fn set_marker(action: &SetMarker, cx: &mut App) {
    let tab = cx.get_cur_tab();
    let tab = tab.read(cx);
    let Some(path) = tab.path() else { return };
    let marker = Marker { path, selected: tab.selected() };
    cx.global_mut::<AppState>().markers.insert(action.letter, marker);
}

fn go_to_marker(action: &GoToMarker, cx: &mut App) {
    let Some(marker) = cx.global::<AppState>().markers.get(&action.letter).cloned() else {
        return;
    };
    cx.get_cur_tab().update(cx, |tab, cx| tab.navigate_to_item(marker.path, marker.selected, cx));
}
