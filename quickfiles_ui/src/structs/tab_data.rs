use std::path::PathBuf;
use gpui::{Context, EventEmitter};
use uuid::Uuid;
use crate::structs::history::{PathCacheEntry, History};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabEvent {
    PathChanged,
    SelectionChanged
}

pub struct TabData {
    pub id: Uuid,
    pub path: Option<PathBuf>,
    /// File name of the selected item inside `path`
    pub selected: Option<String>,
    history: History,
}

impl EventEmitter<TabEvent> for TabData {}

impl TabData {
    pub fn new(path: Option<PathBuf>) -> Self {
        let mut history = History::default();
        if let Some(p) = &path {
            history.push(p.clone());
        }
        Self {
            id: Uuid::new_v4(), 
            path,
            selected: None,
            history
        }
    }
    
    pub fn path(&self) -> Option<PathBuf> {
        self.path.clone()
    }
    
    pub fn selected(&self) -> Option<String> {
        self.selected.clone()
    }

    pub fn navigate_to(&mut self, new_path: Option<PathBuf>, cx: &mut Context<Self>) {
        let coming_from = match (&self.path, &new_path) {
            (Some(old), Some(new)) => old
                .strip_prefix(new)
                .ok()
                .and_then(|rest| rest.components().next())
                .map(|comp| comp.as_os_str().to_string_lossy().to_string()),
            _ => None
        };
        if let Some(p) = &new_path {
            self.history.push(p.clone());
        }
        self.set_path(new_path, coming_from, cx);
    }

    /// Navigates to `path` selecting `selected`, or the remembered selection when `None`.
    pub fn navigate_to_item(&mut self, path: PathBuf, selected: Option<String>, cx: &mut Context<Self>) {
        self.history.push(path.clone());
        self.set_path(Some(path), selected, cx);
    }

    /// Goes back `count` entries in the jump list (as far as possible),
    /// restoring the last known selection.
    pub fn jump_back(&mut self, count: usize, cx: &mut Context<Self>) {
        let target = (0..count).map_while(|_| self.history.back()).last();
        if let Some(path) = target {
            self.set_path(Some(path), None, cx);
        }
    }

    /// Goes forward `count` entries in the jump list (as far as possible),
    /// restoring the last known selection.
    pub fn jump_forward(&mut self, count: usize, cx: &mut Context<Self>) {
        let target = (0..count).map_while(|_| self.history.forward()).last();
        if let Some(path) = target {
            self.set_path(Some(path), None, cx);
        }
    }

    pub fn update_path_cache(&mut self, path: PathBuf, entry: PathCacheEntry) {
        self.history.update_path_cache(path, entry);
    }

    pub fn path_cache_entry(&self, path: &std::path::Path) -> Option<&PathCacheEntry> {
        self.history.path_cache_entry(path)
    }

    /// Sets the path and emits a single `PathChanged`. The selection is the given
    /// one or, when missing, the one remembered for the new path.
    fn set_path(&mut self, new_path: Option<PathBuf>, selected: Option<String>, cx: &mut Context<Self>) {
        self.selected = selected.or_else(|| {
            new_path.as_ref()
                .and_then(|p| self.history.path_cache_entry(p))
                .and_then(|entry| entry.selected.clone())
        });
        self.path = new_path;
        cx.emit(TabEvent::PathChanged);
        cx.notify();
    }

    pub fn select(&mut self, file_name: Option<String>, cx: &mut Context<Self>) {
        if self.selected == file_name {
            return;
        }
        self.selected = file_name;
        cx.emit(TabEvent::SelectionChanged);
        cx.notify();
    }

    pub fn get_name(&self) -> String {
        if self.path.is_none() {
            return "New Tab".to_string()
        }
        
        let first_chars = self.path.clone()
            .unwrap()
            .components()
            .map(|comp| comp
                .as_os_str()
                .to_str()
                .unwrap_or("?")
                .chars()
                .next()
                .unwrap() // A path component will always have at least one character
                .to_string()
            )
            .collect::<Vec<String>>();
        first_chars.join("/")
    }
}
