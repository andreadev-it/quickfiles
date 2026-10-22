use gpui::{App, actions};
use crate::structs::StateExtension;

actions!(quickfiles, [ToggleSidebar]);

pub fn init(cx: &mut App) {
    cx.on_action(toggle_sidebar);
}

fn toggle_sidebar(_: &ToggleSidebar, cx: &mut App) {
    cx.update_state(|state, cx| state.toggle_sidebar(cx));
}
