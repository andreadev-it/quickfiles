use gpui::{App, actions};
use crate::structs::StateExtension;

actions!(quickfiles, [ToggleRelativeNumbers]);

pub fn init(cx: &mut App) {
    cx.on_action(toggle_relative_numbers);
}

fn toggle_relative_numbers(_: &ToggleRelativeNumbers, cx: &mut App) {
    cx.update_state(|state, cx| state.toggle_relative_numbers(cx));
}
