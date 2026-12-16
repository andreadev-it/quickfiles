//! Mounting and ejecting on macOS with `diskutil`, part of the system. Its
//! plists are read as JSON, converted by `plutil`, part of the system too.

use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr;
use std::sync::mpsc::Sender;
use serde_json::Value;
use quickfiles_core::devices::{Device, DeviceError, DeviceKind};
use quickfiles_core::files::format_size;

/// The partitions macOS doesn't mount for the user: boot, recovery, firmware.
const SYSTEM_CONTENTS: [&str; 6] = ["EFI", "Apple_Boot", "Apple_APFS_ISC", "Apple_APFS_Recovery", "Apple_partition_map", "Microsoft Reserved"];

/// The volumes that macOS knows but didn't mount, like one unmounted in Disk Utility.
pub fn mountable_devices() -> Vec<Device> {
    let list = match diskutil_plist(&["list", "-plist"]) {
        Ok(list) => list,
        Err(e) => {
            log::warn!("Listing the volumes not mounted: {e}");
            return Vec::new();
        }
    };
    let disks = list["AllDisksAndPartitions"].as_array().cloned().unwrap_or_default();
    disks.iter()
        .flat_map(|disk| {
            let partitions = disk["Partitions"].as_array().into_iter().flatten();
            let volumes = disk["APFSVolumes"].as_array().into_iter().flatten();
            partitions.chain(volumes).cloned().collect::<Vec<_>>()
        })
        .filter(is_mountable)
        .filter_map(|volume| device(volume["DeviceIdentifier"].as_str()?))
        .collect()
}

/// A volume with a file system macOS recognizes, by its name, not mounted
/// and not one of the system's own.
fn is_mountable(volume: &Value) -> bool {
    let content = volume["Content"].as_str().unwrap_or_default();
    volume.get("MountPoint").is_none()
        && volume.get("VolumeName").is_some()
        && !volume["OSInternal"].as_bool().unwrap_or(false)
        && !SYSTEM_CONTENTS.contains(&content)
}

fn device(identifier: &str) -> Option<Device> {
    let info = diskutil_plist(&["info", "-plist", identifier]).ok()?;
    let size = info["TotalSize"].as_u64().or_else(|| info["Size"].as_u64()).unwrap_or(0);
    let kind = if info.get("OpticalDeviceType").is_some() {
        DeviceKind::Disc
    } else if info["RemovableMediaOrExternalDevice"].as_bool().unwrap_or(false) || !info["Internal"].as_bool().unwrap_or(true) {
        DeviceKind::Usb
    } else {
        DeviceKind::HardDrive
    };
    let name = match info["VolumeName"].as_str().unwrap_or_default() {
        "" => format!("{} volume", format_size(size)),
        name => name.to_string(),
    };
    let filesystem = ["FilesystemName", "FilesystemType", "Content"].iter()
        .find_map(|key| info[*key].as_str().filter(|value| !value.is_empty()))
        .unwrap_or_default()
        .to_string();
    Some(Device {
        id: identifier.to_string(),
        name,
        mount_point: None,
        total: size,
        available: 0,
        kind,
        filesystem,
        ejectable: false,
    })
}

/// Sends a message each time a volume is mounted or unmounted: macOS mounts
/// each one in a folder of `/Volumes`, and kqueue tells when that changes.
/// Watches until the process ends.
pub fn listen(sender: Sender<()>) {
    if let Err(e) = watch_volumes(&sender) {
        log::warn!("Not watching the disks: {e}");
    }
}

fn watch_volumes(sender: &Sender<()>) -> io::Result<()> {
    // Only to be told of changes: it doesn't keep the volume holding it from being unmounted
    let folder = unsafe { libc::open(c"/Volumes".as_ptr(), libc::O_EVTONLY) };
    if folder < 0 {
        return Err(io::Error::last_os_error());
    }
    let queue = unsafe { libc::kqueue() };
    if queue < 0 {
        return Err(io::Error::last_os_error());
    }
    let change = libc::kevent {
        ident: folder as usize,
        filter: libc::EVFILT_VNODE,
        flags: libc::EV_ADD | libc::EV_CLEAR,
        // A folder added or removed inside
        fflags: libc::NOTE_WRITE,
        data: 0,
        udata: ptr::null_mut(),
    };
    if unsafe { libc::kevent(queue, &change, 1, ptr::null_mut(), 0, ptr::null()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    loop {
        let mut event = unsafe { std::mem::zeroed::<libc::kevent>() };
        // Waits until something changes
        let received = unsafe { libc::kevent(queue, ptr::null(), 0, &mut event, 1, ptr::null()) };
        if received < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        if received > 0 && sender.send(()).is_err() {
            return Ok(());
        }
    }
}

/// Mounts the volume, like `disk4s1`, and returns where.
pub fn mount(identifier: &str) -> Result<PathBuf, DeviceError> {
    diskutil(&["mount", identifier])?;
    let info = diskutil_plist(&["info", "-plist", identifier])?;
    info["MountPoint"].as_str()
        .filter(|mount_point| !mount_point.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| DeviceError::Io("The volume was not mounted".to_string()))
}

/// Ejects the disk the volume is on, with all its volumes, as the Finder
/// does; a volume that can't be ejected, like a second one on the internal
/// disk or a network share, is unmounted.
pub fn eject(mount_point: &Path) -> Result<(), DeviceError> {
    let path = mount_point.to_string_lossy();
    match diskutil(&["eject", &path]) {
        Err(DeviceError::Io(_)) => diskutil(&["unmount", &path]).map(|_| ()),
        result => result.map(|_| ()),
    }
}

/// Runs `diskutil`, and turns its message into an error when it fails.
fn diskutil(args: &[&str]) -> Result<Vec<u8>, DeviceError> {
    let output = Command::new("diskutil").args(args).output().map_err(|e| DeviceError::Io(e.to_string()))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let message = String::from_utf8_lossy(if output.stderr.is_empty() { &output.stdout } else { &output.stderr }).trim().to_string();
    Err(diskutil_error(message))
}

fn diskutil_error(message: String) -> DeviceError {
    let lowercase = message.to_lowercase();
    // A program with files open on the volume "dissents" from unmounting it
    if lowercase.contains("dissent") || lowercase.contains("busy") || lowercase.contains("in use") {
        DeviceError::Busy
    } else if lowercase.contains("not authorized") || lowercase.contains("permission") {
        DeviceError::NotAuthorized
    } else if lowercase.contains("could not find disk") {
        DeviceError::NotFound
    } else {
        DeviceError::Io(message)
    }
}

/// Runs `diskutil` with `-plist` among `args`, and reads what it prints.
fn diskutil_plist(args: &[&str]) -> Result<Value, DeviceError> {
    let plist = diskutil(args)?;
    let mut plutil = Command::new("plutil")
        .args(["-convert", "json", "-o", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| DeviceError::Io(e.to_string()))?;
    // Small enough not to fill the pipe while plutil waits to write its output
    if let Some(mut stdin) = plutil.stdin.take() {
        stdin.write_all(&plist).map_err(|e| DeviceError::Io(e.to_string()))?;
    }
    let output = plutil.wait_with_output().map_err(|e| DeviceError::Io(e.to_string()))?;
    serde_json::from_slice(&output.stdout).map_err(|e| DeviceError::Io(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_users_volumes_not_mounted_can_be_mounted() {
        assert!(is_mountable(&json!({ "DeviceIdentifier": "disk4s1", "VolumeName": "USB", "Content": "Microsoft Basic Data" })));
        assert!(!is_mountable(&json!({ "DeviceIdentifier": "disk4s1", "VolumeName": "USB", "MountPoint": "/Volumes/USB" })));
        assert!(!is_mountable(&json!({ "DeviceIdentifier": "disk0s1", "VolumeName": "EFI", "Content": "EFI" })));
        assert!(!is_mountable(&json!({ "DeviceIdentifier": "disk3s2", "VolumeName": "Preboot", "OSInternal": true })));
        // No name: macOS doesn't know its file system, like ext4
        assert!(!is_mountable(&json!({ "DeviceIdentifier": "disk4s2", "Content": "Linux Filesystem" })));
    }

    #[test]
    fn a_program_using_the_volume_makes_it_busy() {
        let error = |message: &str| diskutil_error(message.to_string());
        assert_eq!(error("Unmount of disk4 failed: at least one volume could not be unmounted\nUnmount was dissented by PID 123 (Finder)"), DeviceError::Busy);
        assert_eq!(error("Could not find disk: disk9"), DeviceError::NotFound);
        assert_eq!(error("Something else"), DeviceError::Io("Something else".to_string()));
    }
}
