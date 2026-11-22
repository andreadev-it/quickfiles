//! Messages between the UI and the daemon. Each one is encoded with postcard
//! and preceded by its length, a little-endian `u32`.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use interprocess::local_socket::{GenericFilePath, GenericNamespaced, Name, NameType, ToFsName, ToNsName};
use serde::{Deserialize, Serialize};
use serde::de::DeserializeOwned;
use thiserror::Error;
use crate::devices::Device;
use crate::files::{FileOpError, ItemDetails, LoadDirError, QuickItem, Thumbnail, ThumbnailError, WalkBatch, WalkOptions};

/// Far above any real message: it only stops a corrupted length from
/// allocating gigabytes.
const MAX_MESSAGE_LEN: u32 = 64 * 1024 * 1024;

pub type RequestId = u64;

/// The daemon's socket. Its name carries the version, so that a client never
/// talks to a daemon of another build, like one still running after an update.
pub fn socket_name() -> io::Result<Name<'static>> {
    let file_name = format!("quickfiles-{}.sock", env!("CARGO_PKG_VERSION"));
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
    ListDir {
        id: RequestId,
        #[serde(with = "crate::paths::native")]
        path: PathBuf,
    },
    ListDevices {
        id: RequestId,
    },
    Move {
        id: RequestId,
        #[serde(with = "crate::paths::native")]
        from: PathBuf,
        #[serde(with = "crate::paths::native")]
        to: PathBuf,
        overwrite: bool,
    },
    Copy {
        id: RequestId,
        #[serde(with = "crate::paths::native")]
        from: PathBuf,
        #[serde(with = "crate::paths::native")]
        to: PathBuf,
        overwrite: bool,
    },
    /// Creates the item at `fragments` inside `folder`, with the folders
    /// before it that are missing; the item is a folder when `is_dir`.
    CreatePath {
        id: RequestId,
        #[serde(with = "crate::paths::native")]
        folder: PathBuf,
        fragments: Vec<String>,
        is_dir: bool,
    },
    Trash {
        id: RequestId,
        #[serde(with = "crate::paths::native")]
        path: PathBuf,
    },
    Delete {
        id: RequestId,
        #[serde(with = "crate::paths::native")]
        path: PathBuf,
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
}

impl Request {
    pub fn id(&self) -> RequestId {
        match self {
            Self::ListDir { id, .. } | Self::ListDevices { id } | Self::Move { id, .. } | Self::Copy { id, .. }
            | Self::CreatePath { id, .. } | Self::Trash { id, .. } | Self::Delete { id, .. }
            | Self::InspectItem { id, .. } | Self::Thumbnail { id, .. } | Self::Walk { id, .. }
            | Self::Cancel { id } => *id,
        }
    }

    /// Whether answering may take long, like reading a whole tree of folders:
    /// the daemon answers it apart, so the requests after it don't wait.
    pub fn is_slow(&self) -> bool {
        matches!(self, Self::Walk { .. })
    }
}

impl Response {
    pub fn id(&self) -> RequestId {
        match self {
            Self::ListDir { id, .. } | Self::ListDevices { id, .. } | Self::FileOp { id, .. }
            | Self::InspectItem { id, .. } | Self::Thumbnail { id, .. } | Self::Walk { id, .. } => *id,
        }
    }

    /// Whether no other response to the same request follows.
    pub fn is_last(&self) -> bool {
        match self {
            Self::Walk { result: Ok(batch), .. } => batch.done,
            _ => true,
        }
    }
}

/// The daemon's answers, each with the id of the request it answers.
#[derive(Debug, Serialize, Deserialize)]
pub enum Response {
    ListDir {
        id: RequestId,
        result: Result<Vec<QuickItem>, LoadDirError>,
    },
    ListDevices {
        id: RequestId,
        devices: Vec<Device>,
    },
    /// The answer to every request that changes files
    FileOp {
        id: RequestId,
        result: Result<(), FileOpError>,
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
        let request = Request::ListDir { id: 1, path };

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
