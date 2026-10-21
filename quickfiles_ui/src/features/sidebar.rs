use gpui::{App, BorrowAppContext, actions};
use crate::structs::AppState;

actions!(quickfiles, [ToggleSidebar]);

pub fn init(cx: &mut App) {
    cx.on_action(toggle_sidebar);
}

fn toggle_sidebar(_: &ToggleSidebar, cx: &mut App) {
    cx.update_global::<AppState, _>(|state, cx| state.toggle_sidebar(cx));
}
