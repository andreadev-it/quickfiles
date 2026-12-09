use std::collections::HashSet;
use std::env::home_dir;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sysinfo::{Disk, DiskKind, Disks};
use thiserror::Error;

#[cfg(target_os = "linux")]
mod udisks;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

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

/// The file systems meant for the user: the mounted ones, then, on Linux
/// and macOS, the ones that can be mounted.
pub fn list_devices() -> Vec<Device> {
    #[cfg(target_os = "linux")]
    let udisks = udisks::Snapshot::read()
        .inspect_err(|e| log::warn!("Listing the devices without UDisks: {e}"))
        .ok();
    #[cfg(not(target_os = "linux"))]
    let udisks = None::<()>;

    let home = home_dir();
    let mut seen = HashSet::new();
    let mounted = Disks::new_with_refreshed_list()
        .list()
        .iter()
        // sysinfo lists every mount, also the ones internal to the system
        .filter(|disk| is_user_mount(disk.mount_point(), disk.file_system(), home.as_deref()))
        // A device mounted more than once, like a bind mount, is shown at its first mount
        .filter(|disk| seen.insert(device_id(disk).to_os_string()))
        .map(|disk| {
            let kind = device_kind(disk);
            // The system's disk keeps its own name, not the label of its partition
            let label = (kind != DeviceKind::Root).then(|| device_label(disk, udisks.as_ref())).flatten();
            Device {
                id: device_id(disk).to_string_lossy().to_string(),
                name: label.unwrap_or_else(|| device_name(disk, &kind)),
                mount_point: Some(disk.mount_point().to_path_buf()),
                total: disk.total_space(),
                available: disk.available_space(),
                filesystem: disk.file_system().to_string_lossy().to_string(),
                ejectable: kind != DeviceKind::Root && can_eject(disk, udisks.as_ref()),
                kind,
            }
        })
        .collect::<Vec<_>>();

    #[cfg(target_os = "linux")]
    let mountable = udisks.as_ref().map(mountable_devices).unwrap_or_default();
    #[cfg(target_os = "macos")]
    let mountable = macos::mountable_devices();
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let mountable = Vec::new();

    mounted.into_iter().chain(mountable).collect()
}

/// How long the system's notices must stop before the change is told: a
/// disk plugged in sends many, for the drive, its partitions and their mounts.
const SETTLE: Duration = Duration::from_millis(300);

/// Windows gives a drive its letter a little after telling that the volume
/// arrived: the change is told again after this long.
#[cfg(windows)]
const AGAIN_AFTER: Option<Duration> = Some(Duration::from_secs(2));
#[cfg(not(windows))]
const AGAIN_AFTER: Option<Duration> = None;

/// Calls `on_change`, on a thread of its own, each time the disks change,
/// by quickfiles or another program: one is plugged in or removed, mounted
/// or unmounted. Once for a burst of notices; watches until the process ends.
pub fn watch(on_change: impl Fn() + Send + 'static) {
    let (sender, receiver) = mpsc::channel();
    #[cfg(target_os = "linux")]
    thread::spawn(move || udisks::listen(sender));
    #[cfg(target_os = "macos")]
    thread::spawn(move || macos::listen(sender));
    #[cfg(windows)]
    windows::listen(sender);
    thread::spawn(move || {
        while receiver.recv().is_ok() {
            told_after_settling(&receiver, &on_change);
        }
    });
}

/// Calls `on_change` once the notices stop, and again `AGAIN_AFTER` unless
/// new ones arrive meanwhile, which start over.
fn told_after_settling(receiver: &Receiver<()>, on_change: &impl Fn()) {
    loop {
        while receiver.recv_timeout(SETTLE).is_ok() {}
        on_change();
        let Some(delay) = AGAIN_AFTER else { return };
        match receiver.recv_timeout(delay) {
            Ok(()) => continue,
            Err(RecvTimeoutError::Timeout) => return on_change(),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Mounts the device and returns where.
pub fn mount(id: &str) -> Result<PathBuf, DeviceError> {
    #[cfg(target_os = "linux")]
    return udisks::mount(Path::new(id));
    #[cfg(target_os = "macos")]
    return macos::mount(id);
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = id;
        Err(DeviceError::NotSupported)
    }
}

/// Makes the device safe to pull out: on Linux it unmounts it, and powers
/// off the drive when it can, like a USB stick; on Windows it removes the
/// device, as "Safely Remove Hardware" does; on macOS it ejects the disk,
/// as the Finder does.
pub fn eject(id: &str) -> Result<(), DeviceError> {
    #[cfg(target_os = "linux")]
    return udisks::eject(Path::new(id));
    #[cfg(windows)]
    return windows::eject(Path::new(id));
    #[cfg(target_os = "macos")]
    return macos::eject(Path::new(id));
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = id;
        Err(DeviceError::NotSupported)
    }
}

/// The label UDisks knows, which sysinfo doesn't give on Linux.
#[cfg(target_os = "linux")]
fn device_label(disk: &Disk, udisks: Option<&udisks::Snapshot>) -> Option<String> {
    udisks?.block(Path::new(disk.name()))
        .map(|block| block.label.clone())
        .filter(|label| !label.is_empty())
}

#[cfg(not(target_os = "linux"))]
fn device_label(_disk: &Disk, _udisks: Option<&()>) -> Option<String> {
    None
}

/// Only what UDisks knows: not a network share, for example.
#[cfg(target_os = "linux")]
fn can_eject(disk: &Disk, udisks: Option<&udisks::Snapshot>) -> bool {
    udisks.is_some_and(|udisks| udisks.block(Path::new(disk.name())).is_some())
}

#[cfg(windows)]
fn can_eject(disk: &Disk, _udisks: Option<&()>) -> bool {
    windows::can_eject(disk.mount_point(), disk.is_removable())
}

/// Every volume the user sees, as in the Finder: the system's disk is left out before.
#[cfg(target_os = "macos")]
fn can_eject(_disk: &Disk, _udisks: Option<&()>) -> bool {
    true
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn can_eject(_disk: &Disk, _udisks: Option<&()>) -> bool {
    false
}

#[cfg(target_os = "linux")]
fn mountable_devices(udisks: &udisks::Snapshot) -> Vec<Device> {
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
                "" => format!("{} volume", crate::files::format_size(block.size)),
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

fn device_kind(disk: &Disk) -> DeviceKind {
    const DISC_FILE_SYSTEMS: [&str; 3] = ["iso9660", "udf", "cdfs"];

    let file_system = disk.file_system().to_string_lossy().to_lowercase();
    if is_root(disk.mount_point()) {
        DeviceKind::Root
    } else if has_email(&disk.name().to_string_lossy()) {
        DeviceKind::Cloud
    } else if DISC_FILE_SYSTEMS.contains(&file_system.as_str()) {
        DeviceKind::Disc
    } else if disk.is_removable() {
        DeviceKind::Usb
    } else if matches!(disk.kind(), DiskKind::HDD | DiskKind::SSD) {
        DeviceKind::HardDrive
    } else {
        DeviceKind::Unknown
    }
}

/// Whether a word of the label looks like an email, as in Google Drive's
/// "name@gmail.com - Google Drive".
fn has_email(label: &str) -> bool {
    label.split_whitespace().any(|word| {
        word.split_once('@').is_some_and(|(user, domain)| {
            !user.is_empty() && domain.contains('.') && domain.split('.').all(|part| !part.is_empty())
        })
    })
}

/// What tells two mounts of the same device apart from two devices.
#[cfg(target_os = "linux")]
fn device_id(disk: &Disk) -> &OsStr {
    disk.name()
}

/// The name is the volume label, shared by the volumes without one or with the same one.
#[cfg(not(target_os = "linux"))]
fn device_id(disk: &Disk) -> &OsStr {
    disk.mount_point().as_os_str()
}

#[cfg(not(target_os = "linux"))]
fn device_name(disk: &Disk, kind: &DeviceKind) -> String {
    let name = if disk.name() != "" {
        disk.name().to_string_lossy().to_string()
    } else {
        match kind {
            DeviceKind::Root => "Computer".to_string(),
            DeviceKind::Disc => "Disk drive".to_string(),
            DeviceKind::Usb => "Removable drive".to_string(),
            DeviceKind::HardDrive => "Hard Drive/SSD".to_string(),
            DeviceKind::Cloud => "Cloud drive".to_string(),
            DeviceKind::Unknown => "Unknown drive".to_string(),
        }
    };
    with_drive_letter(name, disk.mount_point())
}

/// Like Explorer, "KINGSTON (E:)": the labels alone can be missing or repeated.
#[cfg(windows)]
fn with_drive_letter(name: String, mount_point: &Path) -> String {
    format!("{name} ({})", mount_point.to_string_lossy().trim_end_matches('\\'))
}

#[cfg(not(any(windows, target_os = "linux")))]
fn with_drive_letter(name: String, _mount_point: &Path) -> String {
    name
}

#[cfg(target_os = "linux")]
fn device_name(_: &Disk, kind: &DeviceKind) -> String {
    match kind {
        DeviceKind::Root => "Computer".to_string(),
        DeviceKind::Disc => "Disk drive".to_string(),
        DeviceKind::Usb => "Removable drive".to_string(),
        DeviceKind::HardDrive => "Hard Drive/SSD".to_string(),
        DeviceKind::Cloud => "Cloud drive".to_string(),
        DeviceKind::Unknown => "Unknown drive".to_string(),
    }
}

#[cfg(unix)]
fn is_root(mount_point: &Path) -> bool {
    mount_point == Path::new("/")
}

/// The drive Windows is installed on, `C:\` unless changed at install.
#[cfg(not(unix))]
fn is_root(mount_point: &Path) -> bool {
    let system_drive = std::env::var_os("SystemDrive").unwrap_or_else(|| "C:".into());
    mount_point == Path::new(&system_drive).join("\\")
}

/// Allows the root, and the mounts in the places where the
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

    #[test]
    fn a_burst_of_notices_is_told_once() {
        let (sender, receiver) = mpsc::channel();
        for _ in 0..3 {
            sender.send(()).unwrap();
        }
        drop(sender);
        let told = std::cell::Cell::new(0);
        receiver.recv().unwrap();
        told_after_settling(&receiver, &|| told.set(told.get() + 1));
        // With the sender gone, not even Windows' second call comes
        assert_eq!(told.get(), 1);
    }

    #[test]
    fn a_label_with_an_email_is_a_cloud_drive() {
        assert!(has_email("name@gmail.com - Go..."));
        assert!(has_email("first.last@company.co.uk -..."));
        assert!(!has_email("Data"));
        assert!(!has_email("@home"));
        assert!(!has_email("me@localhost"));
        assert!(!has_email("name@gmail."));
    }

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
