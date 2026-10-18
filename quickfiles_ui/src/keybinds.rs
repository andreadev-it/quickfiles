use gpui::{App, KeyBinding};
use crate::components::current_folder::{self, GoToParent, JumpBack, JumpForward, Open, SelectNext, SelectPrev};
use crate::features::tabs::{NextTab, AddTab, CloseTab, PrevTab};

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-t", AddTab, None),
        KeyBinding::new("t n", AddTab, None),
        KeyBinding::new("t c", CloseTab, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("g t", NextTab, None),
        KeyBinding::new("g T", PrevTab, None),
        KeyBinding::new("j", SelectNext, Some(current_folder::KEY_CONTEXT)),
        KeyBinding::new("down", SelectNext, Some(current_folder::KEY_CONTEXT)),
        KeyBinding::new("k", SelectPrev, Some(current_folder::KEY_CONTEXT)),
        KeyBinding::new("up", SelectPrev, Some(current_folder::KEY_CONTEXT)),
        KeyBinding::new("h", GoToParent, Some(current_folder::KEY_CONTEXT)),
        KeyBinding::new("l", Open, Some(current_folder::KEY_CONTEXT)),
        KeyBinding::new("ctrl-o", JumpBack, Some(current_folder::KEY_CONTEXT)),
        KeyBinding::new("ctrl-i", JumpForward, Some(current_folder::KEY_CONTEXT)),
    ]);
}
