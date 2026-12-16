//! The disks, as the UI and the daemon talk about them: quickfiles_platform
//! finds them, mounts them and ejects them.

use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A disk the user browses: a drive like `C:\` on Windows, the system disk or
/// a removable or network one on Linux and macOS.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    /// What the daemon finds the device by, to mount or eject it: on Linux
    /// its device file, like `/dev/sdb1`
    pub id: String,
    pub name: String,
    /// `None` while the device is not mounted
    #[serde(with = "crate::paths::native_option")]
    pub mount_point: Option<PathBuf>,
    /// For a device not mounted, the size of its partition
    pub total: u64,
    /// Unknown, so 0, for a device not mounted
    pub available: u64,
    pub kind: DeviceKind,
    pub filesystem: String,
    /// Whether quickfiles can eject it: never the system's disk
    pub ejectable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceKind {
    Root,
    HardDrive,
    Disc,
    Usb,
    /// A drive of a cloud storage service, like Google Drive, which puts the
    /// account's email in the drive's label
    Cloud,
    Unknown,
}

/// Where a device was mounted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MountPoint(#[serde(with = "crate::paths::native")] pub PathBuf);

/// Why mounting or ejecting a device failed.
#[derive(Debug, Error, PartialEq, Serialize, Deserialize)]
pub enum DeviceError {
    #[error("The device is not connected anymore")]
    NotFound,
    #[error("Not authorized")]
    NotAuthorized,
    /// The user closed the dialog asking for the password
    #[error("Cancelled")]
    Cancelled,
    #[error("The device is in use")]
    Busy,
    #[error("Not supported for this device")]
    NotSupported,
    /// Any other error, as its message
    #[error("{0}")]
    Io(String),
}
