//! User configuration, shared by the UI and the daemon.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::env::home_dir;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use crate::json::strip_comments;
use crate::paths::{config_dir, expand_home};

const CONFIG_FILE: &str = "config.json";

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("the system has no configuration folder")]
    NoConfigDir,
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
}

/// Every field has a default, so a missing or partial file is valid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub start_folder: Option<String>,
    pub relative_numbers: bool,
    /// Whether the items whose name starts with a dot are shown
    pub show_hidden: bool,
    /// Columns shown next to the names in the current folder
    pub show_size: bool,
    pub show_date: bool,
    pub sidebar: SidebarConfig,
    pub markers: MarkersConfig,
    pub selection: SelectionConfig,
    /// Initial sort order of every new tab
    pub sort: SortOrder,
    pub delete_mode: DeleteMode,
    pub file_picker: FilePickerConfig,
    pub open_with_dialog: OpenWithDialog,
    /// Name of the theme file, without ".json", in the themes folder;
    /// `None` uses the built-in colors
    pub theme: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FilePickerConfig {
    /// Leave out what `.gitignore` and `.ignore` files exclude, like build folders
    pub respect_ignore_files: bool,
    /// Folders left out with all their content, wherever they are, by name or
    /// glob pattern ("*.egg-info"). Setting it replaces the whole default list
    pub excluded_folders: Vec<String>,
    /// Stop looking for files after this many, so that opening the picker in a
    /// huge folder (like the root of a disk) doesn't take forever
    pub max_items: usize,
}

impl Default for FilePickerConfig {
    fn default() -> Self {
        Self {
            respect_ignore_files: true,
            excluded_folders: DEFAULT_EXCLUDED_FOLDERS.iter().map(|name| name.to_string()).collect(),
            max_items: 200_000,
        }
    }
}

/// Folders that hold tools' data, caches or downloaded dependencies: almost
/// never what one looks for, and often most of the files of a project.
const DEFAULT_EXCLUDED_FOLDERS: &[&str] = &[
    // Version control
    ".git", ".hg", ".svn", ".jj",
    // JavaScript
    "node_modules", "bower_components", ".next", ".nuxt", ".svelte-kit", ".parcel-cache", ".turbo", ".yarn",
    // Python
    "__pycache__", ".venv", "venv", ".tox", ".nox", ".pytest_cache", ".mypy_cache", ".ruff_cache", "*.egg-info",
    // Other languages and build tools
    ".gradle", ".dart_tool", ".terraform", ".cargo", ".rustup",
    // Editors and IDEs
    ".idea", ".vs",
    // System folders
    "$RECYCLE.BIN", "System Volume Information", ".Trash", ".Trashes", ".cache",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarConfig {
    /// Whether the sidebar is shown at startup
    pub visible: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MarkersConfig {
    /// Show the markers' letters always, not only while one is being chosen
    pub always_show_hints: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SelectionConfig {
    /// Keep the selected items when leaving their folder, so that items of
    /// different folders can be selected together. When false, leaving a
    /// folder clears the selection.
    pub keep_across_folders: bool,
}

/// Where the application to open a file with is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpenWithDialog {
    /// quickfiles' picker
    #[default]
    Default,
    /// The system's dialog, or the picker on the systems without one
    Native,
}

/// What deleting an item does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeleteMode {
    /// Moves it to the system's trash, where it can be recovered
    #[default]
    Trash,
    /// Deletes it for good
    Permanent,
}

/// What the items of a folder are sorted by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SortKey {
    #[default]
    Name,
    /// Folders have no meaningful size, so they are sorted by name among themselves
    Size,
    Modified,
    Created,
    Extension,
}

/// How the items of a folder are sorted. It is also the sort state of a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SortOrder {
    pub key: SortKey,
    pub descending: bool,
    /// Show the folders before the files, whatever the key
    pub directories_first: bool,
}

impl Default for SortOrder {
    fn default() -> Self {
        Self { key: SortKey::Name, descending: false, directories_first: true }
    }
}

impl Default for Config {
    fn default() -> Self {

        let home = home_dir()
            .map(|path| path.to_string_lossy().into_owned());

        Self {
            start_folder: home,
            relative_numbers: false,
            show_hidden: false,
            show_size: false,
            show_date: false,
            sidebar: SidebarConfig::default(),
            markers: MarkersConfig::default(),
            selection: SelectionConfig::default(),
            sort: SortOrder::default(),
            delete_mode: DeleteMode::default(),
            file_picker: FilePickerConfig::default(),
            open_with_dialog: OpenWithDialog::default(),
            theme: None,
        }
    }
}

impl Default for SidebarConfig {
    fn default() -> Self {
        Self { visible: true }
    }
}

impl Config {
    /// Path of the configuration file.
    pub fn path() -> Option<PathBuf> {
        config_dir().map(|dir| dir.join(CONFIG_FILE))
    }

    /// Loads the configuration file. When it doesn't exist, it is created
    /// with the default values, so that the user can find and edit it.
    pub fn load() -> Result<Self, ConfigError> {
        let path = Self::path().ok_or(ConfigError::NoConfigDir)?;
        match fs::read_to_string(&path) {
            Ok(source) => Ok(serde_json::from_str(&strip_comments(&source))?),
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let config = Self::default();
                config.save()?;
                Ok(config)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Writes the configuration file, creating its folder if needed.
    pub fn save(&self) -> Result<(), ConfigError> {
        let path = Self::path().ok_or(ConfigError::NoConfigDir)?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&path, self.to_json()?)?;
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// The folder to open at startup and in new tabs, with "~" expanded:
    /// the configured one or the home folder.
    pub fn start_folder(&self) -> PathBuf {
        self.start_folder.as_deref().map(expand_home)
            .or_else(home_dir)
            // Without a home, the working folder or, as a last resort, the root
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from(std::path::MAIN_SEPARATOR_STR))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_take_the_defaults() {
        let config: Config = serde_json::from_str(r#"{ "sidebar": {} }"#).unwrap();
        assert_eq!(config, Config::default());
    }

    #[test]
    fn comments_are_allowed_on_their_own_lines() {
        let source = "{\n  // shown always\n  \"markers\": { \"always_show_hints\": true }\n}";
        let config: Config = serde_json::from_str(&strip_comments(source)).unwrap();
        assert!(config.markers.always_show_hints);
    }
}
