//! The state a running transfer shares between its worker threads and the
//! interface: counters, phase, and the sockets to close on cancel.

use serde::Serialize;
use std::io;
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// This computer made a code and waits for the other to connect.
    Waiting,
    Connecting,
    Transferring,
    Done,
    Failed,
    Cancelled,
}

impl Phase {
    pub fn is_active(self) -> bool {
        matches!(self, Phase::Waiting | Phase::Connecting | Phase::Transferring)
    }
}

pub struct Shared {
    total: AtomicU64,
    done: AtomicU64,
    files: AtomicU64,
    cancelled: AtomicBool,
    sockets: Mutex<Vec<TcpStream>>,
    phase: Mutex<Phase>,
    error: Mutex<Option<String>>,
    peer: Mutex<Option<String>>,
}

impl Shared {
    pub fn new(phase: Phase) -> Self {
        Self {
            total: AtomicU64::new(0),
            done: AtomicU64::new(0),
            files: AtomicU64::new(0),
            cancelled: AtomicBool::new(false),
            sockets: Mutex::new(Vec::new()),
            phase: Mutex::new(phase),
            error: Mutex::new(None),
            peer: Mutex::new(None),
        }
    }

    /// Sets the transfer's size and what the receiver already had.
    pub fn start(&self, total: u64, already_done: u64, files: u64) {
        self.total.store(total, Ordering::Relaxed);
        self.done.store(already_done, Ordering::Relaxed);
        self.files.store(files, Ordering::Relaxed);
        self.set_phase(Phase::Transferring);
    }

    pub fn add_done(&self, bytes: u64) {
        self.done.fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn total(&self) -> u64 {
        self.total.load(Ordering::Relaxed)
    }

    pub fn done(&self) -> u64 {
        self.done.load(Ordering::Relaxed)
    }

    pub fn files(&self) -> u64 {
        self.files.load(Ordering::Relaxed)
    }

    pub fn phase(&self) -> Phase {
        *self.phase.lock().unwrap()
    }

    pub fn set_phase(&self, phase: Phase) {
        *self.phase.lock().unwrap() = phase;
    }

    pub fn error(&self) -> Option<String> {
        self.error.lock().unwrap().clone()
    }

    pub fn peer(&self) -> Option<String> {
        self.peer.lock().unwrap().clone()
    }

    pub fn set_peer(&self, peer: String) {
        *self.peer.lock().unwrap() = Some(peer);
    }

    /// Remembers `stream` so a cancel can close it.
    pub fn track(&self, stream: &TcpStream) {
        if let Ok(clone) = stream.try_clone() {
            self.sockets.lock().unwrap().push(clone);
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    pub fn check_cancelled(&self) -> io::Result<()> {
        if self.is_cancelled() {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled."));
        }
        Ok(())
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        self.close_sockets();
    }

    /// Records how the transfer ended.
    pub fn finish(&self, result: io::Result<()>) {
        self.close_sockets();
        let phase = match result {
            Ok(()) => Phase::Done,
            Err(_) if self.is_cancelled() => Phase::Cancelled,
            Err(error) => {
                *self.error.lock().unwrap() = Some(describe(&error));
                Phase::Failed
            }
        };
        self.set_phase(phase);
    }

    fn close_sockets(&self) {
        for socket in self.sockets.lock().unwrap().drain(..) {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }
}

fn describe(error: &io::Error) -> String {
    use io::ErrorKind::*;
    match error.kind() {
        ConnectionReset | ConnectionAborted | UnexpectedEof | BrokenPipe => {
            "The connection dropped. Start again with the same files and folder to resume.".into()
        }
        TimedOut | WouldBlock => "The other computer stopped responding. Start again to resume.".into(),
        _ => error.to_string(),
    }
}
