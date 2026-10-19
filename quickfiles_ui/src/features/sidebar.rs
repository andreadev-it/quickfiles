use gpui::{Window, actions, prelude::*};
use crate::{components::AppRoot, structs::AppState};

actions!(quickfiles, [ToggleSidebar]);

pub fn toggle_sidebar(_: &mut AppRoot, _: &ToggleSidebar, _win: &mut Window, cx: &mut Context<AppRoot>) {
    cx.update_global::<AppState, _>(|state, cx| state.toggle_sidebar(cx));
}
