//! The app's operations on Steam and its updates.

use super::{
    preferences::PreferencesStore,
    steam_control::{LocalSteam, SteamControl},
};
use crate::{
    busy_flag::BusyFlag,
    poll::poll_until,
    steam::{PauseFailure, SteamExecutable, SteamInstallation},
    update::Installer,
    Error,
};
use serde::Serialize;
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex, MutexGuard,
    },
    time::Duration,
};

/// How long closing the app waits for a Steam it just closed to be started
/// again: a little over the time a restart allows for both.
const RELAUNCH_DEADLINE: Duration = Duration::from_secs(55);

/// How long closing the app keeps trying a Steam that's still starting, whose
/// controls come up some seconds after the client.
const CONTROLS_DEADLINE: Duration = Duration::from_secs(30);

const NO_STEAM: &str = "Locate steam.exe first.";

/// What the interface shows about Steam.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    steam_path: Option<String>,
    steam_running: bool,
    /// `None` when the login check failed.
    steam_online: Option<bool>,
    /// RBX Tools has paused Steam's network by taking it offline.
    network_paused: bool,
}

/// The app's operations on Steam and its updates, with the state they share:
/// settings, whether the network is paused, and which long actions run.
pub struct AppService<S: SteamControl = LocalSteam> {
    steam: S,
    preferences: PreferencesStore,
    /// The lock also serializes pause and resume, so overlapping clicks run
    /// one at a time.
    network_paused: Mutex<bool>,
    /// Counts the pauses and resumes, to tell when a login check is outdated.
    pause_changes: AtomicU64,
    status_check: BusyFlag,
    restart: BusyFlag,
    /// A restart closed Steam, or is about to, and hasn't started it again.
    steam_is_down: AtomicBool,
    update: BusyFlag,
}

impl<S: SteamControl> AppService<S> {
    pub fn new(steam: S, preferences: PreferencesStore) -> Self {
        Self {
            steam,
            // A pause outlives a crash, or a Steam that was closed when the app was.
            network_paused: Mutex::new(preferences.network_paused()),
            pause_changes: AtomicU64::new(0),
            preferences,
            status_check: BusyFlag::new(),
            restart: BusyFlag::new(),
            steam_is_down: AtomicBool::new(false),
            update: BusyFlag::new(),
        }
    }

    /// Reads Steam's status, refusing to overlap a check that is still running.
    pub fn status(&self) -> Result<Status, Error> {
        let _checking = self
            .status_check
            .try_acquire()
            .ok_or_else(|| Error::busy("Steam status check is still pending."))?;
        self.read_status()
    }

    /// Saves a Steam location the user chose.
    pub fn set_steam_path(&self, path: &Path) -> Result<Status, Error> {
        let paused = self.lock_between_restarts()?;
        // Without a Steam to bring back, its location has to come first.
        if *paused && self.inspect_steam()?.executable().is_some() {
            return Err("Bring Steam back online before changing the Steam location.".into());
        }
        self.preferences
            .set_steam_path(&SteamExecutable::new(path)?)?;
        drop(paused);
        self.read_status()
    }

    /// Pauses Steam's network by taking Steam offline, or resumes it.
    pub fn set_network_paused(&self, pause: bool) -> Result<Status, Error> {
        let mut paused = self.lock_between_restarts()?;
        let installation = self.inspect_steam()?;
        let running = installation.is_running();
        let steam = installation.into_executable().ok_or(NO_STEAM)?;
        if pause && !*paused {
            let result = self.steam.go_offline(&steam);
            // A failed pause that couldn't be undone still needs restoring.
            if result.as_ref().map_or_else(|failure| failure.is_stuck, |()| true) {
                self.record_pause(&mut paused, true);
            }
            result.map_err(|failure| failure.error)?;
        } else if !pause {
            if running {
                // Also brings back a Steam that was left offline before RBX Tools started.
                self.steam.go_online(&steam)?;
            } else if self.steam.starts_offline(&steam) {
                return Err("Steam is closed in Offline Mode. Start Steam, then restore the connection.".into());
            }
            self.record_pause(&mut paused, false);
        }
        drop(paused);
        self.read_status()
    }

    /// Restarts Steam. While the network is paused, Steam restarts in Offline
    /// Mode: a fresh session that never contacts Steam's servers, so
    /// family-shared games in use can launch. A Steam that couldn't be told so,
    /// because it hangs or isn't running, is taken offline once it's up.
    pub fn restart_steam(&self, force: bool, mut on_loading_ui: impl FnMut()) -> Result<(), Error> {
        let _restarting = self
            .restart
            .try_acquire()
            .ok_or("Steam is already restarting.")?;
        let installation = self.inspect_steam()?;
        let running = installation.is_running();
        let steam = installation.into_executable().ok_or(NO_STEAM)?;
        let paused = *self.lock_network_paused()?;
        let starts_offline = if !paused {
            true // Nothing to keep.
        } else if running {
            match self.steam.keep_offline_through_restart(&steam) {
                Err(_) if force => false,
                kept => kept?,
            }
        } else {
            self.steam.starts_offline(&steam)
        };
        self.steam_is_down.store(true, Ordering::SeqCst);
        let restarted = self.steam.restart(steam.clone(), force, &mut || {
            self.steam_is_down.store(false, Ordering::SeqCst);
            on_loading_ui();
        });
        self.steam_is_down.store(false, Ordering::SeqCst);
        restarted?;
        if !starts_offline {
            let mut paused = self.lock_network_paused()?;
            if !*paused {
                return Ok(()); // The app is closing, and hands Steam back online.
            }
            let result = self.steam.go_offline(&steam);
            let still_paused = result.as_ref().map_or_else(|failure| failure.is_stuck, |()| true);
            self.record_pause(&mut paused, still_paused);
            if let Err(PauseFailure { error, .. }) = result {
                return Err(format!("Steam restarted online, because it couldn't be paused again: {error}").into());
            }
        }
        Ok(())
    }

    /// Downloads and stages the newer release; the app must exit afterwards
    /// so the update helper can replace it.
    pub fn install_update(&self) -> Result<(), Error> {
        let _updating = self
            .update
            .try_acquire()
            .ok_or("An update is already being installed.")?;
        if self.restart.is_set() {
            return Err("Wait for the current Steam action to finish before updating.".into());
        }
        Installer::new()?.install()
    }

    /// Hands Steam back running and in its normal online state when the app
    /// closes. A Steam that can't be reached now stays recorded as paused, so
    /// the app offers to restore it next time.
    pub fn hand_back_steam(&self) {
        let is_starting = self.restart.is_set();
        poll_until(RELAUNCH_DEADLINE, Duration::from_millis(50), || !self.steam_is_down.load(Ordering::SeqCst));
        let Ok(mut paused) = self.network_paused.lock() else { return };
        if !std::mem::take(&mut *paused) {
            return;
        }
        let Ok(installation) = self.inspect_steam() else { return };
        let running = installation.is_running();
        let Some(steam) = installation.into_executable() else { return };
        let resumed = if running {
            let patience = if is_starting { CONTROLS_DEADLINE } else { Duration::ZERO };
            poll_until(patience, Duration::from_millis(500), || self.steam.go_online(&steam).is_ok())
        } else {
            !self.steam.starts_offline(&steam)
        };
        if resumed {
            self.record_pause(&mut paused, false);
        }
    }

    fn read_status(&self) -> Result<Status, Error> {
        let installation = self.inspect_steam()?;
        let steam = installation.executable();
        let changes = self.pause_changes.load(Ordering::SeqCst);
        // Stopped clients are offline without asking Steam. Asked without the
        // lock: a slow check must not hold up a pause.
        let online = match steam {
            Some(steam) if installation.is_running() => self.steam.is_online(steam),
            _ => Some(false),
        };
        let mut paused = self.lock_network_paused()?;
        // Steam can come back by itself, such as through its own menu. An
        // answer from before a pause can't end it.
        let is_current = changes == self.pause_changes.load(Ordering::SeqCst) && !self.restart.is_set();
        if *paused && online == Some(true) && is_current {
            self.record_pause(&mut paused, false);
        }
        let paused = *paused;
        let steam_online = if paused { Some(false) } else { online };
        Ok(Status {
            steam_path: steam.map(|steam| steam.path().to_string_lossy().into_owned()),
            steam_running: installation.is_running(),
            steam_online,
            network_paused: paused,
        })
    }

    /// Remembers whether Steam is paused, for the next run too. The pause
    /// itself already happened, so failing to save it isn't an error.
    fn record_pause(&self, paused: &mut bool, now: bool) {
        *paused = now;
        self.pause_changes.fetch_add(1, Ordering::SeqCst);
        let _ = self.preferences.set_network_paused(now);
    }

    /// Finds Steam, remembering where. A location already saved changes only
    /// for a Steam that runs elsewhere, not while its drive is missing.
    fn inspect_steam(&self) -> Result<SteamInstallation, Error> {
        self.preferences.resolve_steam_path(|saved| {
            let installation = self.steam.inspect(saved)?;
            let found = installation
                .executable()
                .filter(|_| installation.is_running() || saved.is_none())
                .map(|steam| steam.path().to_path_buf());
            Ok((found, installation))
        })
    }

    fn lock_network_paused(&self) -> Result<MutexGuard<'_, bool>, Error> {
        self.network_paused
            .lock()
            .map_err(|_| "Pause state unavailable".into())
    }

    /// Locks the pause for a change, unless Steam is restarting. Checked again
    /// under the lock: a restart that began meanwhile already read the pause.
    fn lock_between_restarts(&self) -> Result<MutexGuard<'_, bool>, Error> {
        self.refuse_during_restart()?;
        let paused = self.lock_network_paused()?;
        self.refuse_during_restart()?;
        Ok(paused)
    }

    fn refuse_during_restart(&self) -> Result<(), Error> {
        if self.restart.is_set() {
            return Err("Wait for Steam to finish restarting.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// A stand-in Steam that records what the app asked of it.
    struct FakeSteam {
        executable: SteamExecutable,
        /// Whether it can be found; its drive may be unplugged.
        found: AtomicBool,
        running: AtomicBool,
        online: AtomicBool,
        /// Whether its controls answer; a hung Steam's don't.
        answers: AtomicBool,
        /// Its controls go away while pausing, with the network already cut.
        gets_stuck: AtomicBool,
        game_running: AtomicBool,
        offline_mode_saved: AtomicBool,
        calls: Mutex<Vec<&'static str>>,
        /// Called during a restart, while the UI loads.
        during_restart: Mutex<Option<Box<dyn FnMut() + Send>>>,
    }

    impl FakeSteam {
        fn calls(&self) -> Vec<&'static str> {
            self.calls.lock().unwrap().clone()
        }

        fn record(&self, call: &'static str) {
            self.calls.lock().unwrap().push(call);
        }

        /// Steam exits, ending a simulated network loss but not Offline Mode.
        fn exit(&self) {
            self.running.store(false, Ordering::SeqCst);
            self.online.store(false, Ordering::SeqCst);
        }

        fn is_offline_mode_saved(&self) -> bool {
            self.offline_mode_saved.load(Ordering::SeqCst)
        }

        fn ask(&self) -> Result<(), Error> {
            if self.running.load(Ordering::SeqCst) && self.answers.load(Ordering::SeqCst) {
                Ok(())
            } else {
                Err("no controls".into())
            }
        }
    }

    impl SteamControl for Arc<FakeSteam> {
        fn inspect(&self, _: Option<&Path>) -> Result<SteamInstallation, Error> {
            Ok(SteamInstallation::new(
                self.found.load(Ordering::SeqCst).then(|| self.executable.clone()),
                self.running.load(Ordering::SeqCst),
            ))
        }

        fn is_online(&self, _: &SteamExecutable) -> Option<bool> {
            self.record("login check");
            Some(self.online.load(Ordering::SeqCst))
        }

        fn go_offline(&self, _: &SteamExecutable) -> Result<(), PauseFailure> {
            self.record("offline");
            self.ask().map_err(|error| PauseFailure { error, is_stuck: false })?;
            self.online.store(false, Ordering::SeqCst);
            if self.gets_stuck.load(Ordering::SeqCst) {
                return Err(PauseFailure { error: "lost controls".into(), is_stuck: true });
            }
            if !self.game_running.load(Ordering::SeqCst) {
                self.offline_mode_saved.store(true, Ordering::SeqCst);
            }
            Ok(())
        }

        fn go_online(&self, _: &SteamExecutable) -> Result<(), Error> {
            self.record("online");
            self.ask()?;
            self.online.store(true, Ordering::SeqCst);
            self.offline_mode_saved.store(false, Ordering::SeqCst);
            Ok(())
        }

        fn keep_offline_through_restart(&self, _: &SteamExecutable) -> Result<bool, Error> {
            self.record("keep offline");
            if self.ask().is_err() {
                return Ok(self.is_offline_mode_saved());
            }
            if self.game_running.load(Ordering::SeqCst) {
                return Err("Close the running game".into());
            }
            self.offline_mode_saved.store(true, Ordering::SeqCst);
            Ok(true)
        }

        fn starts_offline(&self, _: &SteamExecutable) -> bool {
            self.is_offline_mode_saved()
        }

        fn restart(
            &self,
            _: SteamExecutable,
            _: bool,
            on_loading_ui: &mut dyn FnMut(),
        ) -> Result<(), Error> {
            self.record("restart");
            if let Some(during) = self.during_restart.lock().unwrap().as_mut() {
                during();
            }
            self.running.store(true, Ordering::SeqCst);
            self.answers.store(true, Ordering::SeqCst);
            self.game_running.store(false, Ordering::SeqCst);
            self.online.store(!self.is_offline_mode_saved(), Ordering::SeqCst);
            on_loading_ui();
            Ok(())
        }
    }

    /// An app service over a fake Steam and settings in a temporary folder.
    struct Fixture {
        folder: tempfile::TempDir,
        steam: Arc<FakeSteam>,
        service: Arc<AppService<Arc<FakeSteam>>>,
    }

    impl Fixture {
        fn new(running: bool) -> Self {
            let folder = tempfile::tempdir().unwrap();
            let path = folder.path().join("steam.exe");
            std::fs::write(&path, b"").unwrap();
            let steam = Arc::new(FakeSteam {
                executable: SteamExecutable::new(&path).unwrap(),
                found: AtomicBool::new(true),
                running: AtomicBool::new(running),
                online: AtomicBool::new(running),
                answers: AtomicBool::new(true),
                gets_stuck: AtomicBool::new(false),
                game_running: AtomicBool::new(false),
                offline_mode_saved: AtomicBool::new(false),
                calls: Mutex::new(Vec::new()),
                during_restart: Mutex::new(None),
            });
            let service = Self::start(&folder, &steam);
            Self {
                folder,
                steam,
                service,
            }
        }

        fn start(folder: &tempfile::TempDir, steam: &Arc<FakeSteam>) -> Arc<AppService<Arc<FakeSteam>>> {
            let preferences = PreferencesStore::open(&folder.path().join("config")).unwrap();
            Arc::new(AppService::new(Arc::clone(steam), preferences))
        }

        /// The app starts again, after a crash or a normal exit.
        fn reopen_app(&mut self) {
            self.service = Self::start(&self.folder, &self.steam);
        }

        /// Pauses Steam while a game runs, which only simulates a network loss.
        fn paused_during_a_game() -> Self {
            let fixture = Self::new(true);
            fixture.steam.game_running.store(true, Ordering::SeqCst);
            fixture.service.set_network_paused(true).unwrap();
            fixture
        }

        /// Whether the app says Steam is paused, and online.
        fn shown(&self) -> (bool, Option<bool>) {
            let status = self.service.status().unwrap();
            (status.network_paused, status.steam_online)
        }
    }

    #[test]
    fn stopped_and_paused_clients_are_offline() {
        let stopped = Fixture::new(false);
        assert_eq!(stopped.service.status().unwrap().steam_online, Some(false));
        assert!(stopped.steam.calls().is_empty());

        let paused = Fixture::new(true);
        let status = paused.service.set_network_paused(true).unwrap();
        assert_eq!(
            (status.network_paused, status.steam_online),
            (true, Some(false))
        );
    }

    #[test]
    fn a_paused_steam_that_comes_back_online_is_shown_online() {
        let mut fixture = Fixture::new(true);
        fixture.service.set_network_paused(true).unwrap();
        fixture.steam.online.store(true, Ordering::SeqCst);
        assert_eq!(fixture.shown(), (false, Some(true)));
        fixture.reopen_app();
        assert_eq!(fixture.shown(), (false, Some(true)));
    }

    #[test]
    fn a_paused_steam_that_exits_can_be_started_offline_and_restored() {
        let fixture = Fixture::new(true);
        fixture.service.set_network_paused(true).unwrap();
        fixture.steam.exit();
        let error = fixture.service.set_network_paused(false).unwrap_err();
        assert!(error.message().contains("Start Steam"), "{error}");

        fixture.service.restart_steam(false, || {}).unwrap();
        assert_eq!(fixture.shown(), (true, Some(false)));
        fixture.service.set_network_paused(false).unwrap();
        assert_eq!(fixture.shown(), (false, Some(true)));
    }

    #[test]
    fn a_pause_that_ended_with_steam_can_be_restored_or_taken_up_again() {
        let restored = Fixture::paused_during_a_game();
        restored.steam.exit();
        restored.service.set_network_paused(false).unwrap();
        assert_eq!(restored.shown(), (false, Some(false)));

        let started = Fixture::paused_during_a_game();
        started.steam.exit();
        started.service.restart_steam(false, || {}).unwrap();
        assert_eq!(started.shown(), (true, Some(false)));
    }

    #[test]
    fn a_hung_paused_steam_can_be_forced_to_restart() {
        let fixture = Fixture::paused_during_a_game();
        assert!(fixture.service.restart_steam(false, || {}).is_err(), "a game is running");
        fixture.steam.answers.store(false, Ordering::SeqCst);
        fixture.service.restart_steam(true, || {}).unwrap();
        assert_eq!(fixture.shown(), (true, Some(false)));
    }

    #[test]
    fn a_pause_left_by_a_crash_or_a_closed_steam_can_still_be_restored() {
        let mut crashed = Fixture::new(true);
        crashed.service.set_network_paused(true).unwrap();
        crashed.reopen_app();
        assert_eq!(crashed.shown(), (true, Some(false)));
        crashed.service.set_network_paused(false).unwrap();
        assert_eq!(crashed.shown(), (false, Some(true)));

        let mut closed = Fixture::new(true);
        closed.service.set_network_paused(true).unwrap();
        closed.steam.exit();
        closed.service.hand_back_steam();
        closed.reopen_app();
        assert_eq!(closed.shown(), (true, Some(false)));
    }

    #[test]
    fn closing_the_app_during_a_restart_waits_for_steam_to_start() {
        let fixture = Fixture::new(true);
        let (closing, closed) = std::sync::mpsc::channel();
        *fixture.steam.during_restart.lock().unwrap() = Some(Box::new(move || {
            closing.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(200));
        }));
        let service = Arc::clone(&fixture.service);
        let restart = std::thread::spawn(move || service.restart_steam(false, || {}));
        closed.recv().unwrap();
        fixture.steam.exit();
        fixture.service.hand_back_steam();
        assert!(fixture.steam.running.load(Ordering::SeqCst));
        restart.join().unwrap().unwrap();
    }

    #[test]
    fn a_running_client_is_checked_for_login() {
        let fixture = Fixture::new(true);
        assert_eq!(fixture.service.status().unwrap().steam_online, Some(true));
        assert_eq!(fixture.steam.calls(), ["login check"]);
    }

    #[test]
    fn the_steam_location_cannot_change_while_paused() {
        let fixture = Fixture::new(true);
        fixture.service.set_network_paused(true).unwrap();
        let error = fixture
            .service
            .set_steam_path(fixture.steam.executable.path())
            .unwrap_err();
        assert!(
            error.message().contains("Bring Steam back online"),
            "{error}"
        );

        // A Steam that's gone can't come back online; choosing where it is can help.
        fixture.steam.exit();
        fixture.steam.found.store(false, Ordering::SeqCst);
        assert!(fixture.service.set_network_paused(false).is_err());
        fixture.service.set_steam_path(fixture.steam.executable.path()).unwrap();
    }

    #[test]
    fn a_failed_pause_that_stuck_is_offered_for_restoring() {
        let fixture = Fixture::new(true);
        fixture.steam.answers.store(false, Ordering::SeqCst);
        assert!(fixture.service.set_network_paused(true).is_err());
        assert!(!fixture.shown().0);

        // Nor does it take over an Offline Mode the user chose.
        fixture.steam.offline_mode_saved.store(true, Ordering::SeqCst);
        assert!(fixture.service.set_network_paused(true).is_err());
        assert!(!fixture.shown().0);

        fixture.steam.answers.store(true, Ordering::SeqCst);
        fixture.steam.gets_stuck.store(true, Ordering::SeqCst);
        assert!(fixture.service.set_network_paused(true).is_err());
        assert_eq!(fixture.shown(), (true, Some(false)));
    }

    #[test]
    fn closing_the_app_while_steam_loads_leaves_it_online() {
        let fixture = Fixture::paused_during_a_game();
        fixture.steam.exit();
        let (service, steam) = (Arc::clone(&fixture.service), Arc::clone(&fixture.steam));
        fixture
            .service
            .restart_steam(false, || {
                // Its controls come up a little after the client.
                steam.answers.store(false, Ordering::SeqCst);
                let steam = Arc::clone(&steam);
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(300));
                    steam.answers.store(true, Ordering::SeqCst);
                });
                service.hand_back_steam();
            })
            .unwrap();
        assert!(fixture.steam.online.load(Ordering::SeqCst));
        assert!(!fixture.steam.is_offline_mode_saved());
    }

    #[test]
    fn a_paused_steam_restarts_offline_and_stays_paused() {
        let fixture = Fixture::new(true);
        fixture.service.set_network_paused(true).unwrap();
        let mut loading = false;
        fixture
            .service
            .restart_steam(false, || loading = true)
            .unwrap();
        assert!(loading);
        assert_eq!(
            fixture.steam.calls(),
            ["offline", "login check", "keep offline", "restart"]
        );
        assert!(fixture.service.status().unwrap().network_paused);
    }

    #[test]
    fn network_changes_wait_for_a_restart_to_finish() {
        let fixture = Fixture::new(true);
        let service = Arc::clone(&fixture.service);
        let attempt: Arc<Mutex<Option<Error>>> = Arc::default();
        let seen = Arc::clone(&attempt);
        *fixture.steam.during_restart.lock().unwrap() = Some(Box::new(move || {
            *seen.lock().unwrap() = service.set_network_paused(true).err()
        }));
        fixture.service.restart_steam(false, || {}).unwrap();
        let error = attempt
            .lock()
            .unwrap()
            .take()
            .expect("pausing during a restart must fail");
        assert!(
            error
                .message()
                .contains("Wait for Steam to finish restarting"),
            "{error}"
        );
    }

    #[test]
    fn closing_the_app_resumes_a_paused_network() {
        let fixture = Fixture::new(true);
        fixture.service.set_network_paused(true).unwrap();
        fixture.service.hand_back_steam();
        fixture.service.hand_back_steam();
        assert_eq!(fixture.steam.calls(), ["offline", "login check", "online"]);
    }
}
