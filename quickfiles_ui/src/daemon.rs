//! The connection to the daemon, which reads and changes the files for the UI:
//! the UI never touches them itself. The connection is made on another thread,
//! from the start of the app, starting the daemon when it isn't running; when
//! it can't be reached, every request fails.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, ErrorKind};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc;
use std::mem;
use std::thread;
use std::time::{Duration, Instant};
use async_channel::{Receiver, Sender};
use gpui::{App, AppContext, AsyncApp, Entity, Global};
use interprocess::local_socket::{RecvHalf, SendHalf, Stream, prelude::*};
use quickfiles_core::devices::{Device, DeviceError, MountPoint};
use quickfiles_core::paths;
use crate::features::toasts::ToastExtension;
use crate::structs::Toast;
use quickfiles_core::files::{FileOpError, ItemDetails, LoadDirError, QuickItem, Thumbnail, ThumbnailError, WalkBatch, WalkOptions};
use quickfiles_core::protocol::{AppEvent, FileOp, JobStatus, ProtocolError, Request, RequestId, Response, receive, send, socket_name};
use quickfiles_platform::user::get_user_id;

pub type ListDirResult = Result<Vec<QuickItem>, LoadDirError>;
pub type FileOpResult = Result<(), FileOpError>;
pub type InspectItemResult = Result<ItemDetails, FileOpError>;
pub type WalkResult = Result<WalkBatch, LoadDirError>;

const NOT_AVAILABLE: &str = "The daemon is not available";
const DISCONNECTED: &str = "The daemon disconnected";
const WRONG_RESPONSE: &str = "The daemon answered with a response of another kind";
const START_TIMEOUT: Duration = Duration::from_secs(1);

enum Connection {
    NotConnected,
    Connecting(Connecting),
    Connected(SendHalf),
    /// It couldn't be started: every request fails until the app closes
    Unavailable,
    #[cfg(test)]
    Fake(FakeDaemon),
}

/// Answers the requests in the tests, in place of the daemon; `None` as when
/// it can't be reached.
#[cfg(test)]
pub type FakeDaemon = Rc<dyn Fn(Request) -> Option<Response>>;

struct Daemon {
    connection: Connection,
    next_id: RequestId,
    /// Where to send the answer of each request still waiting for it
    pending: HashMap<RequestId, Sender<Response>>,
    /// The file operations the daemon is doing, for any window
    jobs: Entity<Vec<JobStatus>>,
    /// Called with each event another window broadcasts
    event_handlers: Vec<AppEventHandler>,
}

type AppEventHandler = Rc<dyn Fn(AppEvent, &mut App)>;

impl Global for Daemon {}

/// A connection to the daemon being made on another thread.
pub struct Connecting(mpsc::Receiver<io::Result<Stream>>);

impl Connecting {
    fn wait(self) -> io::Result<Stream> {
        // The thread is gone without an answer only if it panicked
        self.0.recv().unwrap_or_else(|_| Err(io::Error::other("Could not connect to the daemon")))
    }
}

/// Starts connecting to the daemon, starting it if it isn't running.
pub fn connect() -> Connecting {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(connect_or_start());
    });
    Connecting(receiver)
}

/// The requests wait for `connecting` if it isn't made yet.
pub fn init(connecting: Connecting, cx: &mut App) {
    init_connection(Connection::Connecting(connecting), cx);
}

#[cfg(test)]
pub fn init_fake(fake: FakeDaemon, cx: &mut App) {
    init_connection(Connection::Fake(fake), cx);
}

fn init_connection(connection: Connection, cx: &mut App) {
    let jobs = cx.new(|_| Vec::new());
    cx.set_global(Daemon {
        connection,
        next_id: 0,
        pending: HashMap::new(),
        jobs,
        event_handlers: Vec::new(),
    });
}

/// Tells the other windows about `event`, through the daemon. Nothing
/// answers: when the daemon can't be reached, the event is lost.
pub fn broadcast(event: AppEvent, cx: &mut App) {
    send_unanswered(Request::Broadcast { event }, cx);
}

/// Removes `path` from the frequent folders. Nothing answers: when the daemon
/// can't be reached, the folder stays.
pub fn forget_folder(path: PathBuf, cx: &mut App) {
    send_unanswered(Request::ForgetFolder { path }, cx);
}

/// Sends a request nothing answers; it is lost when the daemon can't be reached.
fn send_unanswered(request: Request, cx: &mut App) {
    connect_if_needed(cx);
    let daemon = cx.global_mut::<Daemon>();
    let Connection::Connected(sender) = &mut daemon.connection else {
        return;
    };
    if let Err(e) = send(sender, &request) {
        log::error!("Could not reach the daemon: {e}");
        daemon.connection = Connection::NotConnected;
    }
}

/// Calls `handler` with each event another window broadcasts.
pub fn on_event(cx: &mut App, handler: impl Fn(AppEvent, &mut App) + 'static) {
    cx.global_mut::<Daemon>().event_handlers.push(Rc::new(handler));
}

/// The file operations the daemon is doing, asked by this window or another
/// one; empty while not connected.
pub fn jobs(cx: &App) -> Entity<Vec<JobStatus>> {
    cx.global::<Daemon>().jobs.clone()
}

/// The items of `path`; without the daemon, an error. `is_navigation` when
/// the user went to the folder, which counts it among the frequent folders.
pub async fn list_dir(path: PathBuf, is_navigation: bool, cx: &AsyncApp) -> ListDirResult {
    match request(|id| Request::ListDir { id, path, is_navigation }, cx).await {
        Ok(Response::ListDir { result, .. }) => result,
        Ok(_) => Err(LoadDirError::Io(WRONG_RESPONSE.to_string())),
        Err(e) => Err(LoadDirError::Io(e.to_string())),
    }
}

/// The folders the user goes to, those visited most often and most recently first.
pub async fn frequent_folders(cx: &AsyncApp) -> Result<Vec<PathBuf>, String> {
    match request(|id| Request::FrequentFolders { id }, cx).await {
        Ok(Response::FrequentFolders { folders, .. }) => Ok(folders.into_iter().map(|folder| folder.path).collect()),
        Ok(_) => Err(WRONG_RESPONSE.to_string()),
        Err(e) => Err(e.to_string()),
    }
}

/// The items of `root` and of all its subfolders, in batches as the daemon
/// finds them. Dropping the stream stops the walk.
pub fn walk(root: PathBuf, options: WalkOptions, cx: &mut App) -> WalkStream {
    WalkStream {
        receiver: send_request(|id| Request::Walk { id, root, options }, cx),
        ended: false,
    }
}

pub struct WalkStream {
    /// `None` when the daemon couldn't be reached
    receiver: Option<Receiver<Response>>,
    ended: bool,
}

impl WalkStream {
    /// The next batch, or `None` after the one that is `done` or an error.
    pub async fn next(&mut self) -> Option<WalkResult> {
        if self.ended {
            return None;
        }
        let result = match &self.receiver {
            None => Err(LoadDirError::Io(NOT_AVAILABLE.to_string())),
            Some(receiver) => match receiver.recv().await {
                Ok(Response::Walk { result, .. }) => result,
                Ok(_) => Err(LoadDirError::Io(WRONG_RESPONSE.to_string())),
                Err(_) => Err(LoadDirError::Io(DISCONNECTED.to_string())),
            },
        };
        self.ended = !matches!(&result, Ok(batch) if !batch.done);
        Some(result)
    }
}

/// The disks, mounted or not; without the daemon, none.
pub async fn list_devices(cx: &AsyncApp) -> Vec<Device> {
    match request(|id| Request::ListDevices { id }, cx).await {
        Ok(Response::ListDevices { devices, .. }) => devices,
        _ => Vec::new(),
    }
}

/// Mounts the device with this `Device::id`, and returns where. It can wait
/// for the user to type a password in the system's dialog.
pub async fn mount(device: String, cx: &AsyncApp) -> Result<PathBuf, DeviceError> {
    match request(|id| Request::Mount { id, device }, cx).await {
        Ok(Response::Mount { result, .. }) => result.map(|MountPoint(path)| path),
        Ok(_) => Err(DeviceError::Io(WRONG_RESPONSE.to_string())),
        Err(e) => Err(DeviceError::Io(e.to_string())),
    }
}

/// Ejects the device with this `Device::id`.
pub async fn eject(device: String, cx: &AsyncApp) -> Result<(), DeviceError> {
    match request(|id| Request::Eject { id, device }, cx).await {
        Ok(Response::Eject { result, .. }) => result,
        Ok(_) => Err(DeviceError::Io(WRONG_RESPONSE.to_string())),
        Err(e) => Err(DeviceError::Io(e.to_string())),
    }
}

/// Asks the daemon to do the changes one after the other, and returns their
/// results in the same order as it does them. The daemon finishes them even
/// if the stream is dropped or the app closes.
pub fn file_ops(ops: Vec<FileOp>, cx: &mut App) -> FileOpsStream {
    let left = ops.len();
    let receiver = if ops.is_empty() { None } else { send_request(|id| Request::FileOps { id, ops }, cx) };
    FileOpsStream { receiver, left, error: NOT_AVAILABLE }
}

pub struct FileOpsStream {
    /// `None` when the daemon couldn't be reached
    receiver: Option<Receiver<Response>>,
    /// The results still to come
    left: usize,
    /// Why the ones left fail, once one has failed for lack of the daemon
    error: &'static str,
}

impl FileOpsStream {
    /// The result of the next change, or `None` after the last one. When the
    /// daemon is gone, the changes left fail, though it may do them anyway.
    pub async fn next(&mut self) -> Option<FileOpResult> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        let Some(receiver) = &self.receiver else {
            return Some(Err(FileOpError::Io(self.error.to_string())));
        };
        let result = match receiver.recv().await {
            Ok(Response::FileOps { result, .. }) => return Some(result),
            Ok(_) => WRONG_RESPONSE,
            Err(_) => DISCONNECTED,
        };
        self.receiver = None;
        self.error = result;
        Some(Err(FileOpError::Io(result.to_string())))
    }
}

/// The owner and permissions of `path`.
pub async fn inspect_item(path: PathBuf, cx: &AsyncApp) -> InspectItemResult {
    match request(|id| Request::InspectItem { id, path }, cx).await {
        Ok(Response::InspectItem { result, .. }) => result,
        Ok(_) => Err(FileOpError::Io(WRONG_RESPONSE.to_string())),
        Err(e) => Err(FileOpError::Io(e.to_string())),
    }
}

/// A small copy of the image at `path`, to preview it.
pub async fn thumbnail(path: PathBuf, cx: &AsyncApp) -> Result<Thumbnail, ThumbnailError> {
    match request(|id| Request::Thumbnail { id, path }, cx).await {
        Ok(Response::Thumbnail { result, .. }) => result,
        Ok(_) => Err(FileOpError::Io(WRONG_RESPONSE.to_string()).into()),
        Err(e) => Err(FileOpError::Io(e.to_string()).into()),
    }
}

/// Sends the request and waits for its answer; the error says why none came.
async fn request(request_for: impl FnOnce(RequestId) -> Request, cx: &AsyncApp) -> Result<Response, &'static str> {
    let receiver = cx.update(|cx| send_request(request_for, cx)).ok_or(NOT_AVAILABLE)?;
    // The sender is dropped without an answer when the daemon disconnects
    receiver.recv().await.map_err(|_| DISCONNECTED)
}

/// Sends the request built with a new id, and returns where its answer will
/// arrive; `None` when the daemon can't be reached.
fn send_request(request_for: impl FnOnce(RequestId) -> Request, cx: &mut App) -> Option<Receiver<Response>> {
    connect_if_needed(cx);
    let daemon = cx.global_mut::<Daemon>();
    #[cfg(test)]
    if let Connection::Fake(fake) = &daemon.connection {
        let (sender, receiver) = async_channel::unbounded();
        let _ = sender.try_send(fake(request_for(0))?);
        return Some(receiver);
    }
    let Connection::Connected(sender) = &mut daemon.connection else {
        return None;
    };
    let id = daemon.next_id;
    daemon.next_id += 1;
    if let Err(e) = send(sender, &request_for(id)) {
        log::error!("Could not reach the daemon: {e}");
        daemon.connection = Connection::NotConnected;
        return None;
    }
    // Unbounded: a walk answers many times
    let (answer_sender, answer_receiver) = async_channel::unbounded();
    daemon.pending.insert(id, answer_sender);
    Some(answer_receiver)
}

fn connect_if_needed(cx: &mut App) {
    let daemon = cx.global_mut::<Daemon>();
    let connecting = match mem::replace(&mut daemon.connection, Connection::NotConnected) {
        Connection::NotConnected => connect(),
        Connection::Connecting(connecting) => connecting,
        connection => {
            daemon.connection = connection;
            return;
        }
    };
    let connection = match connecting.wait() {
        Ok(stream) => {
            let (receiver, sender) = stream.split();
            read_responses(receiver, cx);
            Connection::Connected(sender)
        }
        Err(e) => {
            log::error!("{NOT_AVAILABLE}: {e}");
            cx.toast(Toast::error(NOT_AVAILABLE).details(e.to_string()).persistent());
            Connection::Unavailable
        }
    };
    cx.global_mut::<Daemon>().connection = connection;
}

fn connect_or_start() -> io::Result<Stream> {
    let name = socket_name(&get_user_id()?)?;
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
/// In clean mode the daemon gets the clean folder, to be clean too.
fn start_daemon() -> io::Result<()> {
    let mut command = Command::new(std::env::current_exe()?);
    command.arg("--daemon").stdin(Stdio::null()).stdout(Stdio::null()).stderr(daemon_log());
    if let Some(root) = paths::clean_root() {
        command.arg("--clean-root").arg(root);
    }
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

/// Where the daemon writes its log: a new file each time it starts, with the
/// previous one kept as `daemon.old.log`.
fn daemon_log() -> Stdio {
    let Some(dir) = paths::state_dir() else {
        return Stdio::null();
    };
    let path = dir.join("daemon.log");
    let file = fs::create_dir_all(&dir)
        .and_then(|()| match fs::rename(&path, dir.join("daemon.old.log")) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        })
        .and_then(|()| File::create(&path));
    match file {
        Ok(file) => file.into(),
        Err(e) => {
            log::warn!("The daemon won't keep a log in {}: {e}", path.display());
            Stdio::null()
        }
    }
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
                    log::error!("Disconnecting from the daemon: {e}");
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
    let Some(id) = response.id() else {
        match response {
            Response::Jobs { jobs } => set_jobs(jobs, cx),
            Response::Event { event } => {
                // Copied, so that the handlers can borrow the app
                for handler in cx.global::<Daemon>().event_handlers.clone() {
                    handler(event, cx);
                }
            }
            _ => {}
        }
        return;
    };
    let daemon = cx.global_mut::<Daemon>();
    if response.is_last() {
        // Nobody waits anymore when the task that asked was dropped
        if let Some(sender) = daemon.pending.remove(&id) {
            let _ = sender.try_send(response);
        }
        return;
    }
    let Some(sender) = daemon.pending.get(&id) else { return };
    if sender.try_send(response).is_err() {
        // Nobody wants the rest: the daemon can stop
        daemon.pending.remove(&id);
        if let Connection::Connected(sender) = &mut daemon.connection
            && let Err(e) = send(sender, &Request::Cancel { id })
        {
            log::warn!("Could not cancel request {id}: {e}");
        }
    }
}

/// The requests still waiting fail; the next one reconnects, starting the
/// daemon again if needed.
fn disconnected(cx: &mut App) {
    let daemon = cx.global_mut::<Daemon>();
    daemon.connection = Connection::NotConnected;
    // Dropping the senders ends every wait with an error
    daemon.pending.clear();
    set_jobs(Vec::new(), cx);
}

fn set_jobs(jobs: Vec<JobStatus>, cx: &mut App) {
    let entity = cx.global::<Daemon>().jobs.clone();
    entity.update(cx, |current, cx| {
        if *current != jobs {
            *current = jobs;
            cx.notify();
        }
    });
}
