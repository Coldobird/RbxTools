//! The receiving side of one download: checks the file list, says which
//! chunks it still needs, and writes chunks straight into place as they
//! arrive on any link.

use super::manifest::{safe_relative_path, ChunkMap, Manifest};
use super::progress::ChunkProgress;
use super::transfer::Transfer;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Hidden folder in the destination that holds resume data.
const STATE_FOLDER: &str = ".rbx-fast-send";

pub struct Incoming {
    pub transfer: Arc<Transfer>,
    chunks: ChunkMap,
    files: Vec<File>,
    progress: Mutex<ChunkProgress>,
    /// One save at a time: links that fail together all checkpoint.
    saving: Mutex<()>,
    progress_path: PathBuf,
    /// Connections that carried their last chunk of this transfer.
    ends: AtomicUsize,
    links: usize,
}

impl Incoming {
    /// Prepares `folder` for `manifest` and returns the chunks still needed.
    pub fn open(transfer: Arc<Transfer>, manifest: &Manifest, folder: &Path, links: usize) -> io::Result<(Self, Vec<(u64, u64)>)> {
        manifest.validate().map_err(|e| io::Error::other(e.message().to_string()))?;
        let chunks = manifest.chunks();
        let state_folder = folder.join(STATE_FOLDER);
        fs::create_dir_all(&state_folder)?;
        let progress_path = state_folder.join(format!("{}.progress", manifest.fingerprint()));
        let saved = ChunkProgress::load(&progress_path, chunks.total());
        // Saved progress counts only while every file it describes is still there.
        let saved = saved.filter(|_| {
            manifest.files.iter().all(|entry| {
                let path = folder.join(safe_relative_path(&entry.path).expect("validated"));
                fs::metadata(path).is_ok_and(|m| m.len() == entry.size)
            })
        });
        let resuming = saved.is_some();
        // A fresh download never writes over something already saved, such as
        // another member's item with the same name.
        if let Some(top) = manifest.files.first().and_then(|f| f.path.split('/').next()) {
            if !resuming && folder.join(top).exists() {
                return Err(io::Error::other(format!("Your save folder already has a \"{top}\". Move or rename it so it isn't overwritten.")));
            }
        }
        let progress = saved.unwrap_or_else(|| ChunkProgress::empty(chunks.total()));
        let files = open_files(manifest, folder, resuming)?;
        let already: u64 = (0..chunks.total())
            .filter(|&c| progress.has(c))
            .filter_map(|c| chunks.place(c))
            .map(|p| p.length as u64)
            .sum();
        progress.save(&progress_path)?;
        let needed = progress.missing();
        transfer.start(manifest.total_bytes(), already, manifest.files.len() as u64);
        let incoming = Self {
            transfer,
            chunks,
            files,
            progress: Mutex::new(progress),
            saving: Mutex::new(()),
            progress_path,
            ends: AtomicUsize::new(0),
            links,
        };
        Ok((incoming, needed))
    }

    pub fn write(&self, chunk: u64, data: &[u8]) -> io::Result<()> {
        if !self.transfer.is_active() {
            return Ok(());
        }
        let malformed = || io::Error::new(io::ErrorKind::InvalidData, "The sharing computer sent a malformed chunk.");
        let place = self.chunks.place(chunk).ok_or_else(malformed)?;
        if data.len() != place.length {
            return Err(malformed());
        }
        write_all_at(&self.files[place.file], data, place.offset)?;
        if self.progress.lock().unwrap().mark(chunk) {
            self.transfer.add_done(place.length as u64);
        }
        Ok(())
    }

    /// Counts one connection's end marker, returning true for the last one.
    pub fn end(&self) -> bool {
        self.ends.fetch_add(1, Ordering::Relaxed) + 1 == self.links
    }

    /// Saves what arrived so far, so a later transfer of the same files resumes.
    pub fn checkpoint(&self) -> io::Result<()> {
        let _saving = self.saving.lock().unwrap();
        let snapshot = self.progress.lock().unwrap().clone();
        for file in &self.files {
            file.sync_data()?;
        }
        snapshot.save(&self.progress_path)
    }

    /// Settles the transfer after every connection ended.
    pub fn settle(&self) {
        if let Err(error) = self.checkpoint() {
            return self.transfer.finish(Err(error));
        }
        if self.progress.lock().unwrap().is_complete() {
            let _ = fs::remove_file(&self.progress_path);
            if let Some(folder) = self.progress_path.parent() {
                let _ = fs::remove_dir(folder);
            }
            return self.transfer.finish(Ok(()));
        }
        // After a pause this ends as paused; otherwise the sharer stopped.
        self.transfer.finish(Err(io::Error::other("The sharer stopped before every file arrived.")));
    }

    /// Ends the transfer early, keeping what arrived for a resume.
    pub fn abandon(&self, error: io::Error) {
        let _ = self.checkpoint();
        self.transfer.finish(Err(error));
    }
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
