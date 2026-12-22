//! The live work behind the window: Steam status polling, update checks and
//! the toasts' lifetimes.

use super::{now_ms, RbxApp, Services};
use crate::{
    model::{
        state::{ErrorNotice, Modal, Notice, UpdateState},
        status::{ConnectionGrace, SteamStatus},
    },
    platform::window::is_minimized,
};
use futures::future::{select, Either};
use gpui::{AsyncApp, Context, Task};
use rbx_core::{app::AppService, update::UpdateCheck, Error, ErrorKind};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const POLL_INTERVAL: Duration = Duration::from_secs(3);
const STATUS_TIMEOUT: Duration = Duration::from_secs(8);
const BUSY_RETRY: Duration = Duration::from_secs(30);
const BUSY_RETRY_INTERVAL: Duration = Duration::from_millis(500);
const UPDATE_RECHECK: Duration = Duration::from_secs(6 * 60 * 60);
const ERROR_VISIBLE: Duration = Duration::from_secs(8);
const LOADED_VISIBLE: Duration = Duration::from_secs(5);

/// The live work that runs alongside the window; dropping it stops it.
#[derive(Default)]
pub struct Background {
    pub poll: Option<Task<()>>,
    pub reading: bool,
    pub updates: Option<Task<()>>,
    pub error_expiry: Option<Task<()>>,
    pub loaded_timeout: Option<Task<()>>,
    /// An update found at startup waits until no dialog or action is in its way.
    pub startup_update: bool,
    /// Bumped by every restart, so network results can tell a session changed.
    pub restart_generation: u64,
    /// Bumped by every action, so status readings that started earlier are dropped.
    pub status_generation: u64,
    pub grace: Option<ConnectionGrace>,
    /// Polls were skipped while the window was minimized.
    pub was_hidden: bool,
}

pub fn steam(cx: &AsyncApp) -> Arc<AppService> {
    cx.update(|cx| cx.global::<Services>().steam.clone())
}

/// Runs blocking backend work off the window's thread.
pub async fn blocking<T: Send + 'static>(cx: &AsyncApp, work: impl FnOnce() -> Result<T, Error> + Send + 'static) -> Result<T, Error> {
    cx.background_executor().spawn(async move { work() }).await
}

/// Reads Steam's status, retrying while a previous native check is still running.
pub async fn read_status(cx: &AsyncApp) -> Result<SteamStatus, Error> {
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
    /// Changes the app once `delay` has passed; dropping the task cancels it.
    pub fn after(&self, delay: Duration, cx: &mut Context<Self>, change: impl FnOnce(&mut Self, &mut Context<Self>) + 'static) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |app, cx| {
                change(app, cx);
                cx.notify();
            });
        })
    }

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
                        Err(error) => app.update_failed(&error, cx),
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
    pub fn refresh_status(&mut self, cx: &mut Context<Self>) {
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
    pub fn begin_reading(&mut self) -> Option<u64> {
        let hidden = is_minimized(self.hwnd);
        self.background.was_hidden |= hidden;
        if !self.state.running.is_idle() || hidden {
            return None;
        }
        self.background.reading = true;
        Some(self.background.status_generation)
    }

    pub fn finish_reading(&mut self, generation: u64, result: Result<SteamStatus, Error>, cx: &mut Context<Self>) {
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

    /// A startup update opens a dialog; a later one shows a toast with an Update button.
    pub fn update_checked(&mut self, available: Option<String>, startup: bool, cx: &mut Context<Self>) {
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

    pub fn show_startup_update_when_clear(&mut self, cx: &mut Context<Self>) {
        let clear = self.state.modal.is_none() && self.state.running.is_idle();
        if self.background.startup_update && clear {
            self.background.startup_update = false;
            if self.state.update.available.is_some() {
                self.open_modal(Modal::Update, cx);
            }
        }
    }

    /// Shows "Loaded" for a few seconds after a restart.
    pub fn show_loaded_briefly(&mut self, cx: &mut Context<Self>) {
        self.background.loaded_timeout = Some(self.after(LOADED_VISIBLE, cx, |app, _| app.state.restart_phase = None));
    }

    /// Shows an error toast, or clears it; a repeated message keeps its original timer.
    pub fn show_error(&mut self, error: Option<ErrorNotice>, cx: &mut Context<Self>) {
        if error == self.state.error {
            return;
        }
        self.state.error = error;
        let expires = self.state.error.is_some() && !self.state.test_view;
        self.background.error_expiry = expires.then(|| self.after(ERROR_VISIBLE, cx, |app, _| app.state.error = None));
        cx.notify();
    }

    pub fn set_update(&mut self, change: impl FnOnce(&mut UpdateState), cx: &mut Context<Self>) {
        change(&mut self.state.update);
        cx.notify();
    }
    /// Shows why an update check or install failed, where updates are shown.
    pub fn update_failed(&mut self, error: &Error, cx: &mut Context<Self>) {
        self.set_update(|update| update.error = Some(error.message().into()), cx);
    }
}
