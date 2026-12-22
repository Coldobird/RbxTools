//! One download's counters and how it ended, as the interface reads them.

pub mod download;
pub mod manifest;
pub mod progress;
pub mod receiver;
pub mod speed;
pub mod upload;

use serde::Serialize;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DownloadPhase {
    /// Connecting and checking which parts are already saved.
    Starting,
    Transferring,
    /// Paused by the user, until its links close; only the status says it.
    Pausing,
    Paused,
    Done,
    Failed,
}

pub struct Transfer {
    total: AtomicU64,
    done: AtomicU64,
    files: AtomicU64,
    paused: AtomicBool,
    phase: Mutex<DownloadPhase>,
    error: Mutex<Option<String>>,
}

impl Transfer {
    pub fn new() -> Self {
        Self {
            total: AtomicU64::new(0),
            done: AtomicU64::new(0),
            files: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            phase: Mutex::new(DownloadPhase::Starting),
            error: Mutex::new(None),
        }
    }

    /// Sets the transfer's size and what the receiver already had.
    pub fn start(&self, total: u64, already_done: u64, files: u64) {
        self.total.store(total, Ordering::Relaxed);
        self.done.store(already_done, Ordering::Relaxed);
        self.files.store(files, Ordering::Relaxed);
        let mut phase = self.phase.lock().unwrap();
        if *phase == DownloadPhase::Starting {
            *phase = DownloadPhase::Transferring;
        }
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

    pub fn phase(&self) -> DownloadPhase {
        *self.phase.lock().unwrap()
    }

    pub fn is_active(&self) -> bool {
        matches!(self.phase(), DownloadPhase::Starting | DownloadPhase::Transferring)
    }

    pub fn error(&self) -> Option<String> {
        self.error.lock().unwrap().clone()
    }

    /// Asks the transfer to stop. It ends as paused once its links close.
    pub fn pause(&self) {
        self.paused.store(true, Ordering::Relaxed);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// Fails once a pause was asked for, to stop work in progress.
    pub fn check_paused(&self) -> io::Result<()> {
        if self.is_paused() {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "Paused."));
        }
        Ok(())
    }

    /// Records how the transfer ended. Only the first outcome counts.
    pub fn finish(&self, result: io::Result<()>) {
        let mut phase = self.phase.lock().unwrap();
        if !matches!(*phase, DownloadPhase::Starting | DownloadPhase::Transferring) {
            return;
        }
        *phase = match result {
            Ok(()) => DownloadPhase::Done,
            Err(_) if self.is_paused() => DownloadPhase::Paused,
            Err(error) => {
                *self.error.lock().unwrap() = Some(describe(&error));
                DownloadPhase::Failed
            }
        };
    }
}

/// `error` in words for the user.
pub fn describe(error: &io::Error) -> String {
    use io::ErrorKind::*;
    match error.kind() {
        ConnectionReset | ConnectionAborted | UnexpectedEof | BrokenPipe | NotConnected => {
            "The connection dropped.".into()
        }
        TimedOut | WouldBlock => "The sharing computer stopped responding.".into(),
        _ => error.to_string(),
    }
}
