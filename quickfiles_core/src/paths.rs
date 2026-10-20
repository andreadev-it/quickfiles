use std::{env::home_dir, path::PathBuf};
use directories::ProjectDirs;

/// Folder of the user's configuration files (config, keymap), as typical
/// for the operating system. `None` when the system doesn't provide one.
pub fn config_dir() -> Option<PathBuf> {
    ProjectDirs::from("it", "andreadev", "quickfiles").map(|dirs| dirs.config_dir().to_path_buf())
}

/// Folder of the data the application keeps over time (markers), as typical
/// for the operating system: on Linux `~/.local/share/quickfiles`.
/// `None` when the system doesn't provide one.
pub fn data_dir() -> Option<PathBuf> {
    ProjectDirs::from("it", "andreadev", "quickfiles").map(|dirs| dirs.data_dir().to_path_buf())
}

/// Replaces a leading "~" with the home folder.
pub fn expand_home(path: &str) -> PathBuf {
    let home = home_dir();
    match (path.strip_prefix('~'), home) {
        (Some(rest), Some(home)) => home.join(rest.trim_start_matches(['/', '\\'])),
        _ => PathBuf::from(path),
    }
}
