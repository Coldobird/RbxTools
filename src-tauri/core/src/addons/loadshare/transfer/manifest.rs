//! The list of files in a transfer, and how they split into fixed-size chunks
//! that travel independently over the parallel connections.

use crate::addons::loadshare::code::hex;
use crate::Error;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const CHUNK_SIZE: u64 = 4 << 20;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ManifestFile {
    /// Relative path, folders separated by `/`.
    pub path: String,
    pub size: u64,
    /// Milliseconds since 1970 when it was last changed, so an edited file
    /// counts as a different download and isn't served as the shared one.
    pub modified: u64,
}

impl ManifestFile {
    /// Whether the file on this computer still matches this entry.
    pub fn matches(&self, metadata: &fs::Metadata) -> bool {
        metadata.len() == self.size && modified_millis(metadata) == self.modified
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Manifest {
    pub chunk_size: u64,
    pub files: Vec<ManifestFile>,
}

/// Where a chunk lives: its file, the offset in it, and its length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkPlace {
    pub file: usize,
    pub offset: u64,
    pub length: usize,
}

impl Manifest {
    /// Lists the file or folder at `path`, returning the manifest, each
    /// file's location on this computer, and the name it's shared under.
    pub fn scan(path: &Path) -> Result<(Self, Vec<PathBuf>, String), Error> {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .ok_or_else(|| Error::from(format!("Can't share {}.", path.display())))?;
        let mut files = Vec::new();
        let mut sources = Vec::new();
        collect(path, &name, &mut files, &mut sources)?;
        if files.is_empty() {
            return Err("That folder has no files to share.".into());
        }
        Ok((Self { chunk_size: CHUNK_SIZE, files }, sources, name))
    }

    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// A short name for this exact set of files, for resuming.
    pub fn fingerprint(&self) -> String {
        let digest = Sha256::digest(serde_json::to_vec(self).unwrap_or_default());
        hex(&digest[..12])
    }

    pub fn chunks(&self) -> ChunkMap {
        let mut starts = Vec::with_capacity(self.files.len());
        let mut total = 0;
        for file in &self.files {
            starts.push(total);
            total += file.size.div_ceil(self.chunk_size);
        }
        ChunkMap { starts, total, sizes: self.files.iter().map(|f| f.size).collect(), chunk_size: self.chunk_size }
    }

    /// Checks every path is a plain relative path that stays inside the
    /// destination folder.
    pub fn validate(&self) -> Result<(), Error> {
        if self.chunk_size == 0 || self.chunk_size > CHUNK_SIZE {
            return Err("The other computer uses an incompatible version of LoadShare.".into());
        }
        for file in &self.files {
            if safe_relative_path(&file.path).is_none() {
                return Err(format!("Refused an unsafe file name: {}", file.path).into());
            }
        }
        Ok(())
    }
}

pub struct ChunkMap {
    starts: Vec<u64>,
    sizes: Vec<u64>,
    total: u64,
    chunk_size: u64,
}

impl ChunkMap {
    pub fn total(&self) -> u64 {
        self.total
    }

    pub fn place(&self, chunk: u64) -> Option<ChunkPlace> {
        if chunk >= self.total {
            return None;
        }
        let file = self.starts.partition_point(|&start| start <= chunk) - 1;
        let offset = (chunk - self.starts[file]) * self.chunk_size;
        let length = (self.sizes[file] - offset).min(self.chunk_size) as usize;
        Some(ChunkPlace { file, offset, length })
    }
}

/// `a/b/c.txt` as a path under the destination, or `None` if it could escape it.
pub fn safe_relative_path(path: &str) -> Option<PathBuf> {
    let mut result = PathBuf::new();
    for part in path.split('/') {
        let invalid = part.is_empty()
            || part == "."
            || part == ".."
            || part.chars().any(|c| matches!(c, '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*') || c.is_control());
        if invalid {
            return None;
        }
        result.push(part);
    }
    let plain = result.components().all(|c| matches!(c, Component::Normal(_)));
    (plain && !result.as_os_str().is_empty()).then_some(result)
}

fn modified_millis(metadata: &fs::Metadata) -> u64 {
    metadata.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)
}

fn collect(path: &Path, name: &str, files: &mut Vec<ManifestFile>, sources: &mut Vec<PathBuf>) -> Result<(), Error> {
    let metadata = fs::metadata(path).map_err(|e| Error::from(format!("Can't read {}: {e}", path.display())))?;
    if metadata.is_file() {
        files.push(ManifestFile { path: name.to_string(), size: metadata.len(), modified: modified_millis(&metadata) });
        sources.push(path.to_path_buf());
    } else if metadata.is_dir() {
        let mut entries: Vec<_> = fs::read_dir(path)?.filter_map(Result::ok).collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let child = format!("{name}/{}", entry.file_name().to_string_lossy());
            collect(&entry.path(), &child, files, sources)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(sizes: &[u64]) -> Manifest {
        Manifest {
            chunk_size: 10,
            files: sizes.iter().enumerate().map(|(i, &size)| ManifestFile { path: format!("f{i}"), size, modified: 0 }).collect(),
        }
    }

    #[test]
    fn chunks_map_to_their_files_skipping_empty_ones() {
        let chunks = manifest(&[0, 25, 0, 10]).chunks();
        assert_eq!(chunks.total(), 4);
        assert_eq!(chunks.place(0), Some(ChunkPlace { file: 1, offset: 0, length: 10 }));
        assert_eq!(chunks.place(2), Some(ChunkPlace { file: 1, offset: 20, length: 5 }));
        assert_eq!(chunks.place(3), Some(ChunkPlace { file: 3, offset: 0, length: 10 }));
        assert_eq!(chunks.place(4), None);
    }

    #[test]
    fn paths_that_leave_the_destination_are_unsafe() {
        assert!(safe_relative_path("games/save 1.dat").is_some());
        for path in ["../x", "a/../../x", "C:/x", "/x", "a\\..\\x", "", "a//b"] {
            assert!(safe_relative_path(path).is_none(), "{path}");
        }
    }
}
