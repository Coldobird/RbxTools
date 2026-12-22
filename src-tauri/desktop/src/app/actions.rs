//! Every user action.
//!
//! Each action is checked against the running ones, then carried out on the
//! computer, or simulated in the UI test view.

use super::{
    live::{blocking, read_status, steam},
    now_ms, RbxApp,
};
use crate::{
    model::{
        running::Action,
        state::{ErrorNotice, Modal, RestartPhase, UpdateState},
        status::SteamStatus,
        testview::fixtures,
    },
    platform::file_dialog,
};
use gpui::{AsyncApp, Context, WeakEntity};
use rbx_core::{update::UpdateCheck, Error, ErrorKind};
use std::time::Duration;

/// Each step of a simulated action.
const STEP: Duration = Duration::from_millis(650);

impl RbxApp {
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
            let Some(path) = blocking(cx, move || Ok(file_dialog::locate_steam(owner))).await? else {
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
