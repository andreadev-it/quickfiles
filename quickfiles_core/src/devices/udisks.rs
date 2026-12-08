//! The disks as UDisks2 knows them, through D-Bus: the system service the
//! desktops mount the user's disks with, without root. When an operation
//! needs a permission, UDisks asks polkit, which shows the desktop's
//! password dialog.

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::MatchRule;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use super::DeviceError;

const SERVICE: &str = "org.freedesktop.UDisks2";
const MANAGER: &str = "/org/freedesktop/UDisks2";
const BLOCK: &str = "org.freedesktop.UDisks2.Block";
const FILESYSTEM: &str = "org.freedesktop.UDisks2.Filesystem";
const ENCRYPTED: &str = "org.freedesktop.UDisks2.Encrypted";
const DRIVE: &str = "org.freedesktop.UDisks2.Drive";
/// What UDisks puts in a property pointing to no object
const NO_OBJECT: &str = "/";

type Properties = HashMap<String, OwnedValue>;
type ManagedObjects = HashMap<OwnedObjectPath, HashMap<String, Properties>>;

/// Kept between requests; dropped after an error, so that the next request
/// connects again, like after the bus restarted.
static CONNECTION: Mutex<Option<Connection>> = Mutex::new(None);

fn connection() -> zbus::Result<Connection> {
    let mut cached = CONNECTION.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(connection) = cached.as_ref() {
        return Ok(connection.clone());
    }
    let connection = Connection::system()?;
    *cached = Some(connection.clone());
    Ok(connection)
}

fn forget_connection() {
    *CONNECTION.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

/// A device UDisks can give a file system or a partition table to: a disk,
/// a partition, an unlocked encrypted volume.
#[derive(Debug)]
pub(super) struct Block {
    object: OwnedObjectPath,
    /// Like `/dev/sdb1`
    pub device: PathBuf,
    /// The other names of the device, like `/dev/disk/by-label/...`
    symlinks: Vec<PathBuf>,
    pub label: String,
    pub file_system: String,
    /// "filesystem" for a block holding one
    usage: String,
    /// Set by the system for the devices the user shouldn't see, like a recovery partition
    ignored: bool,
    pub size: u64,
    drive: OwnedObjectPath,
    /// For an unlocked encrypted volume, the block it's stored on
    crypto_backing: OwnedObjectPath,
    /// Where its file system is mounted; `None` when it holds none
    pub mount_points: Option<Vec<PathBuf>>,
    /// For an encrypted block, its unlocked volume; `None` while locked or not encrypted
    cleartext: Option<OwnedObjectPath>,
}

/// The hardware of a disk: a USB stick, an SSD, a disc reader...
#[derive(Debug)]
pub(super) struct Drive {
    pub removable: bool,
    pub optical: bool,
    can_power_off: bool,
}

/// Everything UDisks knows, read at once.
pub(super) struct Snapshot {
    pub blocks: Vec<Block>,
    drives: HashMap<OwnedObjectPath, Drive>,
}

impl Snapshot {
    pub fn read() -> Result<Self, DeviceError> {
        let objects: ManagedObjects = call(MANAGER, "org.freedesktop.DBus.ObjectManager", "GetManagedObjects", &())?;
        let mut blocks = Vec::new();
        let mut drives = HashMap::new();
        for (object, interfaces) in objects {
            if let Some(drive) = interfaces.get(DRIVE) {
                drives.insert(object.clone(), Drive {
                    removable: flag(drive, "Removable") || flag(drive, "MediaRemovable"),
                    optical: flag(drive, "Optical"),
                    can_power_off: flag(drive, "CanPowerOff"),
                });
            }
            let Some(block) = interfaces.get(BLOCK) else { continue };
            blocks.push(Block {
                device: byte_path(block, "Device").unwrap_or_default(),
                symlinks: byte_paths(block, "Symlinks"),
                label: text(block, "IdLabel"),
                file_system: text(block, "IdType"),
                usage: text(block, "IdUsage"),
                ignored: flag(block, "HintIgnore"),
                size: block.get("Size").and_then(|value| u64::try_from(&**value).ok()).unwrap_or(0),
                drive: object_path(block, "Drive"),
                crypto_backing: object_path(block, "CryptoBackingDevice"),
                mount_points: interfaces.get(FILESYSTEM).map(|filesystem| byte_paths(filesystem, "MountPoints")),
                cleartext: interfaces.get(ENCRYPTED)
                    .map(|encrypted| object_path(encrypted, "CleartextDevice"))
                    .filter(|cleartext| cleartext.as_str() != NO_OBJECT),
                object,
            });
        }
        Ok(Self { blocks, drives })
    }

    /// The block of `device`, by any of its names, like `/dev/sdb1` or `/dev/mapper/luks-...`.
    pub fn block(&self, device: &Path) -> Option<&Block> {
        // `/dev/mapper/...` links to `/dev/dm-...`
        let canonical = device.canonicalize().ok();
        let names = [Some(device), canonical.as_deref()];
        self.blocks.iter().find(|block| names.iter().flatten().any(|name| {
            block.device == *name || block.symlinks.iter().any(|link| link == name)
        }))
    }

    /// The drive `block` is on; for an unlocked volume, that of its encrypted block.
    fn drive_path<'a>(&'a self, block: &'a Block) -> Option<&'a OwnedObjectPath> {
        let block = match block.crypto_backing.as_str() {
            NO_OBJECT => block,
            backing => self.blocks.iter().find(|other| other.object.as_str() == backing)?,
        };
        (block.drive.as_str() != NO_OBJECT).then_some(&block.drive)
    }

    pub fn drive(&self, block: &Block) -> Option<&Drive> {
        self.drive_path(block).and_then(|path| self.drives.get(path))
    }

    /// The file systems not mounted that the user may want to mount.
    pub fn mountable(&self) -> impl Iterator<Item = &Block> {
        // Not meant to be mounted by hand, like the images of snap packages
        const INTERNAL_FILE_SYSTEMS: [&str; 1] = ["squashfs"];
        self.blocks.iter().filter(|block| {
            block.usage == "filesystem"
                && !block.ignored
                && !INTERNAL_FILE_SYSTEMS.contains(&block.file_system.as_str())
                && block.mount_points.as_ref().is_some_and(Vec::is_empty)
        })
    }
}

/// How long the signals must stop before the change is told: a disk plugged
/// in sends many, for the drive, its partitions and their mounts.
const SETTLE: Duration = Duration::from_millis(300);

/// Calls `on_change`, on a thread of its own, after a disk is plugged in or
/// removed, mounted or unmounted, by quickfiles or another program: once for
/// a burst of signals. Watches until the process ends.
pub(super) fn watch(on_change: impl Fn() + Send + 'static) {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || listen(sender));
    thread::spawn(move || {
        while receiver.recv().is_ok() {
            while receiver.recv_timeout(SETTLE).is_ok() {}
            on_change();
        }
    });
}

/// Sends a message for each signal of UDisks, until the bus goes away.
fn listen(sender: Sender<()>) {
    let messages = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(SERVICE)
        .and_then(|rule| rule.path_namespace(MANAGER))
        .map(|rule| rule.build())
        .and_then(|rule| MessageIterator::for_match_rule(rule, &Connection::system()?, None));
    let messages = match messages {
        Ok(messages) => messages,
        Err(e) => {
            log::warn!("Not watching the disks: {e}");
            return;
        }
    };
    for message in messages {
        if let Err(e) = message {
            log::warn!("Stopped watching the disks: {e}");
            return;
        }
        if sender.send(()).is_err() {
            return;
        }
    }
}

/// Mounts the file system on `device` where UDisks chooses, like
/// `/run/media/<user>/<label>`, and returns that folder.
pub(super) fn mount(device: &Path) -> Result<PathBuf, DeviceError> {
    let snapshot = Snapshot::read()?;
    let block = snapshot.block(device).ok_or(DeviceError::NotFound)?;
    match &block.mount_points {
        None => Err(DeviceError::NotSupported),
        // Mounted meanwhile, by another program
        Some(mount_points) if !mount_points.is_empty() => Ok(mount_points[0].clone()),
        Some(_) => {
            let mount_point: String = call(block.object.as_str(), FILESYSTEM, "Mount", &(no_options(),))?;
            Ok(PathBuf::from(mount_point))
        }
    }
}

/// Unmounts the file system on `device`. When its drive can be powered off,
/// like a USB stick, it also unmounts the other file systems on the drive,
/// locks its encrypted volumes and powers it off, so that it can be pulled out.
pub(super) fn eject(device: &Path) -> Result<(), DeviceError> {
    let snapshot = Snapshot::read()?;
    let block = snapshot.block(device).ok_or(DeviceError::NotFound)?;
    let drive = snapshot.drive_path(block)
        .filter(|path| snapshot.drives.get(*path).is_some_and(|drive| drive.can_power_off));
    let Some(drive) = drive else {
        return unmount(block);
    };
    let on_drive: Vec<&Block> = snapshot.blocks.iter()
        .filter(|other| snapshot.drive_path(other) == Some(drive))
        .collect();
    // The unlocked volumes are on the drive too: they are unmounted before being locked
    for other in &on_drive {
        unmount(other)?;
    }
    for other in on_drive.iter().filter(|other| other.cleartext.is_some()) {
        call::<()>(other.object.as_str(), ENCRYPTED, "Lock", &(no_options(),))?;
    }
    call::<()>(drive.as_str(), DRIVE, "PowerOff", &(no_options(),))
}

/// Does nothing when `block` isn't mounted.
fn unmount(block: &Block) -> Result<(), DeviceError> {
    if block.mount_points.as_ref().is_none_or(Vec::is_empty) {
        return Ok(());
    }
    call(block.object.as_str(), FILESYSTEM, "Unmount", &(no_options(),))
}

fn no_options() -> HashMap<&'static str, Value<'static>> {
    HashMap::new()
}

/// Calls a method of UDisks and waits for it as long as it takes: the user
/// may be typing a password in polkit's dialog.
fn call<R>(object: &str, interface: &str, method: &str, body: &(impl serde::Serialize + zbus::zvariant::DynamicType)) -> Result<R, DeviceError>
where
    R: for<'d> zbus::zvariant::DynamicDeserialize<'d>,
{
    let reply = connection()
        .and_then(|connection| connection.call_method(Some(SERVICE), object, Some(interface), method, body));
    match reply {
        Ok(reply) => reply.body().deserialize().map_err(|e| DeviceError::Io(e.to_string())),
        Err(zbus::Error::MethodError(name, message, _)) => Err(method_error(name.as_str(), message)),
        Err(e) => {
            forget_connection();
            Err(DeviceError::Io(e.to_string()))
        }
    }
}

fn method_error(name: &str, message: Option<String>) -> DeviceError {
    match name.strip_prefix("org.freedesktop.UDisks2.Error.") {
        // Closing polkit's dialog
        Some("NotAuthorizedDismissed" | "Cancelled") => DeviceError::Cancelled,
        Some("NotAuthorized" | "NotAuthorizedCanObtain") => DeviceError::NotAuthorized,
        Some("DeviceBusy") => DeviceError::Busy,
        // Without UDisks, nothing on the bus has its name
        _ if name == "org.freedesktop.DBus.Error.ServiceUnknown" => DeviceError::NotSupported,
        _ => DeviceError::Io(message.unwrap_or_else(|| name.to_string())),
    }
}

fn flag(properties: &Properties, name: &str) -> bool {
    properties.get(name).and_then(|value| bool::try_from(&**value).ok()).unwrap_or(false)
}

fn text(properties: &Properties, name: &str) -> String {
    properties.get(name).and_then(|value| String::try_from(&**value).ok()).unwrap_or_default()
}

fn object_path(properties: &Properties, name: &str) -> OwnedObjectPath {
    properties.get(name)
        .and_then(|value| OwnedObjectPath::try_from(value.try_clone().ok()?).ok())
        .unwrap_or_else(|| OwnedObjectPath::try_from(NO_OBJECT).expect("\"/\" is an object path"))
}

/// A path UDisks sends as bytes ending with a 0.
fn byte_path(properties: &Properties, name: &str) -> Option<PathBuf> {
    properties.get(name).and_then(|value| path_from_bytes(value))
}

fn byte_paths(properties: &Properties, name: &str) -> Vec<PathBuf> {
    match properties.get(name).map(|value| &**value) {
        Some(Value::Array(paths)) => paths.inner().iter().filter_map(path_from_bytes).collect(),
        _ => Vec::new(),
    }
}

fn path_from_bytes(value: &Value) -> Option<PathBuf> {
    let Value::Array(bytes) = value else { return None };
    let mut bytes: Vec<u8> = bytes.inner().iter().filter_map(|byte| u8::try_from(byte).ok()).collect();
    if bytes.last() == Some(&0) {
        bytes.pop();
    }
    (!bytes.is_empty()).then(|| PathBuf::from(OsString::from_vec(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_the_password_dialog_cancels() {
        let error = |name| method_error(name, Some("message".to_string()));
        assert_eq!(error("org.freedesktop.UDisks2.Error.NotAuthorizedDismissed"), DeviceError::Cancelled);
        assert_eq!(error("org.freedesktop.UDisks2.Error.NotAuthorizedCanObtain"), DeviceError::NotAuthorized);
        assert_eq!(error("org.freedesktop.UDisks2.Error.DeviceBusy"), DeviceError::Busy);
        assert_eq!(error("org.freedesktop.UDisks2.Error.Failed"), DeviceError::Io("message".to_string()));
    }

    #[test]
    fn paths_lose_their_final_zero() {
        let value = Value::from(b"/dev/sdb1\0".to_vec());
        assert_eq!(path_from_bytes(&value), Some(PathBuf::from("/dev/sdb1")));
        assert_eq!(path_from_bytes(&Value::from(vec![0u8])), None);
    }
}
