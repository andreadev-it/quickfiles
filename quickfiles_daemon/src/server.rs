use std::collections::HashMap;
use std::io::{self, BufReader, ErrorKind};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use interprocess::local_socket::{ListenerNonblockingMode, ListenerOptions, Name, RecvHalf, SendHalf, Stream, prelude::*};
use quickfiles_core::paths;
use quickfiles_platform::devices;
use quickfiles_core::protocol::{AppEvent, ProtocolError, Request, RequestId, Response, receive, send, socket_name};
use quickfiles_core::storage::LocalFs;
use crate::handlers::{self, ClientVisits};
use crate::jobs::Jobs;
use crate::visits::Visits;

// In development a rebuilt UI must not find the old daemon still running
const IDLE_TIMEOUT: Duration = if cfg!(debug_assertions) {
    Duration::from_secs(1)
} else {
    Duration::from_secs(60)
};
/// A clean daemon serves only the window that started it: it waits this long for it to
/// connect, and stops this long after it closes, once its operations are done
const CLEAN_IDLE_TIMEOUT: Duration = Duration::from_secs(1);
const ACCEPT_INTERVAL: Duration = Duration::from_millis(200);
/// Many small files change the jobs very often: the clients hear of their progress at most
/// this often, and of a job starting or ending at once
const BROADCAST_INTERVAL: Duration = Duration::from_millis(300);
/// In the data folder: the folders the users go to, for the frequent folders
const VISITS_FILE: &str = "frequent_folders";

/// Answers the clients until it has been idle for a while (a minute in release): no client
/// connected and no request still being answered, like file operations left by a client that
/// closed. Returns at once when a daemon of the same version is already running.
/// In clean mode it removes the clean folder when it stops.
pub fn run() -> io::Result<()> {
    if paths::clean_root().is_some() {
        let result = serve(socket_name()?, CLEAN_IDLE_TIMEOUT, true, visits_file());
        paths::remove_clean_root();
        return result;
    }
    serve(socket_name()?, IDLE_TIMEOUT, true, visits_file())
}

fn visits_file() -> Option<PathBuf> {
    paths::data_dir().map(|dir| dir.join(VISITS_FILE))
}

/// Tells every client when the disks change, if `watch_devices`. The folders
/// visited are kept in `visits_file`, or only in memory without one.
fn serve(name: Name<'static>, idle_timeout: Duration, watch_devices: bool, visits_file: Option<PathBuf>) -> io::Result<()> {
    let listener = match ListenerOptions::new().name(name.clone()).create_sync() {
        Err(e) if e.kind() == ErrorKind::AddrInUse => {
            if Stream::connect(name.clone()).is_ok() {
                return Ok(());
            }
            // Nobody answers: a socket file left by a daemon that didn't close it.
            // Overwriting before this check would steal the socket of a live daemon.
            ListenerOptions::new().name(name).try_overwrite(true).create_sync()?
        }
        result => result?,
    };
    // Polling the listener lets the loop also notice when it has been idle long enough
    listener.set_nonblocking(ListenerNonblockingMode::Accept)?;

    let shared = Arc::new(Shared { visits: Visits::new(visits_file), ..Shared::default() });
    let broadcaster = {
        let shared = shared.clone();
        thread::spawn(move || broadcast_jobs(&shared))
    };
    if watch_devices {
        let shared = shared.clone();
        devices::watch(move || shared.broadcast_to_all(&Response::Event { event: AppEvent::DevicesChanged }));
    }
    let mut idle_since = Some(Instant::now());
    loop {
        match listener.accept() {
            Ok(stream) => {
                let guard = Shared::start(&shared);
                let shared = shared.clone();
                thread::spawn(move || {
                    serve_client(stream, &shared);
                    drop(guard);
                });
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => thread::sleep(ACCEPT_INTERVAL),
            Err(e) => log::error!("Could not accept a client: {e}"),
        }

        if shared.activity.load(Ordering::SeqCst) > 0 {
            idle_since = None;
        } else if idle_since.get_or_insert_with(Instant::now).elapsed() >= idle_timeout {
            shared.jobs.close();
            let _ = broadcaster.join();
            return Ok(());
        }
    }
}

/// What the threads of the clients share.
#[derive(Default)]
struct Shared {
    /// The clients connected and the requests still being answered apart:
    /// the daemon is idle when there are none
    activity: AtomicUsize,
    jobs: Jobs,
    /// Where to send the jobs to each client connected
    clients: Mutex<HashMap<u64, Arc<Mutex<SendHalf>>>>,
    next_client: AtomicU64,
    visits: Visits,
}

impl Shared {
    /// Counts one more activity until the guard is dropped, however its thread ends.
    fn start(this: &Arc<Self>) -> ActivityGuard {
        this.activity.fetch_add(1, Ordering::SeqCst);
        ActivityGuard(this.clone())
    }

    /// Sends the jobs to `writer`, then each time they change until removed.
    fn add_client(&self, writer: Arc<Mutex<SendHalf>>) -> u64 {
        let id = self.next_client.fetch_add(1, Ordering::Relaxed);
        let mut clients = lock(&self.clients);
        let (_, jobs) = self.jobs.snapshot();
        notify(&writer, &Response::Jobs { jobs });
        clients.insert(id, writer);
        id
    }

    fn remove_client(&self, id: u64) {
        lock(&self.clients).remove(&id);
    }

    fn broadcast_to_all(&self, response: &Response) {
        for writer in lock(&self.clients).values() {
            notify(writer, response);
        }
    }

    /// Sends `response` to every client but `sender`.
    fn broadcast(&self, sender: u64, response: &Response) {
        for (_, writer) in lock(&self.clients).iter().filter(|(id, _)| **id != sender) {
            notify(writer, response);
        }
    }
}

struct ActivityGuard(Arc<Shared>);

impl Drop for ActivityGuard {
    fn drop(&mut self) {
        self.0.activity.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Sends the jobs to every client each time they change, until they are closed.
fn broadcast_jobs(shared: &Shared) {
    let (mut seen, _) = shared.jobs.snapshot();
    while let Some((version, jobs)) = shared.jobs.wait_for_change(seen) {
        seen = version;
        shared.broadcast_to_all(&Response::Jobs { jobs });
        shared.jobs.wait_for_start_or_end(seen, BROADCAST_INTERVAL);
    }
}

/// Sends news nobody asked for: a client that can't get them is leaving, and
/// its own thread notices.
fn notify(writer: &Mutex<SendHalf>, response: &Response) {
    let _ = send(&mut *lock(writer), response);
}

/// Answers the requests of a client until it disconnects: one at a time,
/// except the slow ones, each answered on its own thread until it ends or
/// the client cancels it. Those keep the daemon busy after the client leaves.
/// The client also hears of the jobs and of the other clients' events while connected.
fn serve_client(stream: Stream, shared: &Arc<Shared>) {
    let (receiver, sender) = stream.split();
    // Shared with the threads of the slow requests and the jobs' news, so the messages don't mix
    let writer = Arc::new(Mutex::new(sender));
    let client = shared.add_client(writer.clone());
    answer_requests(BufReader::new(receiver), &writer, client, shared);
    shared.remove_client(client);
    shared.visits.client_left(client);
}

fn answer_requests(mut reader: BufReader<RecvHalf>, writer: &Arc<Mutex<SendHalf>>, client: u64, shared: &Arc<Shared>) {
    // The slow requests still running, each with the flag that cancels it
    let running: Arc<Mutex<HashMap<RequestId, Arc<AtomicBool>>>> = Arc::default();
    loop {
        let request: Request = match receive(&mut reader) {
            Ok(request) => request,
            Err(ProtocolError::Io(e)) if e.kind() == ErrorKind::UnexpectedEof => return,
            Err(e) => {
                log::warn!("Closing a client after an invalid request: {e}");
                return;
            }
        };
        if let Request::Cancel { id } = request {
            if let Some(cancelled) = lock(&running).get(&id) {
                cancelled.store(true, Ordering::Relaxed);
            }
        } else if let Request::Broadcast { event } = request {
            shared.broadcast(client, &Response::Event { event });
        } else if request.is_slow()
            && let Some(id) = request.id()
        {
            let (writer, running, shared) = (writer.clone(), running.clone(), shared.clone());
            let cancelled = Arc::new(AtomicBool::new(false));
            lock(&running).insert(id, cancelled.clone());
            let guard = Shared::start(&shared);
            thread::spawn(move || {
                // After a failed answer the client is gone: the rest would fail too
                let respond = |response| {
                    let sent = !cancelled.load(Ordering::Relaxed) && answer(&writer, response);
                    if !sent {
                        cancelled.store(true, Ordering::Relaxed);
                    }
                    sent
                };
                handlers::handle(request, &LocalFs, &shared.jobs, ClientVisits { visits: &shared.visits, client }, &respond);
                lock(&running).remove(&id);
                drop(guard);
            });
        } else if !handlers::handle(request, &LocalFs, &shared.jobs, ClientVisits { visits: &shared.visits, client }, &|response| answer(writer, response)) {
            return;
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the answer was sent: when not, the client is gone.
fn answer(writer: &Mutex<SendHalf>, response: Response) -> bool {
    let mut writer = lock(writer);
    match send(&mut *writer, &response) {
        Ok(()) => true,
        Err(e) => {
            log::error!("Could not answer a client: {e}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use interprocess::local_socket::{GenericNamespaced, ToNsName};
    use quickfiles_core::files::WalkOptions;
    use quickfiles_core::protocol::{AppEvent, FileOp};

    fn test_name(test: &str) -> Name<'static> {
        format!("quickfiles-test-{}-{test}.sock", std::process::id())
            .to_ns_name::<GenericNamespaced>()
            .unwrap()
    }

    /// The listener starts in another thread: retries until it is up.
    fn connect(name: &Name<'static>) -> Stream {
        for _ in 0..50 {
            if let Ok(stream) = Stream::connect(name.clone()) {
                return stream;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("the server didn't start");
    }

    /// The next answer, skipping the jobs sent to every client.
    fn receive_answer(stream: &Stream) -> Response {
        loop {
            match receive(&mut &*stream).unwrap() {
                Response::Jobs { .. } => {}
                response => return response,
            }
        }
    }

    #[test]
    fn answers_list_dir_then_stops_when_idle() {
        let name = test_name("list-dir");
        let server = {
            let name = name.clone();
            thread::spawn(move || serve(name, Duration::from_millis(300), false, None))
        };

        let folder = std::env::temp_dir().join(format!("quickfiles-test-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("child")).unwrap();

        let stream = connect(&name);
        send(&mut &stream, &Request::ListDir { id: 3, path: folder.clone(), is_navigation: false }).unwrap();
        let Response::ListDir { id, result } = receive_answer(&stream) else {
            panic!("expected a ListDir response");
        };
        assert_eq!(id, 3);
        let names: Vec<_> = result.unwrap().iter().map(|item| item.file_name().into_owned()).collect();
        assert_eq!(names, ["child"]);

        // A walk answers on its own thread, through the same connection
        std::fs::write(folder.join("child/file.txt"), "").unwrap();
        let options = WalkOptions { include_hidden: false, respect_ignore_files: true, excluded_folders: vec!["node_modules".into()], max_items: 100 };
        send(&mut &stream, &Request::Walk { id: 4, root: folder.clone(), options }).unwrap();
        let mut found = 0;
        loop {
            let Response::Walk { id, result } = receive_answer(&stream) else {
                panic!("expected a Walk response");
            };
            assert_eq!(id, 4);
            let batch = result.unwrap();
            found += batch.items.len();
            if batch.done {
                break;
            }
        }
        assert_eq!(found, 2);

        drop(stream);
        server.join().unwrap().unwrap();
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn finishes_file_ops_after_the_client_leaves() {
        let name = test_name("file-ops");
        let server = {
            let name = name.clone();
            thread::spawn(move || serve(name, Duration::from_millis(500), false, None))
        };

        let folder = std::env::temp_dir().join(format!("quickfiles-test-ops-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        // Big enough that the client is gone long before the last copy
        let content = vec![7u8; 4 * 1024 * 1024];
        let ops: Vec<FileOp> = (0..20)
            .map(|i| {
                let from = folder.join(format!("{i}.bin"));
                std::fs::write(&from, &content).unwrap();
                FileOp::Copy { from, to: folder.join(format!("{i}.copy")), overwrite: false }
            })
            .collect();

        let stream = connect(&name);
        send(&mut &stream, &Request::FileOps { id: 1, ops }).unwrap();
        drop(stream);

        // The server stops only once idle: after the last copy
        server.join().unwrap().unwrap();
        for i in 0..20 {
            assert_eq!(std::fs::metadata(folder.join(format!("{i}.copy"))).unwrap().len(), content.len() as u64);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn every_client_hears_of_the_jobs() {
        let name = test_name("jobs");
        let server = {
            let name = name.clone();
            thread::spawn(move || serve(name, Duration::from_millis(500), false, None))
        };

        let folder = std::env::temp_dir().join(format!("quickfiles-test-jobs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let content = vec![7u8; 4 * 1024 * 1024];
        let ops: Vec<FileOp> = (0..10)
            .map(|i| {
                let from = folder.join(format!("{i}.bin"));
                std::fs::write(&from, &content).unwrap();
                FileOp::Copy { from, to: folder.join(format!("{i}.copy")), overwrite: false }
            })
            .collect();

        let asking = connect(&name);
        let watching = connect(&name);
        // Each client hears of the jobs as soon as it connects: none yet
        for stream in [&asking, &watching] {
            assert!(matches!(receive(&mut &*stream).unwrap(), Response::Jobs { jobs } if jobs.is_empty()));
        }
        send(&mut &asking, &Request::FileOps { id: 1, ops }).unwrap();

        // The other client sees the job, then sees it end
        let mut seen_running = false;
        loop {
            let Response::Jobs { jobs } = receive(&mut &watching).unwrap() else {
                panic!("expected only jobs");
            };
            match jobs.as_slice() {
                [] if seen_running => break,
                [] => {}
                [job] => {
                    assert_eq!(job.total, 10);
                    seen_running = true;
                }
                jobs => panic!("expected one job, got {jobs:?}"),
            }
        }

        drop((asking, watching));
        server.join().unwrap().unwrap();
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn events_reach_every_other_client() {
        let name = test_name("events");
        let server = {
            let name = name.clone();
            thread::spawn(move || serve(name, Duration::from_millis(300), false, None))
        };

        let sending = connect(&name);
        let listening = connect(&name);
        // Once the jobs arrive, the server knows the client
        for stream in [&sending, &listening] {
            assert!(matches!(receive(&mut &*stream).unwrap(), Response::Jobs { .. }));
        }
        send(&mut &sending, &Request::Broadcast { event: AppEvent::MarkersChanged }).unwrap();
        assert!(matches!(receive_answer(&listening), Response::Event { event: AppEvent::MarkersChanged }));

        // The sender doesn't hear of its own event: the next answer is the one it asks for
        send(&mut &sending, &Request::ListDevices { id: 9 }).unwrap();
        assert!(matches!(receive_answer(&sending), Response::ListDevices { id: 9, .. }));

        drop((sending, listening));
        server.join().unwrap().unwrap();
    }
}
