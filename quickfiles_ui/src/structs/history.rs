use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use gpui::Pixels;

/// Maximum number of entries kept in the jump list.
const MAX_JUMPS: usize = 100;

/// Where the user was inside a folder the last time they left it.
#[derive(Clone, Debug, Default)]
pub struct PathCacheEntry {
    pub selected: Option<String>,
    /// Vertical scroll offset of the item list
    pub scroll_offset: Pixels,
}

/// Navigation history of a tab: a jump list (browser style) and the
/// path cache: the last known selection and scroll of every visited folder.
#[derive(Debug, Default)]
pub struct History {
    jumps: VecDeque<PathBuf>,
    /// Index of the current entry in `jumps`
    cursor: usize,
    path_cache: HashMap<PathBuf, PathCacheEntry>,
}

impl History {
    /// Adds a new jump after the current one, discarding the "forward" entries.
    pub fn push(&mut self, path: PathBuf) {
        if self.jumps.get(self.cursor) == Some(&path) {
            return;
        }
        if !self.jumps.is_empty() {
            self.jumps.truncate(self.cursor + 1);
        }
        self.jumps.push_back(path);
        if self.jumps.len() > MAX_JUMPS {
            self.jumps.pop_front();
        }
        self.cursor = self.jumps.len() - 1;
    }

    /// Moves to the previous jump, if any, and returns its path.
    pub fn back(&mut self) -> Option<PathBuf> {
        if self.cursor == 0 || self.jumps.is_empty() {
            return None;
        }
        self.cursor -= 1;
        self.jumps.get(self.cursor).cloned()
    }

    /// Moves to the next jump, if any, and returns its path.
    pub fn forward(&mut self) -> Option<PathBuf> {
        if self.cursor + 1 >= self.jumps.len() {
            return None;
        }
        self.cursor += 1;
        self.jumps.get(self.cursor).cloned()
    }

    pub fn update_path_cache(&mut self, path: PathBuf, entry: PathCacheEntry) {
        self.path_cache.insert(path, entry);
    }

    pub fn path_cache_entry(&self, path: &Path) -> Option<&PathCacheEntry> {
        self.path_cache.get(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history(paths: &[&str]) -> History {
        let mut h = History::default();
        for p in paths {
            h.push(PathBuf::from(p));
        }
        h
    }

    #[test]
    fn back_and_forward() {
        let mut h = history(&["/a", "/b", "/c"]);
        assert_eq!(h.back(), Some(PathBuf::from("/b")));
        assert_eq!(h.back(), Some(PathBuf::from("/a")));
        assert_eq!(h.back(), None);
        assert_eq!(h.forward(), Some(PathBuf::from("/b")));
        assert_eq!(h.forward(), Some(PathBuf::from("/c")));
        assert_eq!(h.forward(), None);
    }

    #[test]
    fn push_after_back_discards_forward_entries() {
        let mut h = history(&["/a", "/b", "/c", "/d"]);
        h.back();
        h.back();
        h.push(PathBuf::from("/e"));
        assert_eq!(h.forward(), None);
        assert_eq!(h.back(), Some(PathBuf::from("/b")));
        assert_eq!(h.back(), Some(PathBuf::from("/a")));
    }

    #[test]
    fn same_path_is_not_pushed_twice() {
        let mut h = history(&["/a", "/a"]);
        assert_eq!(h.back(), None);
    }

    #[test]
    fn jump_list_is_bounded() {
        let mut h = History::default();
        for i in 0..MAX_JUMPS + 10 {
            h.push(PathBuf::from(format!("/{i}")));
        }
        let mut count = 1;
        while h.back().is_some() {
            count += 1;
        }
        assert_eq!(count, MAX_JUMPS);
    }
}
