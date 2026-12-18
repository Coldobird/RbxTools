//! What LoadShare remembers between runs: your name, where downloads go and
//! your saved groups. Saved as `loadshare.json` in the app's config folder.

use serde::{Deserialize, Serialize};
use std::net::SocketAddrV6;
use std::path::{Path, PathBuf};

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
    pub current: Settings,
}

impl SettingsFile {
    /// Reads the settings in `folder`; missing or unreadable ones start empty.
    /// Without a folder nothing is saved.
    pub fn open(folder: Option<PathBuf>) -> Self {
        let path = folder.map(|f| f.join("loadshare.json"));
        let current = path.as_deref().map_or_else(Settings::default, read);
        Self { path, current }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else { return Ok(()) };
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

/// The settings at `path`. An unreadable file is set aside, with its group
/// secrets, instead of being overwritten by the next save.
fn read(path: &Path) -> Settings {
    let Ok(bytes) = std::fs::read(path) else { return Settings::default() };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let _ = std::fs::rename(path, path.with_extension("bad.json"));
        Settings::default()
    })
}
