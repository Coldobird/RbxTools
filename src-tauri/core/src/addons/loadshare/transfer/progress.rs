//! Which chunks the receiver already has, saved beside the files so an
//! interrupted transfer picks up where it stopped.

use std::fs;
use std::io;
use std::path::PathBuf;

#[derive(Clone)]
pub struct ChunkProgress {
    bits: Vec<u8>,
    total: u64,
    done: u64,
}

impl ChunkProgress {
    pub fn empty(total: u64) -> Self {
        Self { bits: vec![0; total.div_ceil(8) as usize], total, done: 0 }
    }

    /// The saved progress, if it exists and fits a transfer of `total` chunks.
    pub fn load(path: &PathBuf, total: u64) -> Option<Self> {
        let bits = fs::read(path).ok()?;
        if bits.len() != total.div_ceil(8) as usize {
            return None;
        }
        let mut progress = Self { bits, total, done: 0 };
        progress.done = (0..total).filter(|&c| progress.has(c)).count() as u64;
        Some(progress)
    }

    pub fn save(&self, path: &PathBuf) -> io::Result<()> {
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, &self.bits)?;
        fs::rename(&temporary, path)
    }

    pub fn has(&self, chunk: u64) -> bool {
        self.bits[(chunk / 8) as usize] & (1 << (chunk % 8)) != 0
    }

    /// Marks `chunk` received, returning whether it was new.
    pub fn mark(&mut self, chunk: u64) -> bool {
        if chunk >= self.total || self.has(chunk) {
            return false;
        }
        self.bits[(chunk / 8) as usize] |= 1 << (chunk % 8);
        self.done += 1;
        true
    }

    pub fn is_complete(&self) -> bool {
        self.done == self.total
    }

    /// The chunks still needed, as `[start, end)` ranges.
    pub fn missing(&self) -> Vec<(u64, u64)> {
        let mut ranges: Vec<(u64, u64)> = Vec::new();
        for chunk in (0..self.total).filter(|&c| !self.has(c)) {
            match ranges.last_mut() {
                Some(last) if last.1 == chunk => last.1 += 1,
                _ => ranges.push((chunk, chunk + 1)),
            }
        }
        ranges
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_chunks_group_into_ranges() {
        let mut progress = ChunkProgress::empty(10);
        for chunk in [0, 1, 4, 9] {
            assert!(progress.mark(chunk));
        }
        assert!(!progress.mark(4));
        assert_eq!(progress.missing(), vec![(2, 4), (5, 9)]);
        assert!(!progress.is_complete());
    }

    #[test]
    fn saved_progress_loads_back() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("p");
        let mut progress = ChunkProgress::empty(12);
        progress.mark(3);
        progress.save(&path).unwrap();
        assert_eq!(ChunkProgress::load(&path, 12).unwrap().missing(), vec![(0, 3), (4, 12)]);
        assert!(ChunkProgress::load(&path, 99).is_none());
    }
}
