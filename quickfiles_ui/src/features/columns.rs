use gpui::{App, actions};
use crate::structs::StateExtension;

actions!(quickfiles, [ToggleSizeColumn, ToggleDateColumn]);

pub fn init(cx: &mut App) {
    cx.on_action(toggle_size_column);
    cx.on_action(toggle_date_column);
}

fn toggle_size_column(_: &ToggleSizeColumn, cx: &mut App) {
    cx.update_state(|state, cx| state.toggle_size_column(cx));
}

fn toggle_date_column(_: &ToggleDateColumn, cx: &mut App) {
    cx.update_state(|state, cx| state.toggle_date_column(cx));
}
