//! Downloading one shared item straight from the computer that shares it,
//! over parallel encrypted links. Pausing keeps what arrived; downloading
//! again later asks only for the missing chunks.

use super::link::{random_bytes, LinkReader, MANIFEST_LIMIT, SILENCE_LIMIT};
use super::manifest::CHUNK_SIZE;
use super::net::{self, Target};
use super::protocol::{Hello, ItemInfo, Need, Upload};
use super::receiver::Incoming;
use super::transfer::Transfer;
use super::upload::{END_OF_CHUNKS, FILES_CHANGED, FRAME_HEADER};
use std::io;
use std::net::{Shutdown, SocketAddrV6, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Parallel links per download: enough to fill a fast line despite latency.
const LINKS: usize = 8;
const CHECKPOINT_INTERVAL: Duration = Duration::from_secs(2);

pub struct Download {
    /// The item as it was listed when the user chose it.
    pub item: ItemInfo,
    pub group: String,
    /// The name of the member sharing it.
    pub owner: String,
    /// Where it saves, kept for resumes even if the save folder changes.
    folder: PathBuf,
    transfer: Mutex<Arc<Transfer>>,
    /// The current run's sockets; each run has its own.
    sockets: Mutex<Arc<Sockets>>,
    /// The current run, which the next one waits for so they never share files.
    run: Mutex<Option<JoinHandle<()>>>,
}

impl Download {
    pub fn new(item: ItemInfo, group: String, owner: String, folder: PathBuf) -> Arc<Self> {
        let transfer = Arc::new(Transfer::new());
        Arc::new(Self { item, group, owner, folder, transfer: Mutex::new(transfer), sockets: Mutex::default(), run: Mutex::default() })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn transfer(&self) -> Arc<Transfer> {
        self.transfer.lock().unwrap().clone()
    }

    pub fn is_active(&self) -> bool {
        self.transfer().is_active()
    }

    /// Starts, or resumes, downloading from the sharer at `address`.
    pub fn start(self: &Arc<Self>, address: SocketAddrV6, secret: [u8; 16]) {
        let transfer = Arc::new(Transfer::new());
        let sockets = Arc::new(Sockets::default());
        *self.transfer.lock().unwrap() = transfer.clone();
        *self.sockets.lock().unwrap() = sockets.clone();
        let this = self.clone();
        let mut run = self.run.lock().unwrap();
        let previous = run.take();
        *run = Some(thread::spawn(move || {
            if let Some(previous) = previous {
                let _ = previous.join();
            }
            if let Err(error) = this.run(address, secret, &transfer, &sockets) {
                transfer.finish(Err(error));
            }
            sockets.close();
        }));
    }

    /// Stops the download, keeping what arrived for a resume.
    pub fn pause(&self) {
        self.transfer().pause();
        self.sockets.lock().unwrap().close();
    }

    fn run(&self, address: SocketAddrV6, secret: [u8; 16], transfer: &Arc<Transfer>, sockets: &Sockets) -> io::Result<()> {
        let session = u64::from_le_bytes(random_bytes::<8>());
        let hello = |index| Hello::Download { item: self.item.id.clone(), session, index, links: LINKS };
        let first = net::open(address, &secret, &hello(0), Target::Sharer)?;
        sockets.track(first.stream());
        transfer.check_paused()?;
        let (mut writer, mut reader) = first.split();
        reader.set_read_timeout(Some(SILENCE_LIMIT))?;
        reader.set_frame_limit(MANIFEST_LIMIT);
        let manifest = match reader.recv_json::<Upload>()? {
            Upload::Offer { manifest } => manifest,
            Upload::Gone => return Err(io::Error::other(format!("{} stopped sharing this.", self.owner))),
            Upload::Changed => {
                return Err(self.files_changed())
            }
        };
        reader.set_frame_limit(CHUNK_SIZE as usize + FRAME_HEADER);
        let (incoming, needed) = Incoming::open(transfer.clone(), &manifest, &self.item, &self.folder, LINKS)?;
        writer.send_json(&Need { ranges: needed.clone() })?;
        if needed.is_empty() {
            incoming.settle();
            return Ok(());
        }
        let mut readers = vec![reader];
        // All at once: the sharer waits for them only so long.
        readers.extend(thread::scope(|scope| {
            let opening: Vec<_> = (1..LINKS)
                .map(|index| {
                    let hello = hello(index);
                    scope.spawn(move || -> io::Result<LinkReader> {
                        let link = net::open(address, &secret, &hello, Target::Sharer)?;
                        sockets.track(link.stream());
                        let (_, reader) = link.split();
                        reader.set_read_timeout(Some(SILENCE_LIMIT))?;
                        Ok(reader)
                    })
                })
                .collect();
            opening.into_iter().map(|link| link.join().unwrap_or_else(|_| Err(io::Error::other("A link crashed.")))).collect::<io::Result<Vec<_>>>()
        })?);
        transfer.check_paused()?;
        thread::scope(|scope| {
            let incoming = &incoming;
            // Saves progress now and then; the run ends only after it stops.
            scope.spawn(move || {
                let mut last = Instant::now();
                while incoming.transfer.is_active() {
                    thread::sleep(Duration::from_millis(100));
                    if last.elapsed() >= CHECKPOINT_INTERVAL && incoming.transfer.is_active() {
                        let _ = incoming.checkpoint();
                        last = Instant::now();
                    }
                }
            });
            for reader in readers {
                scope.spawn(move || self.receive(reader, incoming, sockets));
            }
        });
        Ok(())
    }

    /// Writes the chunks arriving on one link until the sharer ends it.
    fn receive(&self, mut reader: LinkReader, incoming: &Incoming, sockets: &Sockets) {
        let mut frame = Vec::with_capacity(CHUNK_SIZE as usize + FRAME_HEADER);
        loop {
            if let Err(error) = reader.recv(&mut frame) {
                incoming.abandon(error);
                // One dead link fails the download; stop the others too.
                return sockets.close();
            }
            let Some(header) = frame.get(..FRAME_HEADER) else {
                incoming.abandon(io::Error::new(io::ErrorKind::InvalidData, "The sharing computer sent a malformed frame."));
                return sockets.close();
            };
            let chunk = u64::from_le_bytes(header.try_into().unwrap());
            if chunk == END_OF_CHUNKS {
                if incoming.end() {
                    incoming.settle();
                }
                return;
            }
            if chunk == FILES_CHANGED {
                incoming.abandon(self.files_changed());
                return sockets.close();
            }
            match incoming.write(chunk, &frame[FRAME_HEADER..]) {
                Ok(false) => {}
                Ok(true) => {
                    incoming.settle();
                    return sockets.close();
                }
                Err(error) => {
                    incoming.abandon(error);
                    return sockets.close();
                }
            }
        }
    }

    fn files_changed(&self) -> io::Error {
        io::Error::other(format!(
            "{}'s files changed after sharing, so it isn't shared anymore. They can share it again; delete any unfinished copy first.",
            self.owner
        ))
    }
}

/// The links of one run, so closing them can't touch a later run's.
/// A link opened after the close is shut at once, so a pause can't miss it.
#[derive(Default)]
struct Sockets(Mutex<SocketList>);

#[derive(Default)]
struct SocketList {
    closed: bool,
    open: Vec<TcpStream>,
}

impl Sockets {
    fn track(&self, stream: &TcpStream) {
        let mut sockets = self.0.lock().unwrap();
        if sockets.closed {
            let _ = stream.shutdown(Shutdown::Both);
        } else if let Ok(clone) = stream.try_clone() {
            sockets.open.push(clone);
        }
    }

    fn close(&self) {
        let mut sockets = self.0.lock().unwrap();
        sockets.closed = true;
        for socket in sockets.open.drain(..) {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }
}
