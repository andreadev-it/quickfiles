use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;
use quickfiles_core::devices::{Device, DeviceError, DeviceKind};
use sysinfo::Disk;
use super::diskutil;
use crate::devices::kind_name;

pub use super::diskutil::{listen, mount};

pub const AGAIN_AFTER: Option<Duration> = None;

/// What sysinfo doesn't tell is asked to `diskutil` when needed.
pub struct Volumes;

impl Volumes {
    pub fn read() -> Self {
        Self
    }

    pub fn name(&self, disk: &Disk, kind: DeviceKind) -> String {
        let label = disk.name().to_string_lossy();
        if label.is_empty() { kind_name(kind) } else { label.into_owned() }
    }

    /// Every volume the user sees, as in the Finder: the system's disk is left out before.
    pub fn can_eject(&self, _: &Disk) -> bool {
        true
    }

    pub fn mountable(&self) -> Vec<Device> {
        diskutil::mountable_devices()
    }
}

pub fn eject(id: &str) -> Result<(), DeviceError> {
    diskutil::eject(Path::new(id))
}

/// The name is the volume label, shared by the volumes without one or with the same one.
pub fn device_id(disk: &Disk) -> &OsStr {
    disk.mount_point().as_os_str()
}

pub fn is_root(mount_point: &Path) -> bool {
    mount_point == Path::new("/")
}

pub fn is_user_mount(mount_point: &Path, _file_system: &OsStr, _home: Option<&Path>) -> bool {
    let volumes = Path::new("/Volumes");
    mount_point == Path::new("/") || (mount_point.starts_with(volumes) && mount_point != volumes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(mount_point: &str, file_system: &str) -> bool {
        is_user_mount(Path::new(mount_point), OsStr::new(file_system), Some(Path::new("/Users/user")))
    }

    #[test]
    fn the_root_and_the_volumes_are_shown() {
        assert!(shown("/", "apfs"));
        assert!(shown("/Volumes/USB", "msdos"));
        assert!(shown("/Volumes/Backup", "hfs"));
        assert!(shown("/Volumes/share", "smbfs"));
    }

    #[test]
    fn the_mounts_internal_to_the_system_are_hidden() {
        assert!(!shown("/System/Volumes/Data", "apfs"));
        assert!(!shown("/System/Volumes/VM", "apfs"));
        assert!(!shown("/System/Volumes/Preboot", "apfs"));
        assert!(!shown("/private/var/folders/xy/abc", "apfs"));
        assert!(!shown("/Volumes", "apfs"));
    }
}
