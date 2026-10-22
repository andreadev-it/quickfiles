use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sysinfo::Disks;

/// A mounted disk: a drive like `C:\` on Windows, a mount point like `/` on Linux.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    #[serde(with = "crate::paths::native")]
    pub mount_point: PathBuf,
    pub total: u64,
    pub available: u64,
}

pub fn list_devices() -> Vec<Device> {
    // sysinfo already skips the virtual file systems (proc, tmpfs, snaps...)
    Disks::new_with_refreshed_list()
        .list()
        .iter()
        // The boot mounts are not meant to be browsed
        .filter(|disk| !is_system_mount(disk.mount_point()))
        .map(|disk| Device {
            name: disk.name().to_string_lossy().into_owned(),
            mount_point: disk.mount_point().to_path_buf(),
            total: disk.total_space(),
            available: disk.available_space(),
        })
        .collect()
}

fn is_system_mount(mount_point: &Path) -> bool {
    mount_point.starts_with("/boot")
}
