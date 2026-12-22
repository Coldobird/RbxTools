//! The user's saved settings.

use crate::{json_file::JsonFile, steam::SteamExecutable, Error};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preferences {
    steam_path: Option<PathBuf>,
}

/// The user's settings, saved as `settings.json` in the app's config folder.
pub struct PreferencesStore {
    file: Mutex<JsonFile<Preferences>>,
}

impl PreferencesStore {
    /// Opens the settings in `folder`; missing or damaged settings start empty.
    pub fn open(folder: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(folder)?;
        let file = JsonFile::open(Some(folder.join("settings.json")));
        Ok(Self {
            file: Mutex::new(file),
        })
    }

    /// Runs `resolve` with the saved Steam location and saves the location it
    /// returns when that differs. Holding the lock throughout keeps a slow
    /// detection from overwriting a location the user just chose.
    pub fn resolve_steam_path<T>(
        &self,
        resolve: impl FnOnce(Option<&Path>) -> Result<(Option<PathBuf>, T), Error>,
    ) -> Result<T, Error> {
        let mut preferences = self.lock()?;
        let saved = &preferences.get().steam_path;
        let (resolved, result) = resolve(saved.as_deref())?;
        if resolved != *saved {
            preferences
                .update(|p| p.steam_path = resolved)
                .map_err(|e| format!("Could not save detected Steam location: {e}"))?;
        }
        Ok(result)
    }

    /// Saves a Steam location the user chose.
    pub fn set_steam_path(&self, steam: &SteamExecutable) -> Result<(), Error> {
        self.lock()?
            .update(|p| p.steam_path = Some(steam.path().to_path_buf()))
            .map_err(|e| format!("Could not save settings: {e}").into())
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, JsonFile<Preferences>>, Error> {
        self.file.lock().map_err(|_| "Settings unavailable".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_location_survives_reopening() {
        let folder = tempfile::tempdir().unwrap();
        let steam_path = folder.path().join("steam.exe");
        std::fs::write(&steam_path, b"").unwrap();
        let steam = SteamExecutable::new(&steam_path).unwrap();

        PreferencesStore::open(folder.path())
            .unwrap()
            .set_steam_path(&steam)
            .unwrap();
        let reopened = PreferencesStore::open(folder.path()).unwrap();
        let saved = reopened
            .resolve_steam_path(|saved| {
                Ok((saved.map(Path::to_path_buf), saved.map(Path::to_path_buf)))
            })
            .unwrap();
        assert_eq!(saved.as_deref(), Some(steam.path()));
    }
}
