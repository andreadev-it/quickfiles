//! What each operating system does in its own way: the disks, the thumbnails
//! and the applications that open a file.
//!
//! The public modules are the same on every system. They call `system`, the
//! module of the one quickfiles is built for, whose submodules have the same
//! functions on each: only this file chooses among them.

pub mod apps;
pub mod devices;
#[cfg(not(windows))]
mod icon_image;
pub mod thumbnails;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use self::linux as system;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use self::macos as system;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use self::windows as system;

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
compile_error!("quickfiles runs on Linux, macOS and Windows");
