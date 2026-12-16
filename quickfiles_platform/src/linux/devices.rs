use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::Duration;
use quickfiles_core::devices::{Device, DeviceError, DeviceKind};
use quickfiles_core::files::format_size;
use sysinfo::Disk;
use super::udisks::{self, Snapshot};
use crate::devices::kind_name;

pub use super::udisks::listen;

pub const AGAIN_AFTER: Option<Duration> = None;

/// What UDisks knows, which sysinfo doesn't tell; `None` without UDisks.
pub struct Volumes(Option<Snapshot>);

impl Volumes {
    pub fn read() -> Self {
        let snapshot = Snapshot::read()
            .inspect_err(|e| log::warn!("Listing the devices without UDisks: {e}"))
            .ok();
        Self(snapshot)
    }

    /// The system's disk keeps its own name, not the label of its partition.
    pub fn name(&self, disk: &Disk, kind: DeviceKind) -> String {
        self.0.as_ref()
            .filter(|_| kind != DeviceKind::Root)
            .and_then(|udisks| udisks.block(Path::new(disk.name())))
            .map(|block| block.label.clone())
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| kind_name(kind))
    }

    /// Only what UDisks knows: not a network share, for example.
    pub fn can_eject(&self, disk: &Disk) -> bool {
        self.0.as_ref().is_some_and(|udisks| udisks.block(Path::new(disk.name())).is_some())
    }

    pub fn mountable(&self) -> Vec<Device> {
        self.0.as_ref().map(mountable_devices).unwrap_or_default()
    }
}

fn mountable_devices(udisks: &Snapshot) -> Vec<Device> {
    const DISC_FILE_SYSTEMS: [&str; 2] = ["iso9660", "udf"];

    udisks.mountable()
        .map(|block| {
            let drive = udisks.drive(block);
            let kind = if drive.is_some_and(|drive| drive.optical) || DISC_FILE_SYSTEMS.contains(&block.file_system.as_str()) {
                DeviceKind::Disc
            } else if drive.is_some_and(|drive| drive.removable) {
                DeviceKind::Usb
            } else {
                DeviceKind::HardDrive
            };
            // Like other file managers: the size tells apart the partitions without a label
            let name = match block.label.as_str() {
                "" => format!("{} volume", format_size(block.size)),
                label => label.to_string(),
            };
            Device {
                id: block.device.to_string_lossy().to_string(),
                name,
                mount_point: None,
                total: block.size,
                available: 0,
                kind,
                filesystem: block.file_system.clone(),
                ejectable: false,
            }
        })
        .collect()
}

pub fn mount(id: &str) -> Result<PathBuf, DeviceError> {
    udisks::mount(Path::new(id))
}

pub fn eject(id: &str) -> Result<(), DeviceError> {
    udisks::eject(Path::new(id))
}

/// What tells two mounts of the same device apart from two devices.
pub fn device_id(disk: &Disk) -> &OsStr {
    disk.name()
}

pub fn is_root(mount_point: &Path) -> bool {
    mount_point == Path::new("/")
}

/// Allows the root, and the mounts in the places where the
/// system mounts the user's disks or inside the user's home.
pub fn is_user_mount(mount_point: &Path, file_system: &OsStr, home: Option<&Path>) -> bool {
    // Rootless containers mount their layers inside the home too
    const INTERNAL_FILE_SYSTEMS: [&str; 4] = ["overlay", "squashfs", "nsfs", "autofs"];
    const USER_MOUNT_FOLDERS: [&str; 3] = ["/run/media", "/media", "/mnt"];

    if INTERNAL_FILE_SYSTEMS.iter().any(|internal| file_system == *internal) {
        return false;
    }
    let inside = |folder: &Path| mount_point.starts_with(folder) && mount_point != folder;
    mount_point == Path::new("/")
        || USER_MOUNT_FOLDERS.iter().any(|folder| inside(Path::new(folder)))
        || home.is_some_and(inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(mount_point: &str, file_system: &str) -> bool {
        is_user_mount(Path::new(mount_point), OsStr::new(file_system), Some(Path::new("/home/user")))
    }

    #[test]
    fn the_root_and_the_users_disks_are_shown() {
        assert!(shown("/", "btrfs"));
        assert!(shown("/run/media/user/USB", "vfat"));
        assert!(shown("/media/backup", "ext4"));
        assert!(shown("/mnt/nas", "nfs"));
        assert!(shown("/home/user/remote", "fuse.sshfs"));
    }

    #[test]
    fn the_mounts_internal_to_the_system_are_hidden() {
        assert!(!shown("/boot", "ext4"));
        assert!(!shown("/boot/efi", "vfat"));
        assert!(!shown("/home", "btrfs"));
        assert!(!shown("/var/lib/docker/overlay2/abc/merged", "overlay"));
        assert!(!shown("/home/user/.local/share/docker/overlay2/abc/merged", "overlay"));
        assert!(!shown("/mnt", "ext4"));
        assert!(!shown("/home/user", "ext4"));
    }
}
