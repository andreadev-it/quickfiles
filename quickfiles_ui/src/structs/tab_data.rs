use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use gpui::{Context, EventEmitter};
use quickfiles_core::config::{SortKey, SortOrder};
use uuid::Uuid;
use crate::structs::history::{PathCacheEntry, History};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabEvent {
    PathChanged,
    SelectionChanged,
    /// The sort order changed: the panels sort the loaded items again
    SortChanged
}

pub struct TabData {
    id: Uuid,
    path: PathBuf,
    /// File name of the selected item inside `path`
    selected: Option<String>,
    /// Items selected for an operation (cut, delete...), by full path.
    /// Not to be saved with the tab: it only lasts while working.
    selection: BTreeSet<PathBuf>,
    /// Sort order of every panel of the tab
    sort: SortOrder,
    history: History,
}

impl EventEmitter<TabEvent> for TabData {}

impl TabData {
    pub fn new(path: PathBuf, sort: SortOrder) -> Self {
        let mut history = History::default();
        history.push(path.clone());
        Self {
            id: Uuid::new_v4(), 
            path,
            selected: None,
            selection: BTreeSet::new(),
            sort,
            history
        }
    }
    
    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn path(&self) -> PathBuf {
        self.path.clone()
    }
    
    pub fn selected(&self) -> Option<String> {
        self.selected.clone()
    }

    pub fn navigate_to(&mut self, new_path: PathBuf, cx: &mut Context<Self>) {
        let coming_from = self.path
            .strip_prefix(&new_path)
            .ok()
            .and_then(|rest| rest.components().next())
            .map(|comp| comp.as_os_str().to_string_lossy().to_string());
        self.history.push(new_path.clone());
        self.set_path(new_path, coming_from, cx);
    }

    /// Navigates to `path` selecting `selected`, or the remembered selection when `None`.
    /// When `path` is already the tab's folder, only the selection changes.
    pub fn navigate_to_item(&mut self, path: PathBuf, selected: Option<String>, cx: &mut Context<Self>) {
        if path == self.path {
            if selected.is_some() {
                self.select(selected, cx);
            }
            return;
        }
        self.history.push(path.clone());
        self.set_path(path, selected, cx);
    }

    /// Navigates to `path` with its first item selected, not the remembered one.
    pub fn navigate_to_first_item(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if path == self.path {
            return;
        }
        self.history.push(path.clone());
        self.show_path(path, None, cx);
    }

    /// Goes back `count` entries in the jump list (as far as possible),
    /// restoring the last known selection.
    pub fn jump_back(&mut self, count: usize, cx: &mut Context<Self>) {
        let target = (0..count).map_while(|_| self.history.back()).last();
        if let Some(path) = target {
            self.set_path(path, None, cx);
        }
    }

    /// Goes forward `count` entries in the jump list (as far as possible),
    /// restoring the last known selection.
    pub fn jump_forward(&mut self, count: usize, cx: &mut Context<Self>) {
        let target = (0..count).map_while(|_| self.history.forward()).last();
        if let Some(path) = target {
            self.set_path(path, None, cx);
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
    fn set_path(&mut self, new_path: PathBuf, selected: Option<String>, cx: &mut Context<Self>) {
        let selected = selected.or_else(|| {
            self.history.path_cache_entry(&new_path).and_then(|entry| entry.selected.clone())
        });
        self.show_path(new_path, selected, cx);
    }

    /// Like `set_path`, but `None` selects the first item.
    fn show_path(&mut self, new_path: PathBuf, selected: Option<String>, cx: &mut Context<Self>) {
        self.selected = selected;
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

    pub fn selection(&self) -> &BTreeSet<PathBuf> {
        &self.selection
    }

    pub fn is_in_selection(&self, path: &Path) -> bool {
        self.selection.contains(path)
    }

    /// Adds `path` to the selection, or removes it if already there.
    pub fn toggle_in_selection(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !self.selection.remove(&path) {
            self.selection.insert(path);
        }
        cx.notify();
    }

    pub fn add_to_selection(&mut self, paths: impl IntoIterator<Item = PathBuf>, cx: &mut Context<Self>) {
        self.selection.extend(paths);
        cx.notify();
    }

    pub fn remove_from_selection(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.selection.remove(path) {
            cx.notify();
        }
    }

    pub fn replace_selection(&mut self, paths: BTreeSet<PathBuf>, cx: &mut Context<Self>) {
        self.selection = paths;
        cx.notify();
    }

    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        if !self.selection.is_empty() {
            self.selection.clear();
            cx.notify();
        }
    }

    pub fn sort(&self) -> SortOrder {
        self.sort
    }

    pub fn sort_by(&mut self, key: SortKey, cx: &mut Context<Self>) {
        self.set_sort(SortOrder { key, ..self.sort }, cx);
    }

    pub fn toggle_sort_reverse(&mut self, cx: &mut Context<Self>) {
        self.set_sort(SortOrder { descending: !self.sort.descending, ..self.sort }, cx);
    }

    pub fn toggle_directories_first(&mut self, cx: &mut Context<Self>) {
        self.set_sort(SortOrder { directories_first: !self.sort.directories_first, ..self.sort }, cx);
    }

    fn set_sort(&mut self, sort: SortOrder, cx: &mut Context<Self>) {
        if self.sort == sort {
            return;
        }
        self.sort = sort;
        cx.emit(TabEvent::SortChanged);
        cx.notify();
    }

    pub fn get_name(&self) -> String {
        // A root has no name: it is shown whole ("/", "C:\\")
        self.path.file_name()
            .unwrap_or(self.path.as_os_str())
            .to_string_lossy()
            .into_owned()
    }
}
