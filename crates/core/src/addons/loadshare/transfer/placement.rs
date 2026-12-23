//! Creating a fresh download's files without ever touching one that already
//! exists. Whatever it created is removed again unless every file was made,
//! so a full disk leaves nothing behind that would block another try.

use super::manifest::{safe_relative_path, Manifest};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

pub struct Placement {
    files: Vec<File>,
    created_files: Vec<PathBuf>,
    /// Parents before the folders inside them.
    created_folders: Vec<PathBuf>,
    /// The same folders, for looking them up.
    has_folder: HashSet<PathBuf>,
}

impl Placement {
    /// Creates every file of the validated `manifest` in `folder` at its full
    /// size. Fails if anything with the item's name is already there.
    pub fn create(manifest: &Manifest, folder: &Path) -> io::Result<Self> {
        let top = manifest.top();
        if fs::symlink_metadata(folder.join(top)).is_ok() {
            return Err(already_there(top));
        }
        let needed = manifest.total_bytes();
        if free_space(folder).is_some_and(|free| free < needed) {
            return Err(io::Error::new(io::ErrorKind::StorageFull, "There isn't enough free space in your save folder for this."));
        }
        let mut placement = Self { files: Vec::new(), created_files: Vec::new(), created_folders: Vec::new(), has_folder: HashSet::new() };
        for entry in &manifest.files {
            let relative = safe_relative_path(&entry.path).expect("validated");
            placement.create_parents(folder, &relative)?;
            let path = folder.join(&relative);
            // `create_new` refuses an existing file, even one made a moment ago.
            let file = for_download().create_new(true).open(&path).map_err(|error| match error.kind() {
                io::ErrorKind::AlreadyExists => already_there(top),
                _ => error,
            })?;
            placement.created_files.push(path);
            file.set_len(entry.size)?;
            placement.files.push(file);
        }
        Ok(placement)
    }

    /// Keeps the files and hands them over, in the manifest's order.
    pub fn keep(mut self) -> Vec<File> {
        self.created_files.clear();
        self.created_folders.clear();
        std::mem::take(&mut self.files)
    }

    /// Creates the folders above `relative`. The topmost must be new: another
    /// download may have just claimed the same name.
    fn create_parents(&mut self, folder: &Path, relative: &Path) -> io::Result<()> {
        let mut parents: Vec<&Path> = relative.ancestors().skip(1).filter(|p| !p.as_os_str().is_empty()).collect();
        parents.reverse();
        for parent in parents {
            let path = folder.join(parent);
            if self.has_folder.contains(&path) {
                continue;
            }
            fs::create_dir(&path).map_err(|error| match error.kind() {
                io::ErrorKind::AlreadyExists => already_there(&parent.to_string_lossy()),
                _ => error,
            })?;
            self.has_folder.insert(path.clone());
            self.created_folders.push(path);
        }
        Ok(())
    }
}

impl Drop for Placement {
    fn drop(&mut self) {
        // Windows can't remove open files.
        self.files.clear();
        for file in &self.created_files {
            let _ = fs::remove_file(file);
        }
        // Only empties: a folder that got other files meanwhile stays.
        for folder in self.created_folders.iter().rev() {
            let _ = fs::remove_dir(folder);
        }
    }
}

/// Opens a download's files so nobody else can write to them meanwhile: not
/// even another download of an identical item. They can still be deleted.
pub fn for_download() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ};
        options.share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE);
    }
    options
}

fn already_there(name: &str) -> io::Error {
    io::Error::other(format!("Your save folder already has a \"{name}\". Move or rename it so it isn't overwritten."))
}

/// Bytes this user can still write in `folder`, if Windows can tell.
#[cfg(windows)]
fn free_space(folder: &Path) -> Option<u64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let path = crate::win32::wide(folder);
    let mut free = 0u64;
    // SAFETY: the path is NUL-terminated and `free` outlives the call.
    let read = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (read != 0).then_some(free)
}

#[cfg(not(windows))]
fn free_space(_folder: &Path) -> Option<u64> {
    None
}
