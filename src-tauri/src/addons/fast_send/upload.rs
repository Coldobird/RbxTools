//! What this computer shares in the group, and serving it to members who
//! download it. Each download opens its own parallel links straight to this
//! computer; every link streams whichever needed chunk comes next.

use super::gate::Pass;
use super::link::{LinkReader, LinkWriter, SecureLink, SILENCE_LIMIT};
use super::manifest::{ChunkMap, Manifest, CHUNK_SIZE};
use super::protocol::{ItemInfo, Need, Upload};
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Marks the end of a download's chunks on one link.
pub const END_OF_CHUNKS: u64 = u64::MAX;
/// Sent instead when a file changed while being sent, so what arrived can't be completed.
pub const FILES_CHANGED: u64 = u64::MAX - 1;
/// Data frames start with the chunk number.
pub const FRAME_HEADER: usize = 8;
/// The longest `[start,end],` in a [`Need`], in bytes.
const RANGE_LENGTH: usize = 48;
const NEED_TIMEOUT: Duration = Duration::from_secs(60);
const LINKS_TIMEOUT: Duration = Duration::from_secs(30);
/// The most links one download may use.
const MAX_LINKS: usize = 32;

/// One item this computer shares.
pub struct Share {
    pub info: ItemInfo,
    manifest: Manifest,
    sources: Vec<PathBuf>,
    uploads: AtomicU32,
    withdrawn: AtomicBool,
}

impl Share {
    pub fn new(info: ItemInfo, manifest: Manifest, sources: Vec<PathBuf>) -> Self {
        Self { info, manifest, sources, uploads: AtomicU32::new(0), withdrawn: AtomicBool::new(false) }
    }

    /// Whether every file is still as it was when shared.
    pub fn unchanged(&self) -> bool {
        self.manifest.files.iter().zip(&self.sources).all(|(entry, source)| std::fs::metadata(source).is_ok_and(|m| entry.matches(&m)))
    }

    /// How many members are downloading it right now.
    pub fn uploads(&self) -> u32 {
        self.uploads.load(Ordering::Relaxed)
    }
}

#[derive(Default)]
pub struct Shares {
    items: Mutex<Vec<Arc<Share>>>,
    /// The other links of each download whose first link is still agreeing on
    /// the chunks, by download session.
    waiting: Mutex<HashMap<u64, Vec<Lane>>>,
}

/// One link of a download, which counts as an open connection until it ends.
struct Lane {
    writer: LinkWriter,
    _pass: Pass,
}

impl Shares {
    pub fn add(&self, share: Share) {
        self.items.lock().unwrap().push(Arc::new(share));
    }

    pub fn get(&self, id: &str) -> Option<Arc<Share>> {
        self.items.lock().unwrap().iter().find(|s| s.info.id == id).cloned()
    }

    /// Stops sharing `id`; downloads in progress end and keep what arrived.
    pub fn remove(&self, id: &str) {
        self.items.lock().unwrap().retain(|share| {
            let keep = share.info.id != id;
            if !keep {
                share.withdrawn.store(true, Ordering::Relaxed);
            }
            keep
        });
    }

    /// Downloads from this computer running right now, across all its items.
    pub fn uploads(&self) -> u32 {
        self.items.lock().unwrap().iter().map(|share| share.uploads()).sum()
    }

    /// Stops sharing everything: uploads end and links still waiting close.
    pub fn clear(&self) {
        for share in self.items.lock().unwrap().drain(..) {
            share.withdrawn.store(true, Ordering::Relaxed);
        }
        self.waiting.lock().unwrap().clear();
    }

    /// Serves one link of a download of `item`. Downloads open the others only
    /// once the first one answered, so those belong to a session known here.
    pub fn serve(&self, link: SecureLink, pass: Pass, item: &str, session: u64, index: usize, links: usize) -> io::Result<()> {
        let (writer, reader) = link.split();
        writer.set_write_timeout(Some(SILENCE_LIMIT))?;
        let mut first = Lane { writer, _pass: pass };
        if index > 0 {
            return match self.waiting.lock().unwrap().get_mut(&session) {
                Some(others) if others.len() + 1 < MAX_LINKS => {
                    others.push(first);
                    Ok(())
                }
                _ => Err(io::Error::other("That link belongs to no download.")),
            };
        }
        let Some(share) = self.get(item) else {
            return first.writer.send_json(&Upload::Gone);
        };
        if self.waiting.lock().unwrap().insert(session, Vec::new()).is_some() {
            return Err(io::Error::other("That download is already running."));
        }
        let agreed = self.agree(&share, &mut first.writer, reader);
        let others = match &agreed {
            Ok(ranges) if !ranges.is_empty() => self.collect(session, links.min(MAX_LINKS).saturating_sub(1)),
            _ => Vec::new(),
        };
        self.waiting.lock().unwrap().remove(&session);
        let ranges = agreed?;
        if ranges.is_empty() {
            return Ok(());
        }
        let mut lanes = vec![first];
        lanes.extend(others);
        share.uploads.fetch_add(1, Ordering::Relaxed);
        let result = stream(&share, ranges, &mut lanes);
        share.uploads.fetch_sub(1, Ordering::Relaxed);
        result
    }

    /// Offers `share` on a download's first link, and returns the chunks it still needs.
    fn agree(&self, share: &Share, writer: &mut LinkWriter, mut reader: LinkReader) -> io::Result<Vec<(u64, u64)>> {
        writer.send_json(&Upload::Offer { manifest: share.manifest.clone() })?;
        reader.set_read_timeout(Some(NEED_TIMEOUT))?;
        // At worst every other chunk is missing, each a range of two numbers.
        reader.set_frame_limit(RANGE_LENGTH * (share.manifest.chunks().total() as usize / 2 + 2));
        let need: Need = reader.recv_json()?;
        Ok(need.ranges.into_iter().filter(|(start, end)| start < end).collect())
    }

    /// Waits for the other links of `session`, up to `count`.
    fn collect(&self, session: u64, count: usize) -> Vec<Lane> {
        let deadline = Instant::now() + LINKS_TIMEOUT;
        loop {
            let ready = self.waiting.lock().unwrap().get(&session).map_or(0, Vec::len);
            if ready >= count || Instant::now() > deadline {
                return self.waiting.lock().unwrap().remove(&session).unwrap_or_default();
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Sends every needed chunk across `lanes`, each link taking the next one.
fn stream(share: &Share, ranges: Vec<(u64, u64)>, lanes: &mut [Lane]) -> io::Result<()> {
    let chunks = &share.manifest.chunks();
    let queue = &ChunkQueue::new(ranges);
    thread::scope(|scope| {
        let workers: Vec<_> = lanes.iter_mut().map(|lane| scope.spawn(move || send_chunks(&mut lane.writer, queue, chunks, share))).collect();
        workers
            .into_iter()
            .map(|w| w.join().unwrap_or_else(|_| Err(io::Error::other("A sender thread crashed."))))
            .collect::<io::Result<Vec<_>>>()
            .map(|_| ())
    })
}

fn send_chunks(writer: &mut LinkWriter, queue: &ChunkQueue, chunks: &ChunkMap, share: &Share) -> io::Result<()> {
    let mut files: HashMap<usize, File> = HashMap::new();
    let mut frame = Vec::with_capacity(CHUNK_SIZE as usize + FRAME_HEADER);
    let mut end = END_OF_CHUNKS;
    let result = (|| {
        while let Some(chunk) = queue.next() {
            if share.withdrawn.load(Ordering::Relaxed) {
                return Ok(());
            }
            let place = chunks.place(chunk).ok_or_else(|| io::Error::other("The downloader asked for a chunk that doesn't exist."))?;
            let file = match files.entry(place.file) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => entry.insert(File::open(&share.sources[place.file])?),
            };
            frame.clear();
            frame.extend_from_slice(&chunk.to_le_bytes());
            frame.resize(FRAME_HEADER + place.length, 0);
            let read = read_exact_at(file, &mut frame[FRAME_HEADER..], place.offset);
            // Checked after reading, so every chunk sent is of the shared version.
            if !file.metadata().is_ok_and(|m| share.manifest.files[place.file].matches(&m)) {
                end = FILES_CHANGED;
                return Err(io::Error::other("A shared file changed while sending it."));
            }
            read?;
            writer.send(&mut frame)?;
        }
        Ok(())
    })();
    let _ = writer.send(&mut end.to_le_bytes());
    result
}

/// Hands out the needed chunks in order, one at a time, to whichever link is free.
struct ChunkQueue {
    state: Mutex<(Vec<(u64, u64)>, usize)>,
}

impl ChunkQueue {
    fn new(ranges: Vec<(u64, u64)>) -> Self {
        Self { state: Mutex::new((ranges, 0)) }
    }

    fn next(&self) -> Option<u64> {
        let mut state = self.state.lock().unwrap();
        let (ranges, index) = &mut *state;
        while let Some(range) = ranges.get_mut(*index) {
            if range.0 < range.1 {
                range.0 += 1;
                return Some(range.0 - 1);
            }
            *index += 1;
        }
        None
    }
}

#[cfg(windows)]
fn read_exact_at(file: &File, mut buffer: &mut [u8], mut offset: u64) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buffer.is_empty() {
        match file.seek_read(buffer, offset)? {
            0 => return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "A shared file got shorter while sending it.")),
            read => {
                buffer = &mut buffer[read..];
                offset += read as u64;
            }
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn read_exact_at(file: &File, buffer: &mut [u8], offset: u64) -> io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(file, buffer, offset)
}
