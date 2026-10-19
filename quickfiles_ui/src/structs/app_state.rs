use std::collections::HashMap;
use std::path::PathBuf;
use gpui::{App, AppContext, Entity, Global};
use uuid::Uuid;
use crate::structs::{Marker, TabData};

pub struct AppState {
    pub tabs: Vec<Entity<TabData>>,
    pub curtab: Entity<Uuid>,
    /// App-wide markers, set with `m<letter>` and reached with `'<letter>`
    pub markers: HashMap<char, Marker>,
}

impl Global for AppState {}

impl AppState {
    pub fn new(cx: &mut App) -> Self {
        let tab = cx.new(|_| TabData::new(None));
        let id = tab.read(cx).id;
        
        Self {
            tabs: vec![tab],
            curtab: cx.new(|_| id),
            markers: HashMap::new(),
        }
    }
    
    pub fn cur_tab(&self, cx: &App) -> Entity<TabData> {
        let id = self.curtab.read(cx);
        self.tabs
            .iter()
            .find(|t| t.read(cx).id.eq(id))
            .expect("In no case there should be an app without and active tab.")
            .clone()
    }
    
    pub fn add_tab(&mut self, path: Option<PathBuf>, cx: &mut App) -> Uuid {
        let tab = TabData::new(path);
        let id = tab.id;
        let new_tab = cx.new(|_| tab);
        
        self.tabs.push(new_tab);
        
        id
    }
    
    pub fn remove_tab(&mut self, tab_id: &Uuid, cx: &App) {
        self.tabs = self
            .tabs
            .iter()
            .filter(|t| t.read(cx).id.eq(tab_id))
            .cloned()
            .collect();
    }
}
