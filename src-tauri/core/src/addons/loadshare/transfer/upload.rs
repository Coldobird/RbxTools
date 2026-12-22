//! What this computer shares in the group, and serving it to members who
//! download it. Each download opens its own parallel links straight to this
//! computer; every link streams whichever needed chunk comes next.

use crate::addons::loadshare::network::link::{LinkWriter, SecureLink, SILENCE_LIMIT};
use super::manifest::{ChunkMap, Manifest, CHUNK_SIZE};
use crate::addons::loadshare::protocol::{ItemInfo, Need, Upload};
use crate::poll::poll_until;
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
/// Data frames start with the chunk number.
pub const FRAME_HEADER: usize = 8;
const NEED_TIMEOUT: Duration = Duration::from_secs(60);
const LINKS_TIMEOUT: Duration = Duration::from_secs(30);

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
    /// Links that arrived for a download before its first link finished
    /// agreeing on the chunks, by download session, with when the first came.
    waiting: Mutex<HashMap<u64, (Instant, Vec<LinkWriter>)>>,
}

impl Shares {
    pub fn add(&self, share: Share) {
        self.items.lock().unwrap().push(Arc::new(share));
    }

    pub fn get(&self, id: &str) -> Option<Arc<Share>> {
        self.items.lock().unwrap().iter().find(|s| s.info.id == id).cloned()
    }

    /// How the others see each item.
    pub fn infos(&self) -> Vec<ItemInfo> {
        self.items.lock().unwrap().iter().map(|s| s.info.clone()).collect()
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

    /// Serves one link of a download of `item`.
    pub fn serve(&self, link: SecureLink, item: &str, session: u64, index: usize, links: usize) -> io::Result<()> {
        let (mut writer, mut reader) = link.split();
        writer.set_write_timeout(Some(SILENCE_LIMIT))?;
        let mut waiting = self.waiting.lock().unwrap();
        // Drop links of downloads that stopped before their first link agreed.
        waiting.retain(|_, (since, _)| since.elapsed() < LINKS_TIMEOUT * 2);
        if index > 0 {
            waiting.entry(session).or_insert_with(|| (Instant::now(), Vec::new())).1.push(writer);
            return Ok(());
        }
        drop(waiting);
        let Some(share) = self.get(item) else {
            return writer.send_json(&Upload::Gone);
        };
        writer.send_json(&Upload::Offer { manifest: share.manifest.clone() })?;
        reader.set_read_timeout(Some(NEED_TIMEOUT))?;
        let need: Need = reader.recv_json()?;
        if need.ranges.iter().all(|(start, end)| start >= end) {
            return Ok(());
        }
        let mut writers = vec![writer];
        writers.extend(self.collect(session, links.saturating_sub(1)));
        share.uploads.fetch_add(1, Ordering::Relaxed);
        let result = stream(&share, need.ranges, &mut writers);
        share.uploads.fetch_sub(1, Ordering::Relaxed);
        result
    }

    /// Waits for the other links of `session`, up to `count`.
    fn collect(&self, session: u64, count: usize) -> Vec<LinkWriter> {
        poll_until(LINKS_TIMEOUT, Duration::from_millis(20), || self.waiting.lock().unwrap().get(&session).map_or(0, |(_, links)| links.len()) >= count);
        self.waiting.lock().unwrap().remove(&session).map(|(_, links)| links).unwrap_or_default()
    }
}

/// Sends every needed chunk across `writers`, each link taking the next one.
fn stream(share: &Share, ranges: Vec<(u64, u64)>, writers: &mut [LinkWriter]) -> io::Result<()> {
    let chunks = &share.manifest.chunks();
    let queue = &ChunkQueue::new(ranges);
    thread::scope(|scope| {
        let workers: Vec<_> = writers.iter_mut().map(|writer| scope.spawn(move || send_chunks(writer, queue, chunks, share))).collect();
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
            read_exact_at(file, &mut frame[FRAME_HEADER..], place.offset)?;
            writer.send(&mut frame)?;
        }
        Ok(())
    })();
    let mut end = END_OF_CHUNKS.to_le_bytes().to_vec();
    let _ = writer.send(&mut end);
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
