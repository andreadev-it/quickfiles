use gpui::{App, actions};
use crate::structs::StateExtension;

actions!(quickfiles, [ToggleHiddenFiles]);

pub fn init(cx: &mut App) {
    cx.on_action(toggle_hidden_files);
}

fn toggle_hidden_files(_: &ToggleHiddenFiles, cx: &mut App) {
    cx.update_state(|state, cx| state.toggle_hidden(cx));
}
