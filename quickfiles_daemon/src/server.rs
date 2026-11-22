use std::collections::HashMap;
use std::io::{self, BufReader, ErrorKind};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use interprocess::local_socket::{ListenerNonblockingMode, ListenerOptions, Name, SendHalf, Stream, prelude::*};
use quickfiles_core::protocol::{ProtocolError, Request, RequestId, Response, receive, send, socket_name};
use quickfiles_core::storage::LocalFs;
use crate::handlers;

// In development a rebuilt UI must not find the old daemon still running
const IDLE_TIMEOUT: Duration = if cfg!(debug_assertions) {
    Duration::from_secs(1)
} else {
    Duration::from_secs(60)
};
const ACCEPT_INTERVAL: Duration = Duration::from_millis(200);

/// Answers the clients until none has been connected for a while (a minute in release). Returns at
/// once when a daemon of the same version is already running.
pub fn run() -> io::Result<()> {
    serve(socket_name()?, IDLE_TIMEOUT)
}

fn serve(name: Name<'static>, idle_timeout: Duration) -> io::Result<()> {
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

    let connections = Arc::new(AtomicUsize::new(0));
    let mut idle_since = Some(Instant::now());
    loop {
        match listener.accept() {
            Ok(stream) => {
                connections.fetch_add(1, Ordering::SeqCst);
                let guard = ConnectionGuard(connections.clone());
                thread::spawn(move || {
                    serve_client(stream);
                    drop(guard);
                });
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => thread::sleep(ACCEPT_INTERVAL),
            Err(e) => log::error!("Could not accept a client: {e}"),
        }

        if connections.load(Ordering::SeqCst) > 0 {
            idle_since = None;
        } else if idle_since.get_or_insert_with(Instant::now).elapsed() >= idle_timeout {
            return Ok(());
        }
    }
}

/// Counts a connection until its thread ends, however it ends.
struct ConnectionGuard(Arc<AtomicUsize>);

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Answers the requests of a client until it disconnects: one at a time,
/// except the slow ones, each answered on its own thread until it ends or
/// the client cancels it.
fn serve_client(stream: Stream) {
    let (receiver, sender) = stream.split();
    let mut reader = BufReader::new(receiver);
    // Shared with the threads of the slow requests, so the answers don't mix
    let writer = Arc::new(Mutex::new(sender));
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
        } else if request.is_slow() {
            let (writer, running) = (writer.clone(), running.clone());
            let id = request.id();
            let cancelled = Arc::new(AtomicBool::new(false));
            lock(&running).insert(id, cancelled.clone());
            thread::spawn(move || {
                handlers::handle(request, &LocalFs, &|response| !cancelled.load(Ordering::Relaxed) && answer(&writer, response));
                lock(&running).remove(&id);
            });
        } else if !handlers::handle(request, &LocalFs, &|response| answer(&writer, response)) {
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

    #[test]
    fn answers_list_dir_then_stops_when_idle() {
        let name = test_name("list-dir");
        let server = {
            let name = name.clone();
            thread::spawn(move || serve(name, Duration::from_millis(300)))
        };

        let folder = std::env::temp_dir().join(format!("quickfiles-test-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("child")).unwrap();

        let stream = connect(&name);
        send(&mut &stream, &Request::ListDir { id: 3, path: folder.clone() }).unwrap();
        let Response::ListDir { id, result } = receive(&mut &stream).unwrap() else {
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
            let Response::Walk { id, result } = receive(&mut &stream).unwrap() else {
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
}
