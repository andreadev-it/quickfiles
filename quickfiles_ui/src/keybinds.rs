use gpui::{App, KeyBinding};
use crate::features::tabs::{NextTab, AddTab, CloseTab, PrevTab};

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-t", AddTab, None),
        KeyBinding::new("t n", AddTab, None),
        KeyBinding::new("t c", CloseTab, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("g t", NextTab, None),
        KeyBinding::new("g T", PrevTab, None),
    ]);
}
