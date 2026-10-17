use std::{env::home_dir, path::PathBuf};
use gpui::{App, Entity, Window, actions, prelude::*};
use itertools::Itertools;
use uuid::Uuid;
use crate::{components::AppRoot, structs::{AppState, TabData}};

actions!(quickfiles, [AddTab, NextTab, PrevTab, CloseTab]);

pub trait TabExtension {
    fn add_tab(&mut self, path: Option<PathBuf>) -> Entity<TabData>;
    fn change_cur_path(&mut self, path: Option<PathBuf>);
    fn get_cur_tab(&self) -> Entity<TabData>;
    fn set_cur_tab(&mut self, tab_id: &Uuid);
    // fn get_tab_list(&self) -> Vec<Entity<TabData>>;
}

impl TabExtension for App {
    fn add_tab(&mut self, path: Option<PathBuf>) -> Entity<TabData> {
        let tab = self.update_global::<AppState, _>(|state, cx| {
            let cloned_path = path.clone();
            let tab = cx.new(|_| TabData::new(cloned_path));
            state.add_tab(path, cx);
            tab.clone()
        });
        tab
    }

    fn change_cur_path(&mut self, path: Option<PathBuf>) {
        self.update_global::<AppState, _>(|state, cx| {
            state.cur_tab(cx).update(cx, |tab, cx| {
                tab.path = path;
                cx.notify();
            })
        })
    }

    fn get_cur_tab(&self) -> Entity<TabData> {
        let state = self.global::<AppState>();
        state.cur_tab(self)
    }

    fn set_cur_tab(&mut self, tab_id: &Uuid) {
        self.update_global::<AppState, _>(|state, cx| {
            state.curtab.update(cx, |id, cx| {
                id.clone_from(tab_id);
                cx.notify();
            })
        });
    }
}

pub fn add_tab(_: &mut AppRoot, _: &AddTab, _win: &mut Window, cx: &mut Context<AppRoot>) {
    cx.update_global::<AppState, _>(|state, cx| {
        let path = home_dir().unwrap();
        state.add_tab(Some(path), cx);
    });

    cx.notify();
}

pub fn next_tab(_: &mut AppRoot, _: &NextTab, _win: &mut Window, cx: &mut Context<AppRoot>) {
    cx.update_global::<AppState, ()>(|state, cx| {
        let cur_id = state.curtab.read(cx);
        let cur_idx = state.tabs
            .iter()
            .map(|tab| tab.read(cx))
            .find_position(|t| t.id.eq(cur_id))
            .unwrap();
        let next_idx = (cur_idx.0 + 1) % state.tabs.len();
        let next_id = state.tabs[next_idx].read(cx).id.clone();
        
        state.curtab.update(cx, |index, cx| {
            *index = next_id;
            cx.notify();
        });
    });
    
    cx.notify();
}

pub fn prev_tab(_: &mut AppRoot, _: &PrevTab, _win: &mut Window, cx: &mut Context<AppRoot>) {
    cx.update_global::<AppState, ()>(|state, cx| {
        let cur_id = state.curtab.read(cx);
        let cur_idx = state.tabs
            .iter()
            .map(|tab| tab.read(cx))
            .find_position(|t| t.id.eq(cur_id))
            .unwrap();
        let prev_idx = if cur_idx.0 == 0 {
            state.tabs.len() - 1
        } else {
            cur_idx.0 - 1
        };
        let prev_id = state.tabs[prev_idx].read(cx).id.clone();
        
        state.curtab.update(cx, |index, cx| {
            *index = prev_id;
            cx.notify();
        });
    });
    
    cx.notify();
}

pub fn close_tab(_: &mut AppRoot, _: &CloseTab, _win: &mut Window, cx: &mut Context<AppRoot>) {
    // cx.update_global::<AppState, _>(|state, cx| {
    //     let index = *state.curtab.read(cx);
    //     let tabs_len = state.tabs.len();
        
    //     if index >= state.tabs.len() {
    //         println!("Cannot close tab: index out of bounds");
    //         return;
    //     }

    //     if tabs_len == 1 {
    //         println!("Cannot close last tab");
    //         return;
    //     }
        
    //     state.tabs.remove(index);
    // });
    
    // cx.notify();
}
