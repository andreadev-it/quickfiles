use std::path::PathBuf;
use quickfiles_core::paths::expand_home;
use gpui::{Action, App, BorrowAppContext, Entity, actions};
use schemars::JsonSchema;
use serde::Deserialize;
use uuid::Uuid;
use crate::structs::{AppState, TabData};

actions!(quickfiles, [AddTab, NextTab, PrevTab, CloseTab]);

/// Navigates the current tab to `path`. A leading "~" stands for the home
/// folder, and a relative path starts from the tab's current folder.
#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = quickfiles)]
pub struct NavigateTo {
    pub path: String,
}

/// Shortcuts to the tabs of `AppState` from any context. The logic stays
/// in `AppState`: these only reach it.
pub trait TabExtension {
    fn change_cur_path(&mut self, path: PathBuf);
    fn get_cur_tab(&self) -> Entity<TabData>;
    fn set_cur_tab(&mut self, tab_id: &Uuid);
}

impl TabExtension for App {
    fn change_cur_path(&mut self, path: PathBuf) {
        self.get_cur_tab().update(self, |tab, cx| tab.navigate_to(path, cx));
    }

    fn get_cur_tab(&self) -> Entity<TabData> {
        self.global::<AppState>().cur_tab(self)
    }

    fn set_cur_tab(&mut self, tab_id: &Uuid) {
        self.update_global::<AppState, _>(|state, cx| state.set_cur_tab(*tab_id, cx));
    }
}

/// Tabs are app-wide, so their actions are handled globally.
pub fn init(cx: &mut App) {
    cx.on_action(add_tab);
    cx.on_action(next_tab);
    cx.on_action(prev_tab);
    cx.on_action(close_tab);
    cx.on_action(navigate_to);
}

fn add_tab(_: &AddTab, cx: &mut App) {
    cx.update_global::<AppState, _>(|state, cx| {
        let path = state.config.read(cx).start_folder();
        state.add_tab(path, cx);
    });
}

fn next_tab(_: &NextTab, cx: &mut App) {
    cx.update_global::<AppState, _>(|state, cx| state.select_tab_by_offset(1, cx));
}

fn prev_tab(_: &PrevTab, cx: &mut App) {
    cx.update_global::<AppState, _>(|state, cx| state.select_tab_by_offset(-1, cx));
}

fn navigate_to(action: &NavigateTo, cx: &mut App) {
    let tab = cx.get_cur_tab();
    let path = tab.read(cx).path().join(expand_home(&action.path));
    tab.update(cx, |tab, cx| tab.navigate_to(path, cx));
}

/// Closes the current tab (see `AppState::remove_tab`).
fn close_tab(_: &CloseTab, cx: &mut App) {
    cx.update_global::<AppState, _>(|state, cx| {
        let cur_id = *state.curtab.read(cx);
        state.remove_tab(&cur_id, cx);
    });
}
