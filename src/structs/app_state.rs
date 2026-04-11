use std::path::PathBuf;
use gpui::{App, AppContext, Context, Entity, Global};
use crate::structs::TabData;

pub struct AppState {
    pub tabs: Vec<Entity<TabData>>,
    pub curtab: Entity<usize>
}

impl Global for AppState {}

impl AppState {
    pub fn new(cx: &mut App) -> Self {
        Self {
            tabs: vec![],
            curtab: cx.new(|_| 0)
        }
    }
    
    pub fn cur_tab(&self, cx: &App) -> Option<Entity<TabData>> {
        let idx = self.curtab.read(cx);
        self.tabs.get(*idx).cloned()
    }
    
    pub fn add_tab(&mut self, path: PathBuf, cx: &mut App) {
        let tab_id = self.tabs.len();
        let new_tab = cx.new(|cx| TabData::new(tab_id, path, cx));
        self.tabs.push(new_tab);
    }
    
    pub fn remove_tab(&mut self, tab_id: usize, cx: &App) {
        self.tabs = self
            .tabs
            .iter()
            .filter(|t| t.read(cx).id == tab_id)
            .map(|t| t.clone())
            .collect();
    }
}
