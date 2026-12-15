//! The folders the users go to, for the frequent folders. Each client's
//! navigation is counted only once it has stayed in the folder for
//! `MIN_STAY`: going up three levels with three keys counts only the last one.
//! A stay is counted when the client goes elsewhere, asks for the frequent
//! folders or disconnects, so no timer is needed.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use quickfiles_core::files::LoadDirError;
use quickfiles_core::frecency::Frecency;

const MIN_STAY: Duration = Duration::from_secs(1);

pub(crate) struct Visits {
    /// Where they are kept between runs; `None` keeps them only in memory
    file: Option<PathBuf>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Read from the file at the first use
    frecency: Option<Frecency>,
    /// The folder each client went to last, and when, not counted yet
    stays: HashMap<u64, Stay>,
}

struct Stay {
    path: PathBuf,
    since: Instant,
}

/// Kept only in memory
impl Default for Visits {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Visits {
    pub(crate) fn new(file: Option<PathBuf>) -> Self {
        Self { file, state: Mutex::default() }
    }

    /// `client` went to `path`, whose listing gave `listed`. A folder that
    /// doesn't exist anymore is forgotten; one that couldn't be read for
    /// another reason, maybe for a while only, is left as it is.
    pub(crate) fn navigated<T>(&self, client: u64, path: &Path, listed: &Result<T, LoadDirError>) {
        let mut state = self.lock();
        let mut changed = self.end_stay(&mut state, client, Instant::now());
        match listed {
            Ok(_) => {
                state.stays.insert(client, Stay { path: path.to_path_buf(), since: Instant::now() });
            }
            Err(LoadDirError::NotFound) => changed |= self.frecency(&mut state).forget(path),
            Err(_) => {}
        }
        if changed {
            self.save(&mut state);
        }
    }

    /// `client` disconnected: its last folder counts if it stayed there long enough.
    pub(crate) fn client_left(&self, client: u64) {
        let mut state = self.lock();
        if self.end_stay(&mut state, client, Instant::now()) {
            self.save(&mut state);
        }
    }

    /// The frequent folders, the best first, counting the stays already long enough.
    pub(crate) fn ranked(&self) -> Vec<PathBuf> {
        let mut state = self.lock();
        let now = Instant::now();
        let clients: Vec<u64> = state.stays.iter().filter(|(_, stay)| now - stay.since >= MIN_STAY).map(|(client, _)| *client).collect();
        let mut changed = false;
        for client in clients {
            changed |= self.end_stay(&mut state, client, now);
        }
        if changed {
            self.save(&mut state);
        }
        self.frecency(&mut state).ranked(unix_now())
    }

    pub(crate) fn forget(&self, path: &Path) {
        let mut state = self.lock();
        if self.frecency(&mut state).forget(path) {
            self.save(&mut state);
        }
    }

    /// Ends the stay of `client`, counting it if it was long enough; true if counted.
    fn end_stay(&self, state: &mut State, client: u64, now: Instant) -> bool {
        let Some(stay) = state.stays.remove(&client) else { return false };
        if now - stay.since < MIN_STAY {
            return false;
        }
        self.frecency(state).visit(stay.path, unix_now());
        true
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn frecency<'a>(&self, state: &'a mut State) -> &'a mut Frecency {
        state.frecency.get_or_insert_with(|| {
            let Some(file) = &self.file else { return Frecency::default() };
            Frecency::load(file).unwrap_or_else(|e| {
                log::warn!("Could not read the frequent folders {}: {e}", file.display());
                Frecency::default()
            })
        })
    }

    fn save(&self, state: &mut State) {
        let Some(file) = &self.file else { return };
        if let Err(e) = self.frecency(state).save(file) {
            log::warn!("Could not save the frequent folders {}: {e}", file.display());
        }
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visits() -> Visits {
        Visits::new(None)
    }

    /// Makes the stay of `client` look as long as `MIN_STAY`.
    fn stay_long_enough(visits: &Visits, client: u64) {
        if let Some(stay) = visits.lock().stays.get_mut(&client) {
            stay.since -= MIN_STAY;
        }
    }

    const LISTED: Result<(), LoadDirError> = Ok(());

    #[test]
    fn a_short_stay_is_not_counted() {
        let visits = visits();
        visits.navigated(1, Path::new("/a"), &LISTED);
        visits.navigated(1, Path::new("/b"), &LISTED);
        visits.client_left(1);
        assert!(visits.ranked().is_empty());
    }

    #[test]
    fn a_long_stay_is_counted_when_leaving() {
        let visits = visits();
        visits.navigated(1, Path::new("/a"), &LISTED);
        stay_long_enough(&visits, 1);
        visits.navigated(1, Path::new("/b"), &LISTED);
        assert_eq!(visits.ranked(), [PathBuf::from("/a")]);
    }

    #[test]
    fn the_current_folder_counts_once_long_enough() {
        let visits = visits();
        visits.navigated(1, Path::new("/a"), &LISTED);
        assert!(visits.ranked().is_empty());
        stay_long_enough(&visits, 1);
        assert_eq!(visits.ranked(), [PathBuf::from("/a")]);
        // Counted already: leaving doesn't count it again
        visits.client_left(1);
        visits.navigated(2, Path::new("/b"), &LISTED);
        stay_long_enough(&visits, 2);
        visits.navigated(2, Path::new("/b"), &LISTED);
        stay_long_enough(&visits, 2);
        assert_eq!(visits.ranked(), [PathBuf::from("/b"), PathBuf::from("/a")]);
    }

    #[test]
    fn each_client_stays_on_its_own() {
        let visits = visits();
        visits.navigated(1, Path::new("/a"), &LISTED);
        stay_long_enough(&visits, 1);
        visits.navigated(2, Path::new("/b"), &LISTED);
        visits.client_left(1);
        visits.client_left(2);
        assert_eq!(visits.ranked(), [PathBuf::from("/a")]);
    }

    #[test]
    fn a_missing_folder_is_forgotten_but_not_one_that_failed_otherwise() {
        let visits = visits();
        for path in ["/a", "/b"] {
            visits.navigated(1, Path::new(path), &LISTED);
            stay_long_enough(&visits, 1);
        }
        visits.client_left(1);
        visits.navigated::<()>(1, Path::new("/a"), &Err(LoadDirError::PermissionDenied));
        visits.navigated::<()>(1, Path::new("/b"), &Err(LoadDirError::NotFound));
        assert_eq!(visits.ranked(), [PathBuf::from("/a")]);
    }

    #[test]
    fn forgets_a_folder_on_request() {
        let visits = visits();
        visits.navigated(1, Path::new("/a"), &LISTED);
        stay_long_enough(&visits, 1);
        visits.client_left(1);
        visits.forget(Path::new("/a"));
        assert!(visits.ranked().is_empty());
    }
}
