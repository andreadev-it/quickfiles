use gpui::{Window, actions, prelude::*};
use crate::{components::AppRoot, structs::AppState};

actions!(quickfiles, [ToggleRelativeNumbers]);

pub fn toggle_relative_numbers(_: &mut AppRoot, _: &ToggleRelativeNumbers, _win: &mut Window, cx: &mut Context<AppRoot>) {
    cx.update_global::<AppState, _>(|state, cx| state.toggle_relative_numbers(cx));
}
