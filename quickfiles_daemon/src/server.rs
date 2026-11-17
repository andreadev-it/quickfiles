use std::io::{self, BufReader, ErrorKind};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use interprocess::local_socket::{ListenerNonblockingMode, ListenerOptions, Name, Stream, prelude::*};
use quickfiles_core::protocol::{ProtocolError, Request, receive, send, socket_name};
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

/// Answers the requests of a client, one at a time, until it disconnects.
fn serve_client(stream: Stream) {
    let mut reader = BufReader::new(&stream);
    let mut writer = &stream;
    loop {
        let request: Request = match receive(&mut reader) {
            Ok(request) => request,
            Err(ProtocolError::Io(e)) if e.kind() == ErrorKind::UnexpectedEof => return,
            Err(e) => {
                log::warn!("Closing a client after an invalid request: {e}");
                return;
            }
        };
        if let Err(e) = send(&mut writer, &handlers::handle(request, &LocalFs)) {
            log::error!("Could not answer a client: {e}");
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use interprocess::local_socket::{GenericNamespaced, ToNsName};
    use quickfiles_core::protocol::Response;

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

        drop(stream);
        server.join().unwrap().unwrap();
        std::fs::remove_dir_all(folder).unwrap();
    }
}
