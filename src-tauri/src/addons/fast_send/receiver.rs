//! The receiving side of one download: checks the file list, says which
//! chunks it still needs, and writes chunks straight into place as they
//! arrive on any link.

use super::manifest::{safe_relative_path, ChunkMap, Manifest};
use super::placement::{for_download, Placement};
use super::progress::ChunkProgress;
use super::protocol::ItemInfo;
use super::transfer::Transfer;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// Hidden folder in the destination that holds resume data.
const STATE_FOLDER: &str = ".rbx-fast-send";

pub struct Incoming {
    pub transfer: Arc<Transfer>,
    chunks: ChunkMap,
    files: Vec<File>,
    /// Files written since they were last flushed to disk.
    unflushed: Vec<AtomicBool>,
    progress: Mutex<ChunkProgress>,
    /// Whether the transfer's outcome was decided. Held while saving, so saves
    /// never overlap, and none follows the last.
    settled: Mutex<bool>,
    progress_path: PathBuf,
    /// Connections that carried their last chunk of this transfer.
    ends: AtomicUsize,
    links: usize,
}

impl Incoming {
    /// Prepares `folder` for `manifest`, the sharer's file list of `item`,
    /// and returns the chunks still needed.
    pub fn open(transfer: Arc<Transfer>, manifest: &Manifest, item: &ItemInfo, folder: &Path, links: usize) -> io::Result<(Self, Vec<(u64, u64)>)> {
        manifest.validate(item).map_err(|e| io::Error::other(e.message().to_string()))?;
        let chunks = manifest.chunks();
        let state_folder = folder.join(STATE_FOLDER);
        fs::create_dir_all(&state_folder)?;
        let progress_path = state_folder.join(format!("{}.progress", manifest.fingerprint()));
        let saved = ChunkProgress::load(&progress_path, chunks.total());
        // Saved progress counts only while every file it describes is still there.
        let saved = saved.filter(|_| {
            manifest.files.iter().all(|entry| {
                let path = folder.join(safe_relative_path(&entry.path).expect("validated"));
                fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == entry.size)
            })
        });
        let (progress, files) = match saved {
            Some(progress) => (progress, reopen_files(manifest, folder)?),
            None => {
                let placement = Placement::create(manifest, folder)?;
                let progress = ChunkProgress::empty(chunks.total());
                progress.save(&progress_path)?;
                (progress, placement.keep())
            }
        };
        let already: u64 = (0..chunks.total())
            .filter(|&c| progress.has(c))
            .filter_map(|c| chunks.place(c))
            .map(|p| p.length as u64)
            .sum();
        let needed = progress.missing();
        transfer.start(manifest.total_bytes(), already, manifest.files.len() as u64);
        let incoming = Self {
            transfer,
            chunks,
            unflushed: files.iter().map(|_| AtomicBool::new(false)).collect(),
            files,
            progress: Mutex::new(progress),
            settled: Mutex::new(false),
            progress_path,
            ends: AtomicUsize::new(0),
            links,
        };
        Ok((incoming, needed))
    }

    /// Writes one chunk, returning true if it was the last one missing.
    pub fn write(&self, chunk: u64, data: &[u8]) -> io::Result<bool> {
        if !self.transfer.is_active() {
            return Ok(false);
        }
        let malformed = || io::Error::new(io::ErrorKind::InvalidData, "The sharing computer sent a malformed chunk.");
        let place = self.chunks.place(chunk).ok_or_else(malformed)?;
        if data.len() != place.length {
            return Err(malformed());
        }
        write_all_at(&self.files[place.file], data, place.offset)?;
        // Before the chunk counts as received, so a save flushes it first.
        self.unflushed[place.file].store(true, Ordering::SeqCst);
        let mut progress = self.progress.lock().unwrap();
        if !self.transfer.is_active() {
            return Ok(false); // It ended meanwhile, and its last save may be over.
        }
        let new = progress.mark(chunk);
        if new {
            self.transfer.add_done(place.length as u64);
        }
        Ok(new && progress.is_complete())
    }

    /// Counts one connection's end marker, returning true for the last one.
    pub fn end(&self) -> bool {
        self.ends.fetch_add(1, Ordering::Relaxed) + 1 == self.links
    }

    /// Saves what arrived so far, so a later transfer of the same files resumes.
    pub fn checkpoint(&self) -> io::Result<()> {
        let settled = self.settled.lock().unwrap();
        if *settled {
            return Ok(());
        }
        self.save(&settled)
    }

    fn save(&self, _settled: &MutexGuard<'_, bool>) -> io::Result<()> {
        let snapshot = self.progress.lock().unwrap().clone();
        for (file, unflushed) in self.files.iter().zip(&self.unflushed) {
            if unflushed.swap(false, Ordering::SeqCst) {
                file.sync_data().inspect_err(|_| unflushed.store(true, Ordering::SeqCst))?;
            }
        }
        snapshot.save(&self.progress_path)
    }

    /// Settles the transfer once every chunk arrived or every connection ended.
    pub fn settle(&self) {
        let mut settled = self.settled.lock().unwrap();
        if std::mem::replace(&mut *settled, true) {
            return;
        }
        if let Err(error) = self.save(&settled) {
            return self.transfer.finish(Err(error));
        }
        if !self.progress.lock().unwrap().is_complete() {
            // After a pause this ends as paused; otherwise the sharer stopped.
            return self.transfer.finish(Err(io::Error::other("The sharer stopped before every file arrived.")));
        }
        let _ = fs::remove_file(&self.progress_path);
        if let Some(folder) = self.progress_path.parent() {
            let _ = fs::remove_dir(folder);
        }
        self.transfer.finish(Ok(()));
    }

    /// Ends the transfer early, keeping what arrived for a resume.
    pub fn abandon(&self, error: io::Error) {
        let mut settled = self.settled.lock().unwrap();
        if std::mem::replace(&mut *settled, true) {
            return;
        }
        {
            // No chunk counts after this, so the save below misses none.
            let _progress = self.progress.lock().unwrap();
            self.transfer.finish(Err(error));
        }
        let _ = self.save(&settled);
    }
}

/// Opens the files of an unfinished download again, as they were left.
fn reopen_files(manifest: &Manifest, folder: &Path) -> io::Result<Vec<File>> {
    const SHARING_VIOLATION: i32 = 32;
    manifest
        .files
        .iter()
        .map(|entry| {
            for_download().open(folder.join(safe_relative_path(&entry.path).expect("validated"))).map_err(|error| match error.raw_os_error() {
                Some(SHARING_VIOLATION) => io::Error::other(format!("\"{}\" is in use, maybe by another download of the same files.", entry.path)),
                _ => error,
            })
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

#[cfg(test)]
mod tests {
    use super::super::manifest::{ManifestFile, CHUNK_SIZE};
    use super::super::transfer::TransferPhase;
    use super::*;

    /// A sharer's offer of one item, received into a temporary save folder.
    struct Offer {
        folder: tempfile::TempDir,
        item: ItemInfo,
        manifest: Manifest,
    }

    impl Offer {
        /// An honest listing of `files` shared as `name`.
        fn of(name: &str, files: &[(&str, u64)]) -> Self {
            let files: Vec<_> = files.iter().map(|(path, size)| ManifestFile { path: path.to_string(), size: *size, modified: 1 }).collect();
            let item = ItemInfo {
                id: "item".into(),
                owner: 1,
                name: name.into(),
                total_bytes: files.iter().fold(0, |sum, f| sum.wrapping_add(f.size)),
                file_count: files.len() as u64,
                folder: false,
            };
            Self { folder: tempfile::tempdir().unwrap(), item, manifest: Manifest { chunk_size: CHUNK_SIZE, files } }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.folder.path().join(name)
        }

        fn open(&self) -> io::Result<(Incoming, Vec<(u64, u64)>)> {
            Incoming::open(Arc::new(Transfer::new()), &self.manifest, &self.item, self.folder.path(), 1)
        }

        fn refusal(&self) -> String {
            self.open().err().expect("the offer must be refused").to_string()
        }
    }

    #[test]
    fn a_file_list_cannot_reach_beyond_its_own_item() {
        let offer = Offer::of("holiday.jpg", &[("holiday.jpg", 3), ("thesis.docx", 5)]);
        fs::write(offer.path("thesis.docx"), b"years of work").unwrap();
        offer.refusal();
        assert_eq!(fs::read(offer.path("thesis.docx")).unwrap(), b"years of work");
        assert!(!offer.path("holiday.jpg").exists());

        Offer::of("game", &[("game/a", 1), ("game/A", 1)]).refusal();
        Offer::of("game", &[("other/a", 1)]).refusal();
        Offer::of("game", &[]).refusal();
    }

    #[test]
    fn a_file_list_must_match_the_listed_item() {
        let mut bigger = Offer::of("movie.mkv", &[("movie.mkv", 5)]);
        bigger.manifest.files[0].size = 1 << 40;
        bigger.refusal();
        assert!(!bigger.path("movie.mkv").exists());

        let mut more = Offer::of("game", &[("game/a", 1), ("game/b", 0)]);
        more.item.file_count = 1;
        more.refusal();
    }

    #[test]
    fn impossible_sizes_are_refused_before_anything_is_allocated() {
        Offer::of("huge", &[("huge", 1 << 60)]).refusal();
        Offer::of("huge", &[("huge/a", u64::MAX), ("huge/b", 2)]).refusal();
        let mut tiny_chunks = Offer::of("file", &[("file", 1 << 40)]);
        tiny_chunks.manifest.chunk_size = 1;
        tiny_chunks.refusal();
    }

    #[test]
    fn a_download_that_could_not_create_its_files_can_be_tried_again() {
        // The second file needs a folder where the first file already is.
        let mut offer = Offer::of("game", &[("game/a", 4), ("game/a/b", 4)]);
        assert!(offer.open().is_err());
        assert!(!offer.path("game").exists());

        offer.manifest.files[1].path = "game/b".into();
        assert!(offer.open().is_ok());
    }

    #[test]
    fn identical_items_never_download_into_the_same_files_at_once() {
        let offer = Offer::of("note", &[("note", 5)]);
        let (first, _) = offer.open().unwrap();
        assert!(offer.refusal().contains("in use"));
        assert!(first.write(0, b"hello").unwrap());
        first.settle();
        assert_eq!(fs::read(offer.path("note")).unwrap(), b"hello");
        drop(first);
        assert!(offer.refusal().contains("already has"));
    }

    #[test]
    fn a_stopped_download_resumes_with_what_arrived() {
        let offer = Offer::of("pair", &[("pair/a", 3), ("pair/b", 3)]);
        let (stopped, _) = offer.open().unwrap();
        stopped.write(0, b"one").unwrap();
        stopped.abandon(io::ErrorKind::ConnectionReset.into());
        drop(stopped);
        let (resumed, needed) = offer.open().unwrap();
        assert_eq!(needed, vec![(1, 2)]);
        assert!(resumed.write(1, b"two").unwrap());
        assert_eq!(fs::read(offer.path("pair/a")).unwrap(), b"one");
    }

    #[test]
    fn the_last_chunk_finishes_a_download_without_waiting_for_its_links() {
        let offer = Offer::of("note", &[("note", 5)]);
        let (incoming, needed) = offer.open().unwrap();
        assert_eq!(needed, vec![(0, 1)]);
        assert!(incoming.write(0, b"hello").unwrap());
        incoming.settle();
        incoming.abandon(io::ErrorKind::TimedOut.into());
        assert_eq!(incoming.transfer.phase(), TransferPhase::Done);
        assert_eq!(fs::read(offer.path("note")).unwrap(), b"hello");
        assert!(!offer.path(STATE_FOLDER).exists(), "no resume data is left behind");
    }
}
