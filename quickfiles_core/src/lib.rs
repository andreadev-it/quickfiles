// quickfiles_core: low-level code shared by the UI and the daemon
pub mod config;
pub mod devices;
pub mod files;
pub mod frecency;
pub mod json;
pub mod logging;
pub mod paths;
pub mod protocol;
#[cfg(windows)]
pub mod shell_image;
pub mod storage;
pub mod version;
