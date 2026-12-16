//! The receiving side: checks the file list, says which chunks it still
//! needs, and writes chunks straight into place as they arrive.

use super::connect::Links;
use super::link::SecureLink;
use super::manifest::{safe_relative_path, ChunkMap, Manifest};
use super::progress::ChunkProgress;
use super::sender::END_OF_CHUNKS;
use super::shared::Shared;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

/// Hidden folder in the destination that holds resume data.
const STATE_FOLDER: &str = ".rbx-fast-send";
const CHECKPOINT_INTERVAL: Duration = Duration::from_secs(2);

pub fn receive(links: Links, folder: &Path, shared: &Shared) -> io::Result<()> {
    let Links { mut control, data } = links;
    let manifest: Manifest = control.recv_json()?;
    manifest.validate().map_err(|e| io::Error::other(e.message().to_string()))?;
    let chunks = manifest.chunks();

    let state_folder = folder.join(STATE_FOLDER);
    fs::create_dir_all(&state_folder)?;
    let progress_path = state_folder.join(format!("{}.progress", manifest.fingerprint()));
    let saved = ChunkProgress::load(&progress_path, chunks.total());
    let resuming = saved.is_some();
    let progress = saved.unwrap_or_else(|| ChunkProgress::empty(chunks.total()));
    let files = open_files(&manifest, folder, resuming)?;

    let already: u64 = (0..chunks.total())
        .filter(|&c| progress.has(c))
        .filter_map(|c| chunks.place(c))
        .map(|p| p.length as u64)
        .sum();
    shared.start(manifest.total_bytes(), already, manifest.files.len() as u64);
    progress.save(&progress_path)?;
    control.send_json(&progress.missing())?;

    let progress = Mutex::new(progress);
    let checkpoint = || -> io::Result<()> {
        let snapshot = progress.lock().unwrap().clone();
        for file in &files {
            file.sync_data()?;
        }
        snapshot.save(&progress_path)
    };
    thread::scope(|scope| {
        let workers: Vec<_> = data
            .into_iter()
            .map(|link| scope.spawn(|| receive_chunks(link, &chunks, &files, &progress, shared)))
            .collect();
        let mut last = Instant::now();
        while !workers.iter().all(|w| w.is_finished()) {
            thread::sleep(Duration::from_millis(200));
            if last.elapsed() >= CHECKPOINT_INTERVAL {
                let _ = checkpoint();
                last = Instant::now();
            }
        }
        workers.into_iter().map(|w| w.join().unwrap_or_else(|_| Err(io::Error::other("A receiver thread crashed.")))).collect::<io::Result<Vec<_>>>()
    })
    .inspect_err(|_| {
        let _ = checkpoint();
    })?;

    checkpoint()?;
    if !progress.lock().unwrap().is_complete() {
        return Err(io::Error::other("The sender stopped before every file arrived. Start again to resume."));
    }
    let _ = fs::remove_file(&progress_path);
    let _ = fs::remove_dir(&state_folder);
    control.send_json(&"done")
}

fn open_files(manifest: &Manifest, folder: &Path, resuming: bool) -> io::Result<Vec<File>> {
    manifest
        .files
        .iter()
        .map(|entry| {
            let path: PathBuf = folder.join(safe_relative_path(&entry.path).expect("validated"));
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let file = OpenOptions::new().read(true).write(true).create(true).truncate(!resuming).open(&path)?;
            if file.metadata()?.len() != entry.size {
                file.set_len(entry.size)?;
            }
            Ok(file)
        })
        .collect()
}

fn receive_chunks(mut link: SecureLink, chunks: &ChunkMap, files: &[File], progress: &Mutex<ChunkProgress>, shared: &Shared) -> io::Result<()> {
    let mut frame = Vec::with_capacity(super::manifest::CHUNK_SIZE as usize + 64);
    loop {
        shared.check_cancelled()?;
        link.recv(&mut frame)?;
        let malformed = || io::Error::new(io::ErrorKind::InvalidData, "The sender sent a malformed chunk.");
        let chunk = u64::from_le_bytes(frame.get(..8).ok_or_else(malformed)?.try_into().unwrap());
        if chunk == END_OF_CHUNKS {
            return Ok(());
        }
        let place = chunks.place(chunk).ok_or_else(malformed)?;
        if frame.len() - 8 != place.length {
            return Err(malformed());
        }
        write_all_at(&files[place.file], &frame[8..], place.offset)?;
        if progress.lock().unwrap().mark(chunk) {
            shared.add_done(place.length as u64);
        }
    }
}

#[cfg(windows)]
fn write_all_at(file: &File, mut buffer: &[u8], mut offset: u64) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buffer.is_empty() {
        let written = file.seek_write(buffer, offset)?;
        buffer = &buffer[written..];
        offset += written as u64;
    }
    Ok(())
}

#[cfg(not(windows))]
fn write_all_at(file: &File, buffer: &[u8], offset: u64) -> io::Result<()> {
    std::os::unix::fs::FileExt::write_all_at(file, buffer, offset)
}
