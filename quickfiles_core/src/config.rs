//! User configuration, shared by the UI and the daemon.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::env::home_dir;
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
    pub sidebar: SidebarConfig,
    pub markers: MarkersConfig,
    pub selection: SelectionConfig,
}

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

impl Default for Config {
    fn default() -> Self {
        
        let home = home_dir()
            .map(|path| path.to_string_lossy().into_owned());
        
        Self {
            start_folder: home,
            relative_numbers: false,
            sidebar: SidebarConfig::default(),
            markers: MarkersConfig::default(),
            selection: SelectionConfig::default(),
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
        fs::write(&path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    /// The folder to open at startup and in new tabs, with "~" expanded:
    /// the configured one or the home folder.
    pub fn start_folder(&self) -> Option<PathBuf> {
        self.start_folder.as_deref().map(expand_home).or_else(home_dir)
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
