//! The connection to the daemon, which reads the folders for the UI. The
//! daemon is started when it isn't running; when it can't be reached, the
//! folders are read locally, so the UI keeps working without it.

use std::collections::HashMap;
use std::io::{self, BufReader, ErrorKind};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use gpui::{App, Global};
use interprocess::local_socket::{RecvHalf, SendHalf, Stream, prelude::*};
use quickfiles_core::files::{LoadDirError, QuickItem};
use quickfiles_core::protocol::{ProtocolError, Request, RequestId, Response, receive, send, socket_name};
use quickfiles_core::storage::{LocalFs, Storage};

pub type ListDirResult = Result<Vec<QuickItem>, LoadDirError>;
type ListDirCallback = Box<dyn FnOnce(ListDirResult, &mut App)>;

const START_TIMEOUT: Duration = Duration::from_secs(1);

enum Connection {
    NotConnected,
    Connected(SendHalf),
    /// It couldn't be started: the folders are read locally until the app closes
    Unavailable,
}

struct Daemon {
    connection: Connection,
    next_id: RequestId,
    // The path is kept to read the folder locally if the daemon disconnects
    pending: HashMap<RequestId, (PathBuf, ListDirCallback)>,
}

impl Global for Daemon {}

pub fn init(cx: &mut App) {
    cx.set_global(Daemon {
        connection: Connection::NotConnected,
        next_id: 0,
        pending: HashMap::new(),
    });
}

/// Asks for the items of `path`. `on_result` receives them later, never
/// during this call, whether they come from the daemon or from a local read.
pub fn list_dir(path: PathBuf, on_result: impl FnOnce(ListDirResult, &mut App) + 'static, cx: &mut App) {
    connect_if_needed(cx);
    let daemon = cx.global_mut::<Daemon>();
    if let Connection::Connected(sender) = &mut daemon.connection {
        let id = daemon.next_id;
        daemon.next_id += 1;
        match send(sender, &Request::ListDir { id, path: path.clone() }) {
            Ok(()) => {
                daemon.pending.insert(id, (path, Box::new(on_result)));
                return;
            }
            Err(e) => {
                eprintln!("Could not reach the daemon: {e}");
                daemon.connection = Connection::NotConnected;
            }
        }
    }
    cx.defer(move |cx| on_result(LocalFs.list_dir(&path), cx));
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
            eprintln!("The daemon is not available, the folders are read locally: {e}");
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
    let Response::ListDir { id, result } = response;
    if let Some((_, on_result)) = cx.global_mut::<Daemon>().pending.remove(&id) {
        on_result(result, cx);
    }
}

/// The requests still waiting are read locally; the next one reconnects,
/// starting the daemon again if needed.
fn disconnected(cx: &mut App) {
    let daemon = cx.global_mut::<Daemon>();
    daemon.connection = Connection::NotConnected;
    let pending = std::mem::take(&mut daemon.pending);
    for (path, on_result) in pending.into_values() {
        on_result(LocalFs.list_dir(&path), cx);
    }
}
