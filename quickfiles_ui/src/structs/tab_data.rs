use std::path::PathBuf;
use gpui::{Context, EventEmitter};
use uuid::Uuid;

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
}

impl EventEmitter<TabEvent> for TabData {}

impl TabData {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self {
            id: Uuid::new_v4(), 
            path,
            selected: None
        }
    }
    
    pub fn path(&self) -> Option<PathBuf> {
        self.path.clone()
    }
    
    pub fn selected(&self) -> Option<String> {
        self.selected.clone()
    }

    /// Changes the path of the tab and emits a single `PathChanged`.
    /// When moving to an ancestor of the current path, the folder we are
    /// coming from gets selected (e.g. going up selects the folder we left).
    pub fn navigate_to(&mut self, new_path: Option<PathBuf>, cx: &mut Context<Self>) {
        self.selected = match (&self.path, &new_path) {
            (Some(old), Some(new)) => old
                .strip_prefix(new)
                .ok()
                .and_then(|rest| rest.components().next())
                .map(|comp| comp.as_os_str().to_string_lossy().to_string()),
            _ => None
        };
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
