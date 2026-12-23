//! What LoadShare remembers between runs: your name, where downloads go and
//! your saved groups. Saved as `loadshare.json` in the app's config folder.

use serde::{Deserialize, Serialize};
use std::net::SocketAddrV6;
use std::path::{Path, PathBuf};
use std::time::Duration;

const READ_RETRIES: u32 = 10;
const READ_RETRY_DELAY: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// The name the others see, the same in every group.
    pub name: Option<String>,
    /// Tells the others it's you on every visit, whatever your name.
    pub key: Option<String>,
    pub save_folder: Option<PathBuf>,
    pub groups: Vec<SavedGroup>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedGroup {
    pub id: String,
    pub name: String,
    /// The latest code; it holds the group's secret.
    pub code: String,
    /// Where members were reached, most recent first, to find them next time.
    #[serde(default)]
    pub addresses: Vec<SocketAddrV6>,
    /// Who's been in the group, most recently seen first.
    #[serde(default)]
    pub members: Vec<KnownMember>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownMember {
    pub key: String,
    pub name: String,
}

pub struct SettingsFile {
    path: Option<PathBuf>,
    /// The file exists but couldn't be read, so saving would lose what's in it.
    unread: bool,
    pub current: Settings,
}

impl SettingsFile {
    /// Reads the settings in `folder`; missing or damaged ones start empty.
    /// Without a folder nothing is saved.
    pub fn open(folder: Option<PathBuf>) -> Self {
        let path = folder.map(|f| f.join("loadshare.json"));
        match path.as_deref().map_or_else(|| Ok(Settings::default()), read) {
            Ok(current) => Self { path, unread: false, current },
            Err(_) => Self { path, unread: true, current: Settings::default() },
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else { return Ok(()) };
        if self.unread {
            return Err(std::io::Error::other("Your saved groups couldn't be read, so nothing was saved over them. Restart RBX Tools to try again."));
        }
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let temporary = path.with_extension("tmp");
        std::fs::write(&temporary, serde_json::to_vec_pretty(&self.current)?)?;
        std::fs::rename(&temporary, path)
    }

    pub fn group(&self, id: &str) -> Option<&SavedGroup> {
        self.current.groups.iter().find(|g| g.id == id)
    }

    /// Adds `group`, or updates the saved one with the same id.
    pub fn remember(&mut self, group: SavedGroup) {
        match self.current.groups.iter_mut().find(|g| g.id == group.id) {
            Some(saved) => *saved = group,
            None => self.current.groups.push(group),
        }
    }
}

/// The settings at `path`; a missing file is empty. A damaged one is set
/// aside, with its group secrets, instead of being overwritten by the next
/// save. Fails while another program, such as a backup, holds the file.
fn read(path: &Path) -> std::io::Result<Settings> {
    let mut tries = 0;
    let bytes = loop {
        match std::fs::read(path) {
            Ok(bytes) => break bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
            Err(error) if tries == READ_RETRIES => return Err(error),
            Err(_) => std::thread::sleep(READ_RETRY_DELAY),
        }
        tries += 1;
    };
    Ok(serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let _ = std::fs::rename(path, path.with_extension("bad.json"));
        Settings::default()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_cannot_be_read_is_never_saved_over() {
        let folder = tempfile::tempdir().unwrap();
        // A folder in the file's place can't be read as one.
        let path = folder.path().join("loadshare.json");
        std::fs::create_dir(&path).unwrap();
        assert!(SettingsFile::open(Some(folder.path().into())).save().is_err());
        assert!(path.is_dir());
        assert!(!folder.path().join("loadshare.tmp").exists());
    }

    #[test]
    fn a_damaged_file_is_set_aside() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("loadshare.json"), b"{oops").unwrap();
        SettingsFile::open(Some(folder.path().into())).save().unwrap();
        assert_eq!(std::fs::read(folder.path().join("loadshare.bad.json")).unwrap(), b"{oops");
    }
}
