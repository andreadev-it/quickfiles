use std::path::{Path, PathBuf};

use sysinfo::Disks;

/// A mounted disk: a drive like `C:\` on Windows, a mount point like `/` on Linux.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub name: String,
    pub mount_point: PathBuf,
    pub total: u64,
    pub available: u64,
}

/// Lists the mounted disks the user can browse.
/// `sysinfo` already skips the virtual file systems (`proc`, `tmpfs`, snaps...).
pub fn list_devices() -> Vec<Device> {
    Disks::new_with_refreshed_list()
        .list()
        .iter()
        .filter(|disk| !is_system_mount(disk.mount_point()))
        .map(|disk| Device {
            name: disk.name().to_string_lossy().into_owned(),
            mount_point: disk.mount_point().to_path_buf(),
            total: disk.total_space(),
            available: disk.available_space(),
        })
        .collect()
}

/// Mounts used by the system to boot, not meant to be browsed.
fn is_system_mount(mount_point: &Path) -> bool {
    mount_point.starts_with("/boot")
}
