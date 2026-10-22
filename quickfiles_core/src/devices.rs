use std::collections::HashSet;
use std::env::home_dir;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sysinfo::Disks;

/// A disk the user browses: a drive like `C:\` on Windows, the system disk or
/// a removable or network one on Linux and macOS.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    #[serde(with = "crate::paths::native")]
    pub mount_point: PathBuf,
    pub total: u64,
    pub available: u64,
}

/// The mounted file systems meant for the user. sysinfo lists every mount,
/// including the ones internal to the system, like the containers' layers.
pub fn list_devices() -> Vec<Device> {
    let home = home_dir();
    let mut seen = HashSet::new();
    Disks::new_with_refreshed_list()
        .list()
        .iter()
        .filter(|disk| is_user_mount(disk.mount_point(), disk.file_system(), home.as_deref()))
        // A device mounted more than once, like a bind mount, is shown at its first mount
        .filter(|disk| seen.insert(disk.name().to_os_string()))
        .map(|disk| Device {
            name: disk.name().to_string_lossy().into_owned(),
            mount_point: disk.mount_point().to_path_buf(),
            total: disk.total_space(),
            available: disk.available_space(),
        })
        .collect()
}

/// Like GIO's file managers: the root, and the mounts in the places where the
/// system mounts the user's disks or inside the user's home.
#[cfg(target_os = "linux")]
fn is_user_mount(mount_point: &Path, file_system: &OsStr, home: Option<&Path>) -> bool {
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

#[cfg(target_os = "macos")]
fn is_user_mount(mount_point: &Path, _file_system: &OsStr, _home: Option<&Path>) -> bool {
    let volumes = Path::new("/Volumes");
    mount_point == Path::new("/") || (mount_point.starts_with(volumes) && mount_point != volumes)
}

/// Windows lists only its drives.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn is_user_mount(_mount_point: &Path, _file_system: &OsStr, _home: Option<&Path>) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(mount_point: &str, file_system: &str, home: &str) -> bool {
        is_user_mount(Path::new(mount_point), OsStr::new(file_system), Some(Path::new(home)))
    }

    #[cfg(target_os = "linux")]
    mod linux {
        const HOME: &str = "/home/user";

        fn shown(mount_point: &str, file_system: &str) -> bool {
            super::shown(mount_point, file_system, HOME)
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

    #[cfg(target_os = "macos")]
    mod macos {
        const HOME: &str = "/Users/user";

        fn shown(mount_point: &str, file_system: &str) -> bool {
            super::shown(mount_point, file_system, HOME)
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

    #[cfg(target_os = "windows")]
    mod windows {
        const HOME: &str = r"C:\Users\user";

        fn shown(mount_point: &str, file_system: &str) -> bool {
            super::shown(mount_point, file_system, HOME)
        }

        #[test]
        fn every_drive_is_shown() {
            assert!(shown(r"C:\", "NTFS"));
            assert!(shown(r"D:\", "FAT32"));
            assert!(shown(r"E:\", "exFAT"));
            assert!(shown(r"Z:\", "CIFS"));
        }
    }
}
