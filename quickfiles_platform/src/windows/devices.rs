use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::Duration;
use quickfiles_core::devices::{Device, DeviceError, DeviceKind};
use sysinfo::Disk;
use super::eject;
use crate::devices::kind_name;

pub use super::eject::listen;

/// Windows gives a drive its letter a little after telling that the volume
/// arrived: the change is told again after this long.
pub const AGAIN_AFTER: Option<Duration> = Some(Duration::from_secs(2));

/// sysinfo already knows all the volumes: Windows mounts them by itself.
pub struct Volumes;

impl Volumes {
    pub fn read() -> Self {
        Self
    }

    /// Like Explorer, "KINGSTON (E:)": the labels alone can be missing or repeated.
    pub fn name(&self, disk: &Disk, kind: DeviceKind) -> String {
        let label = disk.name().to_string_lossy();
        let name = if label.is_empty() { kind_name(kind) } else { label.into_owned() };
        format!("{name} ({})", disk.mount_point().to_string_lossy().trim_end_matches('\\'))
    }

    pub fn can_eject(&self, disk: &Disk) -> bool {
        eject::can_eject(disk.mount_point(), disk.is_removable())
    }

    pub fn mountable(&self) -> Vec<Device> {
        Vec::new()
    }
}

pub fn mount(_: &str) -> Result<PathBuf, DeviceError> {
    Err(DeviceError::NotSupported)
}

pub fn eject(id: &str) -> Result<(), DeviceError> {
    eject::eject(Path::new(id))
}

/// The name is the volume label, shared by the volumes without one or with the same one.
pub fn device_id(disk: &Disk) -> &OsStr {
    disk.mount_point().as_os_str()
}

/// The drive Windows is installed on, `C:\` unless changed at install.
pub fn is_root(mount_point: &Path) -> bool {
    let system_drive = std::env::var_os("SystemDrive").unwrap_or_else(|| "C:".into());
    mount_point == Path::new(&system_drive).join("\\")
}

/// Windows lists only its drives.
pub fn is_user_mount(_mount_point: &Path, _file_system: &OsStr, _home: Option<&Path>) -> bool {
    true
}
