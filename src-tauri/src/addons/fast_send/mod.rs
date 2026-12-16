//! Fast Send add-on: moves files straight from one computer to another over
//! IPv6, which skips carrier-grade NAT. Eight parallel encrypted connections
//! fill the line, and an interrupted transfer resumes where it stopped.
//!
//! The app touches it only through [`FastSendService`] and its commands.

mod code;
pub mod commands;
mod connect;
mod link;
mod manifest;
mod progress;
mod receiver;
mod sender;
mod shared;

use crate::Error;
use code::ConnectCode;
use connect::Links;
use manifest::Manifest;
use serde::{Deserialize, Serialize};
use shared::{Phase, Shared};
use std::collections::VecDeque;
use std::io;
use std::net::SocketAddrV6;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const SPEED_WINDOW: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    Send,
    Receive,
}

/// What the user chose: files to send, or a folder to receive into.
#[derive(Debug, Deserialize)]
#[serde(tag = "direction", rename_all = "kebab-case")]
pub enum Plan {
    Send { paths: Vec<String> },
    Receive { folder: String },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FastSendStatus {
    /// `idle`, or the running or last transfer's phase.
    phase: String,
    direction: Option<Direction>,
    /// The code to share, while this computer waits for the other.
    code: Option<String>,
    total_bytes: u64,
    done_bytes: u64,
    bytes_per_second: f64,
    file_count: u64,
    peer: Option<String>,
    error: Option<String>,
}

pub struct FastSendService {
    session: Mutex<Option<Session>>,
}

struct Session {
    direction: Direction,
    code: Option<String>,
    shared: Arc<Shared>,
    samples: VecDeque<(Instant, u64)>,
}

enum Payload {
    Send { manifest: Manifest, sources: Vec<PathBuf> },
    Receive { folder: PathBuf },
}

impl FastSendService {
    pub fn new() -> Self {
        Self { session: Mutex::new(None) }
    }

    /// Listens on this computer's public IPv6 address and returns the code
    /// for the other person to enter.
    pub fn host(&self, plan: Plan) -> Result<FastSendStatus, Error> {
        let mut session = self.lock_idle()?;
        let (direction, payload) = prepare(plan)?;
        let ip = connect::public_ipv6().ok_or(
            "This computer has no public IPv6 address, so it can't make a code. Enter the other person's code instead.",
        )?;
        let listener = connect::listen()?;
        let port = listener.local_addr()?.port();
        let secret = link::random_bytes::<16>();
        let code = ConnectCode {
            address: SocketAddrV6::new(ip, port, 0, 0),
            secret,
            host_sends: direction == Direction::Send,
        };
        let shared = Arc::new(Shared::new(Phase::Waiting));
        run(shared.clone(), payload, move |shared| connect::host(listener, secret, shared));
        *session = Some(Session::new(direction, Some(code.encode()), shared));
        Ok(Self::describe(session.as_mut()))
    }

    /// Connects to the computer that made `code`.
    pub fn join(&self, plan: Plan, code: &str) -> Result<FastSendStatus, Error> {
        let mut session = self.lock_idle()?;
        let code = ConnectCode::decode(code).ok_or("That isn't a Fast Send code. Copy the whole code and try again.")?;
        let (direction, payload) = prepare(plan)?;
        if code.host_sends == (direction == Direction::Send) {
            return Err(if code.host_sends {
                "That code is for sending files too. One of you sends and the other receives."
            } else {
                "That code is for receiving files too. One of you sends and the other receives."
            }
            .into());
        }
        let shared = Arc::new(Shared::new(Phase::Connecting));
        run(shared.clone(), payload, move |shared| connect::join(code.address, code.secret, shared));
        *session = Some(Session::new(direction, None, shared));
        Ok(Self::describe(session.as_mut()))
    }

    /// Stops the running transfer, or clears the finished one.
    pub fn cancel(&self) -> FastSendStatus {
        let mut session = self.session.lock().unwrap();
        match session.as_ref() {
            Some(current) if current.shared.phase().is_active() => current.shared.cancel(),
            _ => *session = None,
        }
        Self::describe(session.as_mut())
    }

    pub fn status(&self) -> FastSendStatus {
        Self::describe(self.session.lock().unwrap().as_mut())
    }

    fn lock_idle(&self) -> Result<std::sync::MutexGuard<'_, Option<Session>>, Error> {
        let session = self.session.lock().unwrap();
        if session.as_ref().is_some_and(|s| s.shared.phase().is_active()) {
            return Err(Error::busy("A transfer is already running. Cancel it first."));
        }
        Ok(session)
    }

    fn describe(session: Option<&mut Session>) -> FastSendStatus {
        let Some(session) = session else {
            return FastSendStatus {
                phase: "idle".into(),
                direction: None,
                code: None,
                total_bytes: 0,
                done_bytes: 0,
                bytes_per_second: 0.0,
                file_count: 0,
                peer: None,
                error: None,
            };
        };
        let shared = session.shared.clone();
        let phase = shared.phase();
        let done = shared.done();
        FastSendStatus {
            phase: serde_json::to_value(phase).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default(),
            direction: Some(session.direction),
            code: (phase == Phase::Waiting).then(|| session.code.clone()).flatten(),
            total_bytes: shared.total(),
            done_bytes: done,
            bytes_per_second: session.speed(done, phase),
            file_count: shared.files(),
            peer: shared.peer(),
            error: shared.error(),
        }
    }
}

impl Default for FastSendService {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for FastSendService {
    fn drop(&mut self) {
        if let Some(session) = self.session.lock().unwrap().as_ref() {
            session.shared.cancel();
        }
    }
}

impl Session {
    fn new(direction: Direction, code: Option<String>, shared: Arc<Shared>) -> Self {
        Self { direction, code, shared, samples: VecDeque::new() }
    }

    /// Bytes per second over the last few seconds of transferring.
    fn speed(&mut self, done: u64, phase: Phase) -> f64 {
        if phase != Phase::Transferring {
            self.samples.clear();
            return 0.0;
        }
        let now = Instant::now();
        self.samples.push_back((now, done));
        while self.samples.len() > 2 && now.duration_since(self.samples[0].0) > SPEED_WINDOW {
            self.samples.pop_front();
        }
        let (first_time, first_done) = self.samples[0];
        let seconds = now.duration_since(first_time).as_secs_f64();
        if seconds < 0.5 {
            return 0.0;
        }
        done.saturating_sub(first_done) as f64 / seconds
    }
}

fn prepare(plan: Plan) -> Result<(Direction, Payload), Error> {
    match plan {
        Plan::Send { paths } => {
            let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
            let (manifest, sources) = Manifest::scan(&paths)?;
            Ok((Direction::Send, Payload::Send { manifest, sources }))
        }
        Plan::Receive { folder } => {
            let folder = PathBuf::from(folder);
            if !folder.is_dir() {
                return Err("Choose a folder to save the files in.".into());
            }
            Ok((Direction::Receive, Payload::Receive { folder }))
        }
    }
}

/// Connects and transfers on a background thread, recording the outcome.
fn run(shared: Arc<Shared>, payload: Payload, connect: impl FnOnce(&Shared) -> io::Result<Links> + Send + 'static) {
    thread::spawn(move || {
        let result = connect(&shared).and_then(|links| match &payload {
            Payload::Send { manifest, sources } => sender::send(links, manifest, sources, &shared),
            Payload::Receive { folder } => receiver::receive(links, folder, &shared),
        });
        shared.finish(result);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::net::{Ipv6Addr, TcpListener};

    /// Runs a whole transfer over loopback: the receiver hosts, the sender joins.
    fn transfer(source: &std::path::Path, destination: &std::path::Path) {
        let listener = TcpListener::bind("[::1]:0").unwrap();
        let address = SocketAddrV6::new(Ipv6Addr::LOCALHOST, listener.local_addr().unwrap().port(), 0, 0);
        let secret = [9; 16];
        let receiving = Arc::new(Shared::new(Phase::Waiting));
        let sending = Arc::new(Shared::new(Phase::Connecting));
        let folder = destination.to_path_buf();
        run(receiving.clone(), Payload::Receive { folder }, move |s| connect::host(listener, secret, s));
        let (manifest, sources) = Manifest::scan(&[source.to_path_buf()]).unwrap();
        run(sending.clone(), Payload::Send { manifest, sources }, move |s| connect::join(address, secret, s));
        let deadline = Instant::now() + Duration::from_secs(30);
        while (receiving.phase().is_active() || sending.phase().is_active()) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(receiving.phase(), Phase::Done, "{:?}", receiving.error());
        assert_eq!(sending.phase(), Phase::Done, "{:?}", sending.error());
        assert_eq!(receiving.done(), receiving.total());
    }

    #[test]
    fn a_folder_arrives_byte_for_byte() {
        let source = tempfile::tempdir().unwrap();
        let destination = tempfile::tempdir().unwrap();
        let root = source.path().join("game");
        fs::create_dir_all(root.join("saves")).unwrap();
        let big: Vec<u8> = (0..(manifest::CHUNK_SIZE as usize * 3 + 12345)).map(|i| (i * 31 % 251) as u8).collect();
        fs::write(root.join("big.bin"), &big).unwrap();
        fs::write(root.join("saves/empty.dat"), b"").unwrap();
        fs::write(root.join("saves/small.txt"), b"hello").unwrap();

        transfer(&root, destination.path());

        let arrived = destination.path().join("game");
        assert_eq!(fs::read(arrived.join("big.bin")).unwrap(), big);
        assert_eq!(fs::read(arrived.join("saves/small.txt")).unwrap(), b"hello");
        assert_eq!(fs::read(arrived.join("saves/empty.dat")).unwrap(), b"");
        assert!(!destination.path().join(".rbx-fast-send").exists());
    }
}
