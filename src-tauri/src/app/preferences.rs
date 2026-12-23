//! The user's saved settings.

use crate::{steam::SteamExecutable, Error};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preferences {
    steam_path: Option<PathBuf>,
    /// RBX Tools paused Steam's network and hasn't resumed it. Kept across
    /// runs, because Steam's Offline Mode is too.
    #[serde(default)]
    network_paused: bool,
}

/// The user's settings, saved as `settings.json` in the app's config folder.
pub struct PreferencesStore {
    file: PathBuf,
    current: Mutex<Preferences>,
}

impl PreferencesStore {
    /// Opens the settings in `folder`; missing or unreadable settings start empty.
    pub fn open(folder: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(folder)?;
        let file = folder.join("settings.json");
        let preferences = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Ok(Self {
            file,
            current: Mutex::new(preferences),
        })
    }

    pub fn network_paused(&self) -> bool {
        self.lock().is_ok_and(|preferences| preferences.network_paused)
    }

    pub fn set_network_paused(&self, paused: bool) -> Result<(), Error> {
        let mut preferences = self.lock()?;
        if preferences.network_paused == paused {
            return Ok(());
        }
        let next = Preferences { network_paused: paused, ..preferences.clone() };
        self.save(&mut preferences, next)
            .map_err(|e| format!("Could not save settings: {e}").into())
    }

    /// Runs `resolve` with the saved Steam location and saves the location it
    /// returns when that differs; finding none keeps the saved one. Holding the lock throughout keeps a slow
    /// detection from overwriting a location the user just chose.
    pub fn resolve_steam_path<T>(
        &self,
        resolve: impl FnOnce(Option<&Path>) -> Result<(Option<PathBuf>, T), Error>,
    ) -> Result<T, Error> {
        let mut preferences = self.lock()?;
        let (resolved, result) = resolve(preferences.steam_path.as_deref())?;
        if resolved.is_some() && resolved != preferences.steam_path {
            let next = Preferences { steam_path: resolved, ..preferences.clone() };
            self.save(&mut preferences, next)
                .map_err(|e| format!("Could not save detected Steam location: {e}"))?;
        }
        Ok(result)
    }

    /// Saves a Steam location the user chose.
    pub fn set_steam_path(&self, steam: &SteamExecutable) -> Result<(), Error> {
        let mut preferences = self.lock()?;
        let next = Preferences { steam_path: Some(steam.path().to_path_buf()), ..preferences.clone() };
        self.save(&mut preferences, next)
            .map_err(|e| format!("Could not save settings: {e}").into())
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Preferences>, Error> {
        self.current
            .lock()
            .map_err(|_| "Settings unavailable".into())
    }

    fn save(&self, preferences: &mut Preferences, next: Preferences) -> std::io::Result<()> {
        let temporary = self.file.with_extension("tmp");
        std::fs::write(&temporary, serde_json::to_vec_pretty(&next)?)?;
        std::fs::rename(&temporary, &self.file)?;
        *preferences = next;
        Ok(())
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

        // Its drive may be unplugged; finding no Steam doesn't forget it.
        reopened.resolve_steam_path(|_| Ok((None, ()))).unwrap();
        let saved = reopened.resolve_steam_path(|saved| Ok((None, saved.map(Path::to_path_buf)))).unwrap();
        assert_eq!(saved.as_deref(), Some(steam.path()));
    }

    #[test]
    fn a_pause_survives_reopening_and_keeps_the_location() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("settings.json"), br#"{"steamPath":"C:\\Steam\\steam.exe"}"#).unwrap();
        let store = PreferencesStore::open(folder.path()).unwrap();
        assert!(!store.network_paused());
        store.set_network_paused(true).unwrap();
        let reopened = PreferencesStore::open(folder.path()).unwrap();
        assert!(reopened.network_paused());
        let saved = reopened.resolve_steam_path(|saved| Ok((None, saved.map(Path::to_path_buf)))).unwrap();
        assert_eq!(saved, Some(PathBuf::from(r"C:\Steam\steam.exe")));
    }
}
