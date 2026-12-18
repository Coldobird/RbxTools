//! Every user action and the live work behind the window: Steam status
//! polling, update checks, and the toasts' lifetimes.
//!
//! Each action is checked against the running ones, then carried out on the
//! computer, or simulated in the UI test view.

use super::{RbxApp, Services};
use crate::{
    dialog,
    model::{
        fixtures,
        running::Action,
        state::{AppState, ErrorNotice, Modal, Notice, Page, RestartPhase, UpdateState},
        status::{ConnectionGrace, SteamStatus},
    },
};
use futures::future::{select, Either};
use gpui::{AsyncApp, Context, Task, WeakEntity};
use rbx_core::{
    app::AppService,
    update::UpdateCheck,
    Error, ErrorKind,
};
use std::{
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

const POLL_INTERVAL: Duration = Duration::from_secs(3);
const STATUS_TIMEOUT: Duration = Duration::from_secs(8);
const BUSY_RETRY: Duration = Duration::from_secs(30);
const BUSY_RETRY_INTERVAL: Duration = Duration::from_millis(500);
const UPDATE_RECHECK: Duration = Duration::from_secs(6 * 60 * 60);
const ERROR_VISIBLE: Duration = Duration::from_secs(8);
const LOADED_VISIBLE: Duration = Duration::from_secs(5);
/// Each step of a simulated action.
const STEP: Duration = Duration::from_millis(650);

/// Milliseconds on a monotonic clock, for the connection grace period.
pub fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// The live work that runs alongside the window; dropping it stops it.
#[derive(Default)]
pub struct Background {
    poll: Option<Task<()>>,
    reading: bool,
    updates: Option<Task<()>>,
    error_expiry: Option<Task<()>>,
    loaded_timeout: Option<Task<()>>,
    /// An update found at startup waits until no dialog or action is in its way.
    startup_update: bool,
    /// Bumped by every restart, so network results can tell a session changed.
    restart_generation: u64,
    /// Bumped by every action, so status readings that started earlier are dropped.
    status_generation: u64,
    grace: Option<ConnectionGrace>,
    /// Polls were skipped while the window was minimized.
    was_hidden: bool,
}

fn steam(cx: &AsyncApp) -> Arc<AppService> {
    cx.update(|cx| cx.global::<Services>().steam.clone())
}

/// Runs blocking backend work off the window's thread.
async fn blocking<T: Send + 'static>(cx: &AsyncApp, work: impl FnOnce() -> Result<T, Error> + Send + 'static) -> Result<T, Error> {
    cx.background_executor().spawn(async move { work() }).await
}

/// Reads Steam's status, retrying while a previous native check is still running.
async fn read_status(cx: &AsyncApp) -> Result<SteamStatus, Error> {
    let service = steam(cx);
    let deadline = Instant::now() + BUSY_RETRY;
    loop {
        let reading = {
            let service = service.clone();
            cx.background_executor().spawn(async move { service.status() })
        };
        let result = match select(reading, cx.background_executor().timer(STATUS_TIMEOUT)).await {
            Either::Left((result, _)) => result.map(|status| SteamStatus::from(&status)),
            Either::Right((_, reading)) => {
                // The native check keeps running; later reads report it busy.
                reading.detach();
                Err(format!("Steam status check timed out after {} seconds.", STATUS_TIMEOUT.as_secs()).into())
            }
        };
        match result {
            Err(error) if *error.kind() == ErrorKind::Busy && Instant::now() < deadline => {
                cx.background_executor().timer(BUSY_RETRY_INTERVAL).await;
            }
            result => return result,
        }
    }
}

impl RbxApp {
    // ── Lifecycle ────────────────────────────────────────────────────────

    /// Starts live status polling and update checks, outside the test view.
    pub fn start(&mut self, cx: &mut Context<Self>) {
        self.background = Background::default();
        if self.state.test_view {
            return;
        }
        self.background.grace = Some(ConnectionGrace::new(now_ms()));
        self.refresh_status(cx);
        self.background.updates = Some(cx.spawn(async move |this, cx| {
            let mut startup = true;
            loop {
                let result = blocking(cx, UpdateCheck::run).await;
                let Ok(()) = this.update(cx, |app, cx| {
                    match result {
                        Ok(check) => app.update_checked(check.update.map(|update| update.version), startup, cx),
                        Err(error) => app.set_update(|update| update.error = Some(error.message().into()), cx),
                    }
                }) else {
                    return;
                };
                startup = false;
                cx.background_executor().timer(UPDATE_RECHECK).await;
            }
        }));
    }

    /// The window came back from being minimized: time spent hidden never ages a retained reading.
    pub fn window_shown(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.background.was_hidden) || self.state.test_view {
            return;
        }
        if let Some(grace) = &mut self.background.grace {
            grace.reset(now_ms());
        }
        self.state.status.connection_stale = false;
        self.refresh_status(cx);
        cx.notify();
    }

    /// Reads now, then every few seconds, unless a read is already in flight.
    fn refresh_status(&mut self, cx: &mut Context<Self>) {
        if self.background.reading || self.background.grace.is_none() {
            return;
        }
        self.background.poll = Some(cx.spawn(async move |this, cx| loop {
            let Ok(Some(generation)) = this.update(cx, |app, _| app.begin_reading()) else {
                if this.upgrade().is_none() {
                    return;
                }
                cx.background_executor().timer(POLL_INTERVAL).await;
                continue;
            };
            let result = read_status(cx).await;
            let Ok(()) = this.update(cx, |app, cx| app.finish_reading(generation, result, cx)) else {
                return;
            };
            cx.background_executor().timer(POLL_INTERVAL).await;
        }));
    }

    /// Starts a reading when nothing is in its way, returning the generation it belongs to.
    fn begin_reading(&mut self) -> Option<u64> {
        let hidden = super::window_is_minimized(self.hwnd);
        self.background.was_hidden |= hidden;
        if !self.state.running.is_idle() || hidden {
            return None;
        }
        self.background.reading = true;
        Some(self.background.status_generation)
    }

    fn finish_reading(&mut self, generation: u64, result: Result<SteamStatus, Error>, cx: &mut Context<Self>) {
        self.background.reading = false;
        let before = self.state.clone();
        let current = generation == self.background.status_generation && self.state.running.is_idle();
        let Some(grace) = self.background.grace.as_mut().filter(|_| current) else {
            return;
        };
        let now = now_ms();
        match result {
            Ok(next) => {
                static FIRST_READING: std::sync::Once = std::sync::Once::new();
                FIRST_READING.call_once(|| rbx_core::timings::mark("app.status.ready"));
                let expired = grace.observe(Some(&next), now);
                self.state.status = self.state.status.merge_polled(&next, expired, now);
            }
            Err(error) => {
                let expired = grace.observe(None, now);
                let status = &self.state.status;
                if status.steam_running && !status.network_paused {
                    self.state.status = status.merge_polled(&SteamStatus { steam_online: None, ..status.clone() }, expired, now);
                }
                if expired {
                    self.show_error(Some(ErrorNotice { message: error.message().into(), offers_steam_restart: false }), cx);
                }
            }
        }
        self.state.loading = false;
        // Most readings change nothing; only a change repaints.
        if self.state != before {
            cx.notify();
        }
    }

    // ── Navigation ───────────────────────────────────────────────────────

    pub fn show_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.state.page = page;
        self.loadshare_shown(page == Page::LoadShare, cx);
        cx.notify();
    }

    pub fn open_modal(&mut self, modal: Modal, cx: &mut Context<Self>) {
        self.state.modal = Some(modal);
        if modal == Modal::Settings {
            self.load_loadshare(cx);
        }
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.state.modal = None;
        self.show_startup_update_when_clear(cx);
        cx.notify();
    }

    /// Backdrop click or Escape. A forced restart and a running install must be answered explicitly.
    pub fn dismiss_modal(&mut self, cx: &mut Context<Self>) {
        if self.can_dismiss_modal() {
            self.close_modal(cx);
        }
    }

    pub fn can_dismiss_modal(&self) -> bool {
        self.state.modal != Some(Modal::Force) && self.can_close_modal()
    }

    /// A running install keeps its dialog open.
    pub fn can_close_modal(&self) -> bool {
        !self.state.running.has(Action::InstallUpdate)
    }

    pub fn dismiss_error(&mut self, cx: &mut Context<Self>) {
        self.show_error(None, cx);
    }

    pub fn dismiss_notice(&mut self, cx: &mut Context<Self>) {
        self.state.notice = None;
        cx.notify();
    }

    /// Enters or leaves the UI test view, starting over in the new mode.
    pub fn toggle_test_view(&mut self, cx: &mut Context<Self>) {
        if !self.state.running.is_idle() {
            return;
        }
        self.state = AppState::initial(!self.state.test_view);
        self.loadshare.reset(!self.state.test_view);
        self.test_panel = super::testpanel::TestPanel::new(self.test_panel.shown);
        self.loadshare_shown(false, cx);
        self.start(cx);
        cx.notify();
    }

    // ── Actions ──────────────────────────────────────────────────────────

    pub fn restart_steam(&mut self, force: bool, cx: &mut Context<Self>) {
        if !self.state.running.can_start(Action::Restart) {
            return;
        }
        self.background.restart_generation += 1;
        self.background.loaded_timeout = None;
        self.state.modal = None;
        self.state.restart_phase = Some(RestartPhase::Restarting);
        let simulated = self.state.test_view;
        self.run(Action::Restart, cx, async move |this, cx| {
            if simulated {
                cx.background_executor().timer(STEP).await;
                this.update(cx, |app, _| app.loading_ui())?;
                cx.background_executor().timer(STEP).await;
                return Ok(this.update(cx, |app, _| {
                    let status = &mut app.state.status;
                    (status.steam_running, status.steam_online, status.connection_stale) = (true, Some(!status.network_paused), false);
                    // The test view keeps "Loaded" on screen for inspection.
                    app.state.restart_phase = Some(RestartPhase::Loaded);
                })?);
            }
            this.update(cx, |app, _| (app.state.status.steam_online, app.state.status.connection_stale) = (None, false))?;
            let (loading_ui, loaded_ui) = futures::channel::oneshot::channel();
            let progress = cx.spawn({
                let this = this.clone();
                async move |cx| {
                    if loaded_ui.await.is_ok() {
                        let _ = this.update(cx, |app, cx| {
                            app.loading_ui();
                            cx.notify();
                        });
                    }
                }
            });
            let service = steam(cx);
            let mut loading_ui = Some(loading_ui);
            let restarted = blocking(cx, move || {
                service.restart_steam(force, || {
                    if let Some(sender) = loading_ui.take() {
                        let _ = sender.send(());
                    }
                })
            })
            .await;
            drop(progress);
            restarted?;
            this.update(cx, |app, cx| {
                app.state.status.steam_running = true;
                app.state.restart_phase = Some(RestartPhase::Loaded);
                app.show_loaded_briefly(cx);
            })?;
            let next = read_status(cx).await?;
            this.update(cx, |app, _| app.state.status = app.state.status.merge_restart_result(&next))?;
            Ok(())
        });
    }

    /// Pauses Steam's network, or resumes it.
    pub fn toggle_network(&mut self, cx: &mut Context<Self>) {
        let pause = !self.state.status.network_paused;
        let generation = self.background.restart_generation;
        let resumed_at = (!pause).then(now_ms);
        let simulated = self.state.test_view;
        self.run(Action::Network, cx, async move |this, cx| {
            if simulated {
                cx.background_executor().timer(STEP).await;
                return Ok(this.update(cx, |app, _| {
                    let status = &mut app.state.status;
                    (status.network_paused, status.steam_online, status.connection_stale) = (pause, Some(!pause && status.steam_running), false);
                })?);
            }
            let service = steam(cx);
            let next = blocking(cx, move || service.set_network_paused(pause)).await?;
            this.update(cx, |app, _| {
                let restarted = app.state.running.has(Action::Restart) || generation != app.background.restart_generation;
                app.state.status = app.state.status.merge_network_result(&SteamStatus::from(&next), restarted, resumed_at);
            })?;
            Ok(())
        });
    }

    pub fn choose_steam_executable(&mut self, cx: &mut Context<Self>) {
        let simulated = self.state.test_view;
        let owner = self.hwnd;
        self.run(Action::Path, cx, async move |this, cx| {
            if simulated {
                cx.background_executor().timer(STEP).await;
                return Ok(this.update(cx, |app, _| app.state.status.steam_path = Some(fixtures::STEAM_PATH.into()))?);
            }
            let Some(path) = blocking(cx, move || Ok(dialog::locate_steam(owner))).await? else {
                return Ok(());
            };
            let service = steam(cx);
            let next = blocking(cx, move || service.set_steam_path(&path)).await?;
            this.update(cx, |app, _| app.state.status = SteamStatus::from(&next))?;
            Ok(())
        });
    }

    pub fn check_for_update(&mut self, cx: &mut Context<Self>) {
        let simulated = self.state.test_view;
        self.run(Action::CheckUpdate, cx, async move |this, cx| -> Result<(), ActionError> {
            if simulated {
                cx.background_executor().timer(STEP).await;
                return Ok(this.update(cx, |app, cx| {
                    app.set_update(|update| *update = UpdateState { available: Some(fixtures::UPDATE_VERSION.into()), ..UpdateState::default() }, cx)
                })?);
            }
            let found = blocking(cx, UpdateCheck::run).await;
            Ok(this.update(cx, |app, cx| match found {
                Ok(check) => {
                    let available = check.update.map(|update| update.version);
                    let feedback = available.is_none().then(|| "RBX Tools is up to date.".to_owned());
                    app.set_update(|update| *update = UpdateState { available, error: None, feedback }, cx);
                    Ok(())
                }
                Err(error) => {
                    app.set_update(|update| update.error = Some(error.message().into()), cx);
                    Err(error)
                }
            })??)
        });
    }

    pub fn install_update(&mut self, cx: &mut Context<Self>) {
        let simulated = self.state.test_view;
        self.run(Action::InstallUpdate, cx, async move |this, cx| -> Result<(), ActionError> {
            this.update(cx, |app, cx| app.set_update(|update| (update.error, update.feedback) = (None, None), cx))?;
            if simulated {
                cx.background_executor().timer(STEP).await;
                return Ok(this.update(cx, |app, cx| {
                    app.set_update(|update| update.feedback = Some("Preview update complete. No files were changed.".into()), cx);
                    if app.state.modal == Some(Modal::Update) {
                        app.close_modal(cx);
                    }
                })?);
            }
            let service = steam(cx);
            match blocking(cx, move || service.install_update()).await {
                // The update helper replaces this executable once the app exits.
                Ok(()) => {
                    cx.update(|cx| cx.quit());
                    Ok(())
                }
                Err(error) => {
                    this.update(cx, |app, cx| app.set_update(|update| update.error = Some(error.message().into()), cx))?;
                    Err(error.into())
                }
            }
        });
    }

    /// The Settings update button: installs a found update, or looks for one.
    pub fn update_from_settings(&mut self, cx: &mut Context<Self>) {
        if self.state.update.available.is_some() {
            self.install_update(cx);
        } else {
            self.check_for_update(cx);
        }
    }

    // ── Internals ────────────────────────────────────────────────────────

    /// Runs an action if the running ones allow it, and reports its failure.
    fn run(
        &mut self,
        action: Action,
        cx: &mut Context<Self>,
        work: impl AsyncFnOnce(WeakEntity<Self>, &mut AsyncApp) -> Result<(), ActionError> + 'static,
    ) {
        if !self.state.running.can_start(action) {
            return;
        }
        self.background.status_generation += 1;
        self.show_error(None, cx);
        self.state.running = self.state.running.with(action);
        self.state.notice = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = work(this.clone(), cx).await;
            let _ = this.update(cx, |app, cx| {
                if let Err(ActionError::Failed(error)) = result {
                    app.report_failure(action, error, cx);
                }
                app.state.running = app.state.running.without(action);
                app.show_startup_update_when_clear(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn report_failure(&mut self, action: Action, error: Error, cx: &mut Context<Self>) {
        if action == Action::Restart {
            self.state.restart_phase = None;
        }
        if *error.kind() == ErrorKind::SteamStillRunning {
            self.state.modal = Some(Modal::Force);
            return;
        }
        // Update errors appear in Settings or the update dialog instead of a toast.
        let shown_elsewhere = action == Action::CheckUpdate || (action == Action::InstallUpdate && self.state.modal.is_some());
        if !shown_elsewhere {
            let offers_steam_restart = *error.kind() == ErrorKind::NeedsSteamRestart;
            self.show_error(Some(ErrorNotice { message: error.message().into(), offers_steam_restart }), cx);
        }
    }

    /// Steam is up and its window is loading.
    fn loading_ui(&mut self) {
        if self.state.restart_phase == Some(RestartPhase::Restarting) {
            self.state.restart_phase = Some(RestartPhase::LoadingUi);
        }
    }

    /// Shows "Loaded" for a few seconds after a restart.
    fn show_loaded_briefly(&mut self, cx: &mut Context<Self>) {
        self.background.loaded_timeout = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LOADED_VISIBLE).await;
            let _ = this.update(cx, |app, cx| {
                app.state.restart_phase = None;
                cx.notify();
            });
        }));
    }

    /// A startup update opens a dialog; a later one shows a toast with an Update button.
    fn update_checked(&mut self, available: Option<String>, startup: bool, cx: &mut Context<Self>) {
        if let Some(version) = available.as_ref().filter(|_| !startup && self.state.running.is_idle()) {
            self.state.notice = Some(Notice { message: format!("RBX Tools v{version} is available."), offers_update: true });
        }
        let found = available.is_some();
        self.state.update = UpdateState { available, ..UpdateState::default() };
        if found && startup {
            self.background.startup_update = true;
            self.show_startup_update_when_clear(cx);
        }
        cx.notify();
    }

    fn show_startup_update_when_clear(&mut self, cx: &mut Context<Self>) {
        let clear = self.state.modal.is_none() && self.state.running.is_idle();
        if self.background.startup_update && clear {
            self.background.startup_update = false;
            if self.state.update.available.is_some() {
                self.open_modal(Modal::Update, cx);
            }
        }
    }

    /// Shows an error toast, or clears it; a repeated message keeps its original timer.
    fn show_error(&mut self, error: Option<ErrorNotice>, cx: &mut Context<Self>) {
        if error == self.state.error {
            return;
        }
        self.background.error_expiry = None;
        let expires = error.is_some() && !self.state.test_view;
        self.state.error = error;
        if expires {
            self.background.error_expiry = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(ERROR_VISIBLE).await;
                let _ = this.update(cx, |app, cx| {
                    app.state.error = None;
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }

    fn set_update(&mut self, change: impl FnOnce(&mut UpdateState), cx: &mut Context<Self>) {
        change(&mut self.state.update);
        cx.notify();
    }
}

/// Why an action stopped early: the backend failed, or the window went away.
pub enum ActionError {
    Failed(Error),
    WindowClosed,
}

impl From<Error> for ActionError {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

impl From<anyhow::Error> for ActionError {
    fn from(_: anyhow::Error) -> Self {
        Self::WindowClosed
    }
}
