//! The connection to the daemon, which reads and changes the files for the UI:
//! the UI never touches them itself. The daemon is started when it isn't
//! running; when it can't be reached, every request fails.

use std::collections::HashMap;
use std::io::{self, BufReader, ErrorKind};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use gpui::{App, Global};
use interprocess::local_socket::{RecvHalf, SendHalf, Stream, prelude::*};
use quickfiles_core::config::DeleteMode;
use quickfiles_core::devices::Device;
use quickfiles_core::files::{FileOpError, ItemDetails, LoadDirError, QuickItem};
use quickfiles_core::protocol::{ProtocolError, Request, RequestId, Response, receive, send, socket_name};

pub type ListDirResult = Result<Vec<QuickItem>, LoadDirError>;
type ListDirCallback = Box<dyn FnOnce(ListDirResult, &mut App)>;
type ListDevicesCallback = Box<dyn FnOnce(Vec<Device>, &mut App)>;
pub type FileOpResult = Result<(), FileOpError>;
type FileOpCallback = Box<dyn FnOnce(FileOpResult, &mut App)>;
pub type InspectItemResult = Result<ItemDetails, FileOpError>;
type InspectItemCallback = Box<dyn FnOnce(InspectItemResult, &mut App)>;

const NOT_AVAILABLE: &str = "The daemon is not available";
const DISCONNECTED: &str = "The daemon disconnected";
const START_TIMEOUT: Duration = Duration::from_secs(1);

enum Connection {
    NotConnected,
    Connected(SendHalf),
    /// It couldn't be started: every request fails until the app closes
    Unavailable,
}

struct Daemon {
    connection: Connection,
    next_id: RequestId,
    pending: HashMap<RequestId, Pending>,
}

/// A request waiting for its answer.
enum Pending {
    ListDir(ListDirCallback),
    ListDevices(ListDevicesCallback),
    FileOp(FileOpCallback),
    InspectItem(InspectItemCallback),
}

impl Global for Daemon {}

pub fn init(cx: &mut App) {
    cx.set_global(Daemon {
        connection: Connection::NotConnected,
        next_id: 0,
        pending: HashMap::new(),
    });
}

/// Asks the daemon for the items of `path`. `on_result` receives them later,
/// never during this call; without the daemon it receives an error.
pub fn list_dir(path: PathBuf, on_result: impl FnOnce(ListDirResult, &mut App) + 'static, cx: &mut App) {
    let request = |id| Request::ListDir { id, path: path.clone() };
    if let Some(id) = send_request(request, cx) {
        cx.global_mut::<Daemon>().pending.insert(id, Pending::ListDir(Box::new(on_result)));
        return;
    }
    cx.defer(move |cx| on_result(Err(LoadDirError::Io(NOT_AVAILABLE.to_string())), cx));
}

/// Asks the daemon for the mounted disks. `on_result` receives them later,
/// never during this call; without the daemon it receives none.
pub fn list_devices(on_result: impl FnOnce(Vec<Device>, &mut App) + 'static, cx: &mut App) {
    if let Some(id) = send_request(|id| Request::ListDevices { id }, cx) {
        cx.global_mut::<Daemon>().pending.insert(id, Pending::ListDevices(Box::new(on_result)));
        return;
    }
    cx.defer(move |cx| on_result(Vec::new(), cx));
}

/// Asks the daemon to delete the item at `path`, moving it to the trash or for
/// good as `mode` says. `on_result` is called later, never during this call;
/// without the daemon it receives an error.
pub fn delete(path: PathBuf, mode: DeleteMode, on_result: impl FnOnce(FileOpResult, &mut App) + 'static, cx: &mut App) {
    let request = |id| match mode {
        DeleteMode::Trash => Request::Trash { id, path },
        DeleteMode::Permanent => Request::Delete { id, path },
    };
    send_file_op(request, on_result, cx);
}

/// Asks the daemon to move `from` to `to`; an existing `to` is an error unless
/// `overwrite`. `on_result` is called later, never during this call.
pub fn move_item(from: PathBuf, to: PathBuf, overwrite: bool, on_result: impl FnOnce(FileOpResult, &mut App) + 'static, cx: &mut App) {
    send_file_op(|id| Request::Move { id, from, to, overwrite }, on_result, cx);
}

/// Asks the daemon to copy `from` to `to`; an existing `to` is an error unless
/// `overwrite`. `on_result` is called later, never during this call.
pub fn copy(from: PathBuf, to: PathBuf, overwrite: bool, on_result: impl FnOnce(FileOpResult, &mut App) + 'static, cx: &mut App) {
    send_file_op(|id| Request::Copy { id, from, to, overwrite }, on_result, cx);
}

/// Asks the daemon for the owner and permissions of `path`. `on_result`
/// receives them later, never during this call.
pub fn inspect_item(path: PathBuf, on_result: impl FnOnce(InspectItemResult, &mut App) + 'static, cx: &mut App) {
    if let Some(id) = send_request(|id| Request::InspectItem { id, path }, cx) {
        cx.global_mut::<Daemon>().pending.insert(id, Pending::InspectItem(Box::new(on_result)));
        return;
    }
    cx.defer(move |cx| on_result(Err(FileOpError::Io(NOT_AVAILABLE.to_string())), cx));
}

fn send_file_op(request: impl FnOnce(RequestId) -> Request, on_result: impl FnOnce(FileOpResult, &mut App) + 'static, cx: &mut App) {
    if let Some(id) = send_request(request, cx) {
        cx.global_mut::<Daemon>().pending.insert(id, Pending::FileOp(Box::new(on_result)));
        return;
    }
    cx.defer(move |cx| on_result(Err(FileOpError::Io(NOT_AVAILABLE.to_string())), cx));
}

/// Sends the request built with a new id, and returns that id; `None` when the
/// daemon can't be reached.
fn send_request(request: impl FnOnce(RequestId) -> Request, cx: &mut App) -> Option<RequestId> {
    connect_if_needed(cx);
    let daemon = cx.global_mut::<Daemon>();
    let Connection::Connected(sender) = &mut daemon.connection else {
        return None;
    };
    let id = daemon.next_id;
    daemon.next_id += 1;
    match send(sender, &request(id)) {
        Ok(()) => Some(id),
        Err(e) => {
            eprintln!("Could not reach the daemon: {e}");
            daemon.connection = Connection::NotConnected;
            None
        }
    }
}

fn connect_if_needed(cx: &mut App) {
    if !matches!(cx.global::<Daemon>().connection, Connection::NotConnected) {
        return;
    }
    let connection = match connect_or_start() {
        Ok(stream) => {
            let (receiver, sender) = stream.split();
            read_responses(receiver, cx);
            Connection::Connected(sender)
        }
        Err(e) => {
            eprintln!("{NOT_AVAILABLE}: {e}");
            Connection::Unavailable
        }
    };
    cx.global_mut::<Daemon>().connection = connection;
}

fn connect_or_start() -> io::Result<Stream> {
    let name = socket_name()?;
    if let Ok(stream) = Stream::connect(name.clone()) {
        return Ok(stream);
    }
    start_daemon()?;
    let started = Instant::now();
    loop {
        thread::sleep(Duration::from_millis(20));
        match Stream::connect(name.clone()) {
            Ok(stream) => return Ok(stream),
            Err(e) if started.elapsed() >= START_TIMEOUT => return Err(e),
            Err(_) => {}
        }
    }
}

/// Starts this same executable with the hidden `--daemon` flag, detached:
/// no terminal signals, and stdout free for the path printed on quit.
fn start_daemon() -> io::Result<()> {
    let mut command = Command::new(std::env::current_exe()?);
    command.arg("--daemon").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW);
    }
    let mut child = command.spawn()?;
    // Reaps the daemon if it exits while the UI still runs
    thread::spawn(move || child.wait());
    Ok(())
}

/// Reads the responses on a thread and hands them to the app's thread.
fn read_responses(receiver: RecvHalf, cx: &mut App) {
    let (tx, rx) = async_channel::unbounded();
    thread::spawn(move || {
        let mut reader = BufReader::new(receiver);
        loop {
            match receive::<Response>(&mut reader) {
                Ok(response) => {
                    if tx.send_blocking(response).is_err() {
                        return;
                    }
                }
                Err(ProtocolError::Io(e)) if e.kind() == ErrorKind::UnexpectedEof => return,
                Err(e) => {
                    eprintln!("Disconnecting from the daemon: {e}");
                    return;
                }
            }
        }
    });
    cx.spawn(async move |cx| {
        while let Ok(response) = rx.recv().await {
            cx.update(|cx| answer(response, cx));
        }
        cx.update(disconnected);
    })
    .detach();
}

fn answer(response: Response, cx: &mut App) {
    let id = match &response {
        Response::ListDir { id, .. } | Response::ListDevices { id, .. } | Response::FileOp { id, .. } | Response::InspectItem { id, .. } => *id,
    };
    let Some(pending) = cx.global_mut::<Daemon>().pending.remove(&id) else {
        return;
    };
    match (pending, response) {
        (Pending::ListDir(on_result), Response::ListDir { result, .. }) => on_result(result, cx),
        (Pending::ListDevices(on_result), Response::ListDevices { devices, .. }) => on_result(devices, cx),
        (Pending::FileOp(on_result), Response::FileOp { result, .. }) => on_result(result, cx),
        (Pending::InspectItem(on_result), Response::InspectItem { result, .. }) => on_result(result, cx),
        _ => eprintln!("The daemon answered request {id} with a response of another kind"),
    }
}

/// The requests still waiting fail; the next one reconnects, starting the
/// daemon again if needed.
fn disconnected(cx: &mut App) {
    let daemon = cx.global_mut::<Daemon>();
    daemon.connection = Connection::NotConnected;
    let pending = std::mem::take(&mut daemon.pending);
    for pending in pending.into_values() {
        match pending {
            Pending::ListDir(on_result) => on_result(Err(LoadDirError::Io(DISCONNECTED.to_string())), cx),
            Pending::ListDevices(on_result) => on_result(Vec::new(), cx),
            Pending::FileOp(on_result) => on_result(Err(FileOpError::Io(DISCONNECTED.to_string())), cx),
            Pending::InspectItem(on_result) => on_result(Err(FileOpError::Io(DISCONNECTED.to_string())), cx),
        }
    }
}
