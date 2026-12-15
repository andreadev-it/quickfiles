//! Messages between the UI and the daemon. Each one is encoded with postcard
//! and preceded by its length, a little-endian `u32`.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use interprocess::local_socket::{GenericFilePath, GenericNamespaced, Name, NameType, ToFsName, ToNsName};
use serde::{Deserialize, Serialize};
use serde::de::DeserializeOwned;
use thiserror::Error;
use crate::devices::{Device, DeviceError, MountPoint};
use crate::files::{FileOpError, ItemDetails, LoadDirError, QuickItem, Thumbnail, ThumbnailError, WalkBatch, WalkOptions};

/// Far above any real message: it only stops a corrupted length from
/// allocating gigabytes.
const MAX_MESSAGE_LEN: u32 = 64 * 1024 * 1024;

pub type RequestId = u64;

/// The daemon's socket. Its name carries the version, so that a client never
/// talks to a daemon of another build, like one still running after an update.
/// In clean mode it also carries the name of the clean folder: each clean
/// window has a daemon of its own, which shares no setting with the others.
pub fn socket_name() -> io::Result<Name<'static>> {
    let prefix = crate::paths::clean_root()
        .and_then(|root| root.file_name())
        .map_or("quickfiles".into(), |name| name.to_string_lossy());
    let file_name = format!("{prefix}-{}.sock", env!("CARGO_PKG_VERSION"));
    // macOS has no namespace for sockets: they need a file
    if GenericNamespaced::is_supported() {
        file_name.to_ns_name::<GenericNamespaced>()
    } else {
        std::env::temp_dir().join(file_name).to_fs_name::<GenericFilePath>()
    }
}

/// What the UI asks the daemon.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub enum Request {
    /// The items of `path`. `is_navigation` when the user went to that
    /// folder: the daemon counts it among the folders visited (see `FrequentFolders`)
    ListDir {
        id: RequestId,
        #[serde(with = "crate::paths::native")]
        path: PathBuf,
        is_navigation: bool,
    },
    /// The folders the user goes to, those visited most often and most
    /// recently first, answered with `Response::FrequentFolders`
    FrequentFolders {
        id: RequestId,
    },
    /// Removes `path` from the frequent folders; nothing answers it
    ForgetFolder {
        #[serde(with = "crate::paths::native")]
        path: PathBuf,
    },
    ListDevices {
        id: RequestId,
    },
    /// Mounts the device with this `Device::id`. It can wait for the user
    /// to type a password in the system's dialog
    Mount {
        id: RequestId,
        device: String,
    },
    /// Ejects the device with this `Device::id` (see `devices::eject`)
    Eject {
        id: RequestId,
        device: String,
    },
    /// Moves, copies or deletes items, one after the other, answered with a
    /// `Response::FileOps` for each until one is `done`. The daemon does them
    /// all even when the client disconnects or cancels: it just stops answering.
    FileOps {
        id: RequestId,
        ops: Vec<FileOp>,
    },
    InspectItem {
        id: RequestId,
        #[serde(with = "crate::paths::native")]
        path: PathBuf,
    },
    Thumbnail {
        id: RequestId,
        #[serde(with = "crate::paths::native")]
        path: PathBuf,
    },
    /// The items of `root` and of all its subfolders, answered with
    /// `Response::Walk` batches until one is `done`
    Walk {
        id: RequestId,
        #[serde(with = "crate::paths::native")]
        root: PathBuf,
        options: WalkOptions,
    },
    /// Stops answering the request `id`, like a walk whose items nobody waits for anymore
    Cancel {
        id: RequestId,
    },
    /// Sends `event` to every other client, as a `Response::Event`; nothing answers it
    Broadcast {
        event: AppEvent,
    },
}

/// Something that changed that the clients should know about: one of the
/// UI's own files, changed by a client, which the daemon only passes on, or
/// the disks, which the daemon tells about itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppEvent {
    /// The markers file was saved
    MarkersChanged,
    /// The configuration file and the keymap were read again, and the other windows should read them too
    ConfigReloaded,
    /// A disk was plugged in or removed, mounted or unmounted
    DevicesChanged,
}

impl Request {
    /// The id the answers carry; `None` for a request nothing answers.
    pub fn id(&self) -> Option<RequestId> {
        match self {
            Self::ListDir { id, .. } | Self::ListDevices { id } | Self::FileOps { id, .. }
            | Self::InspectItem { id, .. } | Self::Thumbnail { id, .. } | Self::Walk { id, .. }
            | Self::Mount { id, .. } | Self::Eject { id, .. } | Self::Cancel { id }
            | Self::FrequentFolders { id } => Some(*id),
            Self::Broadcast { .. } | Self::ForgetFolder { .. } => None,
        }
    }

    /// Whether answering may take long, like reading a whole tree of folders:
    /// the daemon answers it apart, so the requests after it don't wait.
    pub fn is_slow(&self) -> bool {
        matches!(self, Self::Walk { .. } | Self::FileOps { .. } | Self::Mount { .. } | Self::Eject { .. })
    }
}

/// One of the changes of a `Request::FileOps`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FileOp {
    /// Moves `from` to `to`; an existing `to` is an error unless `overwrite`
    Move {
        #[serde(with = "crate::paths::native")]
        from: PathBuf,
        #[serde(with = "crate::paths::native")]
        to: PathBuf,
        overwrite: bool,
    },
    /// Copies `from` to `to`; an existing `to` is an error unless `overwrite`
    Copy {
        #[serde(with = "crate::paths::native")]
        from: PathBuf,
        #[serde(with = "crate::paths::native")]
        to: PathBuf,
        overwrite: bool,
    },
    Trash {
        #[serde(with = "crate::paths::native")]
        path: PathBuf,
    },
    /// Deletes for good
    Delete {
        #[serde(with = "crate::paths::native")]
        path: PathBuf,
    },
    /// Creates the item at `fragments` inside `folder`, with the folders
    /// before it that are missing; the item is a folder when `is_dir`.
    /// Each fragment must be a plain name: nothing may leave `folder`
    Create {
        #[serde(with = "crate::paths::native")]
        folder: PathBuf,
        fragments: Vec<String>,
        is_dir: bool,
    },
}

/// Where a `Request::FileOps` the daemon is doing has got to, whichever client
/// asked for it: a snapshot, replaced with each update.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobStatus {
    pub id: u64,
    /// How much of the job is done, in files copied or moved, and in items
    /// trashed or deleted; an item that is only renamed counts as one file
    pub done: u64,
    pub total: u64,
    /// The change being done
    pub current: FileOp,
}

impl Response {
    /// The request answered; `None` for the news sent to every client.
    pub fn id(&self) -> Option<RequestId> {
        match self {
            Self::ListDir { id, .. } | Self::ListDevices { id, .. } | Self::FileOps { id, .. }
            | Self::InspectItem { id, .. } | Self::Thumbnail { id, .. } | Self::Walk { id, .. }
            | Self::Mount { id, .. } | Self::Eject { id, .. } | Self::FrequentFolders { id, .. } => Some(*id),
            Self::Jobs { .. } | Self::Event { .. } => None,
        }
    }

    /// Whether no other response to the same request follows.
    pub fn is_last(&self) -> bool {
        match self {
            Self::Walk { result: Ok(batch), .. } => batch.done,
            Self::FileOps { done, .. } => *done,
            _ => true,
        }
    }
}

/// One of the folders of a `Response::FrequentFolders`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrequentFolder {
    #[serde(with = "crate::paths::native")]
    pub path: PathBuf,
}

/// The daemon's answers, each with the id of the request it answers, and its
/// news for every client.
#[derive(Debug, Serialize, Deserialize)]
pub enum Response {
    ListDir {
        id: RequestId,
        result: Result<Vec<QuickItem>, LoadDirError>,
    },
    FrequentFolders {
        id: RequestId,
        folders: Vec<FrequentFolder>,
    },
    ListDevices {
        id: RequestId,
        devices: Vec<Device>,
    },
    Mount {
        id: RequestId,
        result: Result<MountPoint, DeviceError>,
    },
    Eject {
        id: RequestId,
        result: Result<(), DeviceError>,
    },
    /// The result of one of the changes of a `Request::FileOps`, in their
    /// order; `done` on the last one
    FileOps {
        id: RequestId,
        result: Result<(), FileOpError>,
        done: bool,
    },
    InspectItem {
        id: RequestId,
        result: Result<ItemDetails, FileOpError>,
    },
    Thumbnail {
        id: RequestId,
        result: Result<Thumbnail, ThumbnailError>,
    },
    /// One of the answers to a walk; an error is the last one
    Walk {
        id: RequestId,
        result: Result<WalkBatch, LoadDirError>,
    },
    /// All the jobs still running, sent to every client when they change and
    /// to a client as soon as it connects
    Jobs {
        jobs: Vec<JobStatus>,
    },
    /// What another client broadcast
    Event {
        event: AppEvent,
    },
}

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("Invalid message: {0}")]
    Encoding(#[from] postcard::Error),
    #[error("Message of {0} bytes, over the limit of {MAX_MESSAGE_LEN}")]
    TooLarge(usize),
}

/// Writes `message` and flushes `writer`.
pub fn send<T: Serialize>(writer: &mut impl Write, message: &T) -> Result<(), ProtocolError> {
    let bytes = postcard::to_stdvec(message)?;
    let len = u32::try_from(bytes.len())
        .ok()
        .filter(|len| *len <= MAX_MESSAGE_LEN)
        .ok_or(ProtocolError::TooLarge(bytes.len()))?;
    writer.write_all(&len.to_le_bytes())?;
    writer.write_all(&bytes)?;
    writer.flush()?;
    Ok(())
}

/// Blocks until a whole message has arrived.
pub fn receive<T: DeserializeOwned>(reader: &mut impl Read) -> Result<T, ProtocolError> {
    let mut len = [0; 4];
    reader.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len);
    if len > MAX_MESSAGE_LEN {
        return Err(ProtocolError::TooLarge(len as usize));
    }
    let mut bytes = vec![0; len as usize];
    reader.read_exact(&mut bytes)?;
    Ok(postcard::from_bytes(&bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use serde::Deserialize;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    enum Message {
        Ping { id: u64 },
        Names(Vec<String>),
    }

    #[test]
    fn messages_are_read_back_one_at_a_time() {
        let mut stream = Vec::new();
        let first = Message::Ping { id: 7 };
        let second = Message::Names(vec!["a".into(), "b c".into()]);
        send(&mut stream, &first).unwrap();
        send(&mut stream, &second).unwrap();

        let mut reader = Cursor::new(stream);
        assert_eq!(receive::<Message>(&mut reader).unwrap(), first);
        assert_eq!(receive::<Message>(&mut reader).unwrap(), second);
        assert!(matches!(receive::<Message>(&mut reader), Err(ProtocolError::Io(_))));
    }

    #[cfg(unix)]
    #[test]
    fn paths_that_are_not_utf8_survive() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        let path = PathBuf::from(OsStr::from_bytes(b"/tmp/caf\xe9"));
        let request = Request::ListDir { id: 1, path, is_navigation: false };

        let mut stream = Vec::new();
        send(&mut stream, &request).unwrap();
        assert_eq!(receive::<Request>(&mut Cursor::new(stream)).unwrap(), request);
    }

    #[test]
    fn a_length_over_the_limit_is_rejected_before_reading() {
        let stream = (MAX_MESSAGE_LEN + 1).to_le_bytes().to_vec();
        let result = receive::<Message>(&mut Cursor::new(stream));
        assert!(matches!(result, Err(ProtocolError::TooLarge(_))));
    }
}
