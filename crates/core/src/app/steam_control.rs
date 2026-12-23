//! The Steam operations the app relies on, behind a trait so tests can stand in.

use crate::{
    steam::{
        launch_through_explorer, LoginChecker, OfflineSwitch, PauseFailure, SteamExecutable,
        SteamInstallation, SteamRestarter,
    },
    Error,
};
use std::{path::Path, sync::Arc};

/// The Steam operations the app relies on. [`LocalSteam`] performs them on
/// this computer; tests substitute a stand-in.
pub trait SteamControl: Send + Sync + 'static {
    /// Locates Steam, preferring a running client, then `saved`.
    fn inspect(&self, saved: Option<&Path>) -> Result<SteamInstallation, Error>;
    /// Whether Steam's user is logged on; `None` when the check fails.
    fn is_online(&self, steam: &SteamExecutable) -> Option<bool>;
    /// Takes Steam offline; resuming undoes either way it went offline.
    fn go_offline(&self, steam: &SteamExecutable) -> Result<(), PauseFailure>;
    fn go_online(&self, steam: &SteamExecutable) -> Result<(), Error>;
    /// Switches to Offline Mode so that the next Steam session starts offline,
    /// and returns whether it will. Fails when a running game prevents it.
    fn keep_offline_through_restart(&self, steam: &SteamExecutable) -> Result<bool, Error>;
    /// Whether Steam is saved in Offline Mode, so its next session starts offline.
    fn starts_offline(&self, steam: &SteamExecutable) -> bool;
    /// Restarts Steam; `on_loading_ui` runs once its window is loading.
    fn restart(
        &self,
        steam: SteamExecutable,
        force: bool,
        on_loading_ui: &mut dyn FnMut(),
    ) -> Result<(), Error>;
}

/// The Steam client on this computer.
#[derive(Default)]
pub struct LocalSteam {
    login: Arc<LoginChecker>,
}

impl LocalSteam {
    pub fn new() -> Self {
        Self::default()
    }

    fn offline_switch(&self, steam: &SteamExecutable) -> OfflineSwitch {
        OfflineSwitch::for_steam(steam, Arc::clone(&self.login))
    }
}

impl SteamControl for LocalSteam {
    fn inspect(&self, saved: Option<&Path>) -> Result<SteamInstallation, Error> {
        SteamInstallation::inspect(saved)
    }

    fn is_online(&self, steam: &SteamExecutable) -> Option<bool> {
        self.login.is_online(steam).ok()
    }

    fn go_offline(&self, steam: &SteamExecutable) -> Result<(), PauseFailure> {
        steam.enable_controls_on_every_start();
        self.offline_switch(steam).go_offline()
    }

    fn go_online(&self, steam: &SteamExecutable) -> Result<(), Error> {
        self.offline_switch(steam).go_online()
    }

    fn keep_offline_through_restart(&self, steam: &SteamExecutable) -> Result<bool, Error> {
        self.offline_switch(steam).keep_offline_through_restart()
    }

    fn starts_offline(&self, steam: &SteamExecutable) -> bool {
        self.offline_switch(steam).offline_mode_saved()
    }

    fn restart(
        &self,
        steam: SteamExecutable,
        force: bool,
        on_loading_ui: &mut dyn FnMut(),
    ) -> Result<(), Error> {
        steam.enable_controls_on_every_start();
        SteamRestarter::new(steam, launch_through_explorer).restart(force, on_loading_ui)
    }
}
