//! The disks: listing them, mounting and ejecting them, and being told when
//! they change.

use std::collections::HashSet;
use std::env::home_dir;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use quickfiles_core::devices::{Device, DeviceError, DeviceKind};
use sysinfo::{Disk, DiskKind, Disks};
use crate::system::devices as system;

/// The file systems meant for the user: the mounted ones, then, on Linux
/// and macOS, the ones that can be mounted.
pub fn list_devices() -> Vec<Device> {
    let volumes = system::Volumes::read();
    let home = home_dir();
    let mut seen = HashSet::new();
    let mounted = Disks::new_with_refreshed_list()
        .list()
        .iter()
        // sysinfo lists every mount, also the ones internal to the system
        .filter(|disk| system::is_user_mount(disk.mount_point(), disk.file_system(), home.as_deref()))
        // A device mounted more than once, like a bind mount, is shown at its first mount
        .filter(|disk| seen.insert(system::device_id(disk).to_os_string()))
        .map(|disk| {
            let kind = device_kind(disk);
            Device {
                id: system::device_id(disk).to_string_lossy().to_string(),
                name: volumes.name(disk, kind),
                mount_point: Some(disk.mount_point().to_path_buf()),
                total: disk.total_space(),
                available: disk.available_space(),
                filesystem: disk.file_system().to_string_lossy().to_string(),
                ejectable: kind != DeviceKind::Root && volumes.can_eject(disk),
                kind,
            }
        })
        .collect::<Vec<_>>();
    mounted.into_iter().chain(volumes.mountable()).collect()
}

/// How long the system's notices must stop before the change is told: a
/// disk plugged in sends many, for the drive, its partitions and their mounts.
const SETTLE: Duration = Duration::from_millis(300);

/// Calls `on_change`, on a thread of its own, each time the disks change,
/// by quickfiles or another program: one is plugged in or removed, mounted
/// or unmounted. Once for a burst of notices; watches until the process ends.
pub fn watch(on_change: impl Fn() + Send + 'static) {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || system::listen(sender));
    thread::spawn(move || {
        while receiver.recv().is_ok() {
            told_after_settling(&receiver, &on_change);
        }
    });
}

/// Calls `on_change` once the notices stop, and again after the system's
/// `AGAIN_AFTER` unless new ones arrive meanwhile, which start over.
fn told_after_settling(receiver: &Receiver<()>, on_change: &impl Fn()) {
    loop {
        while receiver.recv_timeout(SETTLE).is_ok() {}
        on_change();
        let Some(delay) = system::AGAIN_AFTER else { return };
        match receiver.recv_timeout(delay) {
            Ok(()) => continue,
            Err(RecvTimeoutError::Timeout) => return on_change(),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Mounts the device and returns where.
pub fn mount(id: &str) -> Result<PathBuf, DeviceError> {
    system::mount(id)
}

/// Makes the device safe to pull out: on Linux it unmounts it, and powers
/// off the drive when it can, like a USB stick; on Windows it removes the
/// device, as "Safely Remove Hardware" does; on macOS it ejects the disk,
/// as the Finder does.
pub fn eject(id: &str) -> Result<(), DeviceError> {
    system::eject(id)
}

fn device_kind(disk: &Disk) -> DeviceKind {
    const DISC_FILE_SYSTEMS: [&str; 3] = ["iso9660", "udf", "cdfs"];

    let file_system = disk.file_system().to_string_lossy().to_lowercase();
    if system::is_root(disk.mount_point()) {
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

/// The name of a device without a label of its own.
pub(crate) fn kind_name(kind: DeviceKind) -> String {
    let name = match kind {
        DeviceKind::Root => "Computer",
        DeviceKind::Disc => "Disk drive",
        DeviceKind::Usb => "Removable drive",
        DeviceKind::HardDrive => "Hard Drive/SSD",
        DeviceKind::Cloud => "Cloud drive",
        DeviceKind::Unknown => "Unknown drive",
    };
    name.to_string()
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
}
