//! What LoadShare remembers between runs: your name, where downloads go and
//! your saved groups. Saved as `loadshare.json` in the app's config folder.

use serde::{Deserialize, Serialize};
use std::net::SocketAddrV6;
use std::path::PathBuf;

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

impl Settings {
    pub fn group(&self, id: &str) -> Option<&SavedGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    /// Adds `group`, or updates the saved one with the same id.
    pub fn remember(&mut self, group: SavedGroup) {
        match self.groups.iter_mut().find(|g| g.id == group.id) {
            Some(saved) => *saved = group,
            None => self.groups.push(group),
        }
    }
}
