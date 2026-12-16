//! The sending side: offers the file list, then streams every chunk the
//! receiver still needs across the parallel connections.

use super::connect::Links;
use super::link::SecureLink;
use super::manifest::{ChunkMap, Manifest};
use super::shared::Shared;
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

/// Marks the end of a connection's chunks.
pub const END_OF_CHUNKS: u64 = u64::MAX;
const FINISH_TIMEOUT: Duration = Duration::from_secs(600);

pub fn send(links: Links, manifest: &Manifest, sources: &[PathBuf], shared: &Shared) -> io::Result<()> {
    let Links { mut control, data } = links;
    control.send_json(manifest)?;
    let needed: Vec<(u64, u64)> = control.recv_json()?;
    let chunks = manifest.chunks();
    let needed_bytes: u64 = needed
        .iter()
        .flat_map(|&(start, end)| start..end)
        .filter_map(|chunk| chunks.place(chunk))
        .map(|place| place.length as u64)
        .sum();
    let total = manifest.total_bytes();
    shared.start(total, total.saturating_sub(needed_bytes), manifest.files.len() as u64);

    let queue = ChunkQueue::new(needed);
    thread::scope(|scope| {
        let workers: Vec<_> = data
            .into_iter()
            .map(|link| scope.spawn(|| send_chunks(link, &queue, &chunks, sources, shared)))
            .collect();
        workers.into_iter().map(|w| w.join().unwrap_or_else(|_| Err(io::Error::other("A sender thread crashed.")))).collect::<io::Result<Vec<_>>>()
    })?;

    control.set_read_timeout(Some(FINISH_TIMEOUT))?;
    let _: String = control.recv_json()?;
    Ok(())
}

fn send_chunks(mut link: SecureLink, queue: &ChunkQueue, chunks: &ChunkMap, sources: &[PathBuf], shared: &Shared) -> io::Result<()> {
    let mut files: HashMap<usize, File> = HashMap::new();
    let mut frame = Vec::with_capacity(super::manifest::CHUNK_SIZE as usize + 8);
    while let Some(chunk) = queue.next() {
        shared.check_cancelled()?;
        let place = chunks.place(chunk).ok_or_else(|| io::Error::other("The receiver asked for a chunk that doesn't exist."))?;
        let file = match files.entry(place.file) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => entry.insert(File::open(&sources[place.file])?),
        };
        frame.clear();
        frame.extend_from_slice(&chunk.to_le_bytes());
        frame.resize(8 + place.length, 0);
        read_exact_at(file, &mut frame[8..], place.offset)?;
        link.send(&mut frame)?;
        shared.add_done(place.length as u64);
    }
    link.send(&mut END_OF_CHUNKS.to_le_bytes())?;
    let _ = link.stream().shutdown(std::net::Shutdown::Write);
    Ok(())
}

/// Hands out the needed chunks in order, one at a time, to whichever
/// connection is free.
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
            0 => return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "A file got shorter while sending it.")),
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
