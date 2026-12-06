//! The version of quickfiles that ran last, kept to tell a first run or an
//! update from an ordinary start.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use crate::paths::state_dir;

const VERSION_FILE: &str = "version";

/// How the version running now compares with the one that ran last.
#[derive(Debug, PartialEq, Eq)]
pub enum VersionChange {
    /// No version ran before on this computer
    FirstRun,
    /// An older version ran last
    Updated { from: String },
    /// The same version ran last, a newer one, or it can't be told
    Unchanged,
}

/// Compares `current` with the version that ran last, then records `current`
/// as the last one. Problems with the file are only logged and give `Unchanged`,
/// so that a file that can't be written doesn't greet the user at every start.
pub fn record_version(current: &str) -> VersionChange {
    let Some(path) = version_file() else { return VersionChange::Unchanged };
    let previous = match fs::read_to_string(&path) {
        Ok(text) => Some(text.trim().to_string()),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => {
            log::warn!("Could not read the last version run {}: {e}", path.display());
            return VersionChange::Unchanged;
        }
    };
    if previous.as_deref() == Some(current) {
        return VersionChange::Unchanged;
    }
    let result = match path.parent() {
        Some(dir) => fs::create_dir_all(dir).and_then(|()| fs::write(&path, format!("{current}\n"))),
        None => fs::write(&path, format!("{current}\n")),
    };
    if let Err(e) = result {
        log::warn!("Could not save the last version run {}: {e}", path.display());
        return VersionChange::Unchanged;
    }
    change(previous.as_deref(), current)
}

fn version_file() -> Option<PathBuf> {
    state_dir().map(|dir| dir.join(VERSION_FILE))
}

fn change(previous: Option<&str>, current: &str) -> VersionChange {
    let Some(previous) = previous else { return VersionChange::FirstRun };
    match (parse(previous), parse(current)) {
        (Some(old), Some(new)) if old < new => VersionChange::Updated { from: previous.to_string() },
        _ => VersionChange::Unchanged,
    }
}

/// "1.2.3" as numbers, so that 0.10.0 comes after 0.9.0. A suffix like
/// "-beta" is ignored; anything else that isn't three numbers is `None`.
fn parse(version: &str) -> Option<(u64, u64, u64)> {
    let numbers = version.split_once('-').map_or(version, |(numbers, _)| numbers);
    let mut parts = numbers.split('.').map(|part| part.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_previous_version_is_a_first_run() {
        assert_eq!(change(None, "0.1.0"), VersionChange::FirstRun);
    }

    #[test]
    fn an_older_version_is_an_update() {
        assert_eq!(change(Some("0.1.0"), "0.2.0"), VersionChange::Updated { from: "0.1.0".into() });
        assert_eq!(change(Some("0.9.0"), "0.10.0"), VersionChange::Updated { from: "0.9.0".into() });
        assert_eq!(change(Some("0.9.9"), "1.0.0"), VersionChange::Updated { from: "0.9.9".into() });
    }

    #[test]
    fn the_same_or_a_newer_version_is_unchanged() {
        assert_eq!(change(Some("0.2.0"), "0.2.0"), VersionChange::Unchanged);
        assert_eq!(change(Some("0.3.0"), "0.2.0"), VersionChange::Unchanged);
    }

    #[test]
    fn an_unreadable_version_is_unchanged() {
        assert_eq!(change(Some("garbage"), "0.2.0"), VersionChange::Unchanged);
        assert_eq!(change(Some(""), "0.2.0"), VersionChange::Unchanged);
        assert_eq!(change(Some("0.1"), "0.2.0"), VersionChange::Unchanged);
        assert_eq!(change(Some("0.1.0.1"), "0.2.0"), VersionChange::Unchanged);
    }

    #[test]
    fn a_suffix_is_ignored() {
        assert_eq!(parse("1.2.3-beta.1"), Some((1, 2, 3)));
    }
}
