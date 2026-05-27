use std::env::home_dir;
use gpui::{App, Window, actions, prelude::*};
use crate::{components::AppRoot, structs::AppState};

actions!(quickfiles, [AddTab, NextTab, PrevTab, CloseTab]);

pub fn add_tab(_: &mut AppRoot, _: &AddTab, _win: &mut Window, cx: &mut Context<AppRoot>) {
    cx.update_global::<AppState, _>(|state, cx| {
        let path = home_dir().unwrap();
        state.add_tab(path, cx);
    });

    cx.notify();
}

pub fn next_tab(_: &mut AppRoot, _: &NextTab, _win: &mut Window, cx: &mut Context<AppRoot>) {
    cx.update_global::<AppState, ()>(|state, cx| {
        state.curtab.update(cx, |index, _| {
            *index = (*index + 1) % state.tabs.len();
        });
    });
    
    cx.notify();
}

pub fn prev_tab(_: &mut AppRoot, _: &PrevTab, _win: &mut Window, cx: &mut Context<AppRoot>) {
    cx.update_global::<AppState, ()>(|state, cx| {
        state.curtab.update(cx, |index, _| {
            *index = (*index + state.tabs.len() - 1) % state.tabs.len();
        });
    });
    
    cx.notify();
}

pub fn close_tab(_: &mut AppRoot, _: &CloseTab, _win: &mut Window, cx: &mut Context<AppRoot>) {
    cx.update_global::<AppState, _>(|state, cx| {
        let index = *state.curtab.read(cx);
        let tabs_len = state.tabs.len();
        
        if index >= state.tabs.len() {
            println!("Cannot close tab: index out of bounds");
            return;
        }

        if tabs_len == 1 {
            println!("Cannot close last tab");
            return;
        }
        
        state.tabs.remove(index);
    });
    
    cx.notify();
}
