//! Settings kept in a JSON file.

use serde::{de::DeserializeOwned, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// A value and the JSON file it's saved in.
pub struct JsonFile<T> {
    path: Option<PathBuf>,
    current: T,
    /// The file is there but couldn't be read, so saving would lose what it holds.
    unread: bool,
}

impl<T: Clone + Default + Serialize + DeserializeOwned> JsonFile<T> {
    /// Reads the file at `path`; a missing or damaged one starts empty.
    /// Without a path nothing is saved.
    pub fn open(path: Option<PathBuf>) -> Self {
        let saved = path.as_deref().map_or_else(|| Ok(T::default()), read);
        Self { path, unread: saved.is_err(), current: saved.unwrap_or_default() }
    }

    pub fn get(&self) -> &T {
        &self.current
    }

    /// Saves the changed value, then keeps it: after a failed save the old one
    /// stays, so the same change can be tried again.
    pub fn update(&mut self, change: impl FnOnce(&mut T)) -> io::Result<()> {
        let Some(path) = &self.path else {
            change(&mut self.current);
            return Ok(());
        };
        let mut next = if self.unread { read(path)? } else { self.current.clone() };
        change(&mut next);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        write_whole(path, &serde_json::to_vec_pretty(&next)?)?;
        self.current = next;
        self.unread = false;
        Ok(())
    }
}

/// The value at `path`. A damaged file is set aside, with whatever it still
/// holds, instead of being overwritten by the next save.
fn read<T: Default + DeserializeOwned>(path: &Path) -> io::Result<T> {
    let bytes = match fs::read(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        read => read?,
    };
    serde_json::from_slice(&bytes).or_else(|_| {
        fs::rename(path, path.with_extension("bad.json"))?;
        Ok(T::default())
    })
}

/// Replaces the file at `path` in one step, so a crash never leaves half of it.
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, bytes)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("list.json");
        (folder, path)
    }

    #[test]
    fn a_failed_save_keeps_the_old_value_so_it_can_be_tried_again() {
        let (folder, path) = file();
        let mut list = JsonFile::<Vec<u32>>::open(Some(path.clone()));
        list.update(|l| l.push(1)).unwrap();
        // A folder in the temporary file's place makes the save fail.
        let blocker = folder.path().join("list.tmp");
        fs::create_dir(&blocker).unwrap();
        assert!(list.update(|l| l.push(2)).is_err());
        assert_eq!(list.get(), &[1]);
        fs::remove_dir(&blocker).unwrap();
        list.update(|l| l.push(2)).unwrap();
        assert_eq!(JsonFile::<Vec<u32>>::open(Some(path)).get(), &[1, 2]);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_overwritten() {
        let (_folder, path) = file();
        // Reading a folder fails, but not as a missing file does.
        fs::create_dir(&path).unwrap();
        let mut list = JsonFile::<Vec<u32>>::open(Some(path.clone()));
        assert!(list.update(|l| l.push(2)).is_err());
        fs::remove_dir(&path).unwrap();
        fs::write(&path, "[1]").unwrap();
        list.update(|l| l.push(2)).unwrap();
        assert_eq!(list.get(), &[1, 2]);
    }

    #[test]
    fn a_damaged_file_is_set_aside() {
        let (folder, path) = file();
        fs::write(&path, "[1").unwrap();
        assert!(JsonFile::<Vec<u32>>::open(Some(path)).get().is_empty());
        assert_eq!(fs::read(folder.path().join("list.bad.json")).unwrap(), b"[1");
    }
}
