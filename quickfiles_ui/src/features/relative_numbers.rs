use gpui::{App, BorrowAppContext, actions};
use crate::structs::AppState;

actions!(quickfiles, [ToggleRelativeNumbers]);

pub fn init(cx: &mut App) {
    cx.on_action(toggle_relative_numbers);
}

fn toggle_relative_numbers(_: &ToggleRelativeNumbers, cx: &mut App) {
    cx.update_global::<AppState, _>(|state, cx| state.toggle_relative_numbers(cx));
}
