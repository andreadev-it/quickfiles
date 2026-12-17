//! What was used last in a picker, like the commands, to be listed first.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use quickfiles_core::paths::data_dir;

/// The ids of what was used, one per line in a file of the data folder, the
/// last used first. The file is the only copy: it is read each time it's
/// needed, so every window sees the same list.
pub struct RecentList {
    file: &'static str,
    max: usize,
}

impl RecentList {
    /// Kept in `file`, which forgets the oldest ids past `max`.
    pub const fn new(file: &'static str, max: usize) -> Self {
        Self { file, max }
    }

    /// The last used first; none if the file can't be read.
    pub fn load(&self) -> Vec<String> {
        let Some(path) = self.path() else { return Vec::new() };
        match fs::read_to_string(&path) {
            Ok(text) => parse(&text),
            Err(e) if e.kind() == ErrorKind::NotFound => Vec::new(),
            Err(e) => {
                log::warn!("Could not read what was used last {}: {e}", path.display());
                Vec::new()
            }
        }
    }

    /// Puts `id` on top. Losing the order is not worth bothering the user: only logged.
    pub fn add(&self, id: &str) {
        let Some(path) = self.path() else { return };
        let text: String = with_recent(self.load(), id, self.max).iter().map(|id| format!("{id}\n")).collect();
        let result = match path.parent() {
            Some(dir) => fs::create_dir_all(dir).and_then(|()| fs::write(&path, text)),
            None => fs::write(&path, text),
        };
        if let Err(e) = result {
            log::warn!("Could not save what was used last {}: {e}", path.display());
        }
    }

    fn path(&self) -> Option<PathBuf> {
        data_dir().map(|dir| dir.join(self.file))
    }
}

/// The place of `id` by its last use: what was never used goes after the others.
pub fn use_order(recent: &[String], id: &str) -> usize {
    recent.iter().position(|used| used == id).unwrap_or(usize::MAX)
}

fn parse(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect()
}

/// `recent` with `id` moved, or added, to the top, and at most `max` ids.
fn with_recent(mut recent: Vec<String>, id: &str, max: usize) -> Vec<String> {
    recent.retain(|other| other != id);
    recent.insert(0, id.to_string());
    recent.truncate(max);
    recent
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_used_goes_to_the_top_once() {
        let recent = parse("a::One\n\nb::Two\n");
        assert_eq!(with_recent(recent.clone(), "b::Two", 50), ["b::Two", "a::One"]);
        assert_eq!(with_recent(recent, "c::Three", 50), ["c::Three", "a::One", "b::Two"]);
    }

    #[test]
    fn keeps_at_most_the_limit() {
        let recent = parse("a\nb\nc\n");
        assert_eq!(with_recent(recent, "d", 3), ["d", "a", "b"]);
    }

    #[test]
    fn what_was_never_used_comes_last() {
        let recent = parse("b\nc\n");
        let mut ids = ["a", "c", "d", "b"];
        ids.sort_by_key(|id| use_order(&recent, id));
        assert_eq!(ids, ["b", "c", "a", "d"]);
    }
}
