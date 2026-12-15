//! The folders visited, ranked like zoxide does: each visit adds 1 to a
//! folder's rank, and its score is the rank weighed by how recent the last
//! visit is. When the ranks together grow past `MAX_TOTAL_RANK` they all
//! shrink, and the folders left with almost nothing are forgotten.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

/// Past it, the ranks shrink so that their total is 90% of it
const MAX_TOTAL_RANK: f64 = 10_000.0;
/// Below it after shrinking, a folder is forgotten
const MIN_RANK: f64 = 1.0;
/// Changed when the file's content changes shape: an older file is ignored
const FORMAT_VERSION: u32 = 1;

const HOUR: u64 = 60 * 60;
const DAY: u64 = 24 * HOUR;
const WEEK: u64 = 7 * DAY;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    #[serde(with = "crate::paths::native")]
    path: PathBuf,
    rank: f64,
    /// Seconds since the Unix epoch
    last_visit: u64,
}

impl Entry {
    fn score(&self, now: u64) -> f64 {
        let age = now.saturating_sub(self.last_visit);
        let weight = if age < HOUR {
            4.0
        } else if age < DAY {
            2.0
        } else if age < WEEK {
            0.5
        } else {
            0.25
        };
        self.rank * weight
    }
}

#[derive(Serialize, Deserialize)]
struct Stored {
    version: u32,
    entries: Vec<Entry>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Frecency {
    entries: Vec<Entry>,
}

#[derive(Debug, thiserror::Error)]
pub enum FrecencyError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("invalid content: {0}")]
    Encoding(#[from] postcard::Error),
}

impl Frecency {
    /// The folders saved in `file`; none when it doesn't exist yet, or was
    /// written by a version that stored them differently.
    pub fn load(file: &Path) -> Result<Self, FrecencyError> {
        let bytes = match fs::read(file) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        // The version comes first, so it can be read whatever follows it
        let (version, _) = postcard::take_from_bytes::<u32>(&bytes)?;
        if version != FORMAT_VERSION {
            return Ok(Self::default());
        }
        let stored: Stored = postcard::from_bytes(&bytes)?;
        Ok(Self { entries: stored.entries })
    }

    /// Writes the folders to `file`, replacing it only once they are all
    /// written, and creating its folder if needed.
    pub fn save(&self, file: &Path) -> Result<(), FrecencyError> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let stored = Stored { version: FORMAT_VERSION, entries: self.entries.clone() };
        let bytes = postcard::to_stdvec(&stored)?;
        let temp = file.with_extension("tmp");
        fs::write(&temp, bytes)?;
        fs::rename(&temp, file)?;
        Ok(())
    }

    /// Counts a visit to `folder` at `now`, in seconds since the Unix epoch.
    pub fn visit(&mut self, folder: PathBuf, now: u64) {
        match self.entries.iter_mut().find(|entry| entry.path == folder) {
            Some(entry) => {
                entry.rank += 1.0;
                entry.last_visit = now;
            }
            None => self.entries.push(Entry { path: folder, rank: 1.0, last_visit: now }),
        }
        self.age();
    }

    /// Forgets `folder`; false if it wasn't known.
    pub fn forget(&mut self, folder: &Path) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.path != folder);
        self.entries.len() != before
    }

    /// The folders, the best score first; equal scores by path.
    pub fn ranked(&self, now: u64) -> Vec<PathBuf> {
        let mut scored: Vec<(f64, &Path)> = self.entries.iter().map(|entry| (entry.score(now), entry.path.as_path())).collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        scored.into_iter().map(|(_, path)| path.to_path_buf()).collect()
    }

    /// Shrinks the ranks when their total is past `MAX_TOTAL_RANK`.
    fn age(&mut self) {
        let total: f64 = self.entries.iter().map(|entry| entry.rank).sum();
        if total <= MAX_TOTAL_RANK {
            return;
        }
        let factor = 0.9 * MAX_TOTAL_RANK / total;
        for entry in &mut self.entries {
            entry.rank *= factor;
        }
        self.entries.retain(|entry| entry.rank >= MIN_RANK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000_000_000;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn more_visits_rank_higher() {
        let mut frecency = Frecency::default();
        frecency.visit("/a".into(), NOW);
        frecency.visit("/b".into(), NOW);
        frecency.visit("/b".into(), NOW);
        assert_eq!(frecency.ranked(NOW), paths(&["/b", "/a"]));
    }

    #[test]
    fn recent_visits_weigh_more() {
        let mut frecency = Frecency::default();
        // Three visits two weeks ago, one a minute ago: 3 × 0.25 against 1 × 4
        for _ in 0..3 {
            frecency.visit("/old".into(), NOW - 2 * WEEK);
        }
        frecency.visit("/new".into(), NOW - 60);
        assert_eq!(frecency.ranked(NOW), paths(&["/new", "/old"]));
    }

    #[test]
    fn equal_scores_go_by_path() {
        let mut frecency = Frecency::default();
        frecency.visit("/b".into(), NOW);
        frecency.visit("/a".into(), NOW);
        assert_eq!(frecency.ranked(NOW), paths(&["/a", "/b"]));
    }

    #[test]
    fn forgets_a_folder() {
        let mut frecency = Frecency::default();
        frecency.visit("/a".into(), NOW);
        frecency.visit("/b".into(), NOW);
        assert!(frecency.forget(Path::new("/a")));
        assert!(!frecency.forget(Path::new("/a")));
        assert_eq!(frecency.ranked(NOW), paths(&["/b"]));
    }

    #[test]
    fn ranks_shrink_past_the_limit_and_the_smallest_go() {
        let mut frecency = Frecency::default();
        frecency.entries.push(Entry { path: "/big".into(), rank: MAX_TOTAL_RANK, last_visit: NOW });
        frecency.entries.push(Entry { path: "/small".into(), rank: 1.0, last_visit: NOW });
        frecency.visit("/big".into(), NOW);
        assert_eq!(frecency.ranked(NOW), paths(&["/big"]));
        let total: f64 = frecency.entries.iter().map(|entry| entry.rank).sum();
        assert!(total <= 0.9 * MAX_TOTAL_RANK + 0.001);
    }

    #[test]
    fn saved_folders_are_read_back() {
        let folder = std::env::temp_dir().join(format!("quickfiles-frecency-test-{}", std::process::id()));
        let file = folder.join("frequent_folders");
        assert_eq!(Frecency::load(&file).unwrap(), Frecency::default());

        let mut frecency = Frecency::default();
        frecency.visit("/a".into(), NOW);
        frecency.visit("/b c".into(), NOW - DAY);
        frecency.save(&file).unwrap();
        assert_eq!(Frecency::load(&file).unwrap(), frecency);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_file_of_another_format_is_ignored() {
        let folder = std::env::temp_dir().join(format!("quickfiles-frecency-version-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("frequent_folders");
        fs::write(&file, postcard::to_stdvec(&(FORMAT_VERSION + 1, "anything")).unwrap()).unwrap();
        assert_eq!(Frecency::load(&file).unwrap(), Frecency::default());
        fs::remove_dir_all(&folder).unwrap();
    }
}
