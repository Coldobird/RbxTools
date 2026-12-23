//! What each part of the window shows for an [`AppState`]: status lines,
//! icons, button labels, and which controls are available.

use super::{
    running::Action,
    state::{AppState, RestartPhase},
};

/// Which pixel icon a status line shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusIcon {
    Restarting,
    Connecting,
    Running,
    Offline,
    Connected,
    Unknown,
}

const NO_STEAM: &str = "Steam location needed";
const NOT_RUNNING: &str = "Steam is not running";

impl AppState {
    /// Any action is running.
    pub fn is_busy(&self) -> bool {
        !self.running.is_idle()
    }

    // ── Steamy Friends: restart ──────────────────────────────────────────

    pub fn is_restart_running(&self) -> bool {
        self.running.has(Action::Restart)
    }

    pub fn is_changing_network(&self) -> bool {
        self.running.has(Action::Network)
    }

    pub fn has_steam_path(&self) -> bool {
        self.status.steam_path.is_some()
    }

    pub fn restart_label(&self) -> Option<&'static str> {
        match self.restart_phase? {
            RestartPhase::Restarting => Some("Restarting…"),
            RestartPhase::LoadingUi => Some("Loading UI…"),
            RestartPhase::Loaded => self.status.steam_running.then_some("Loaded"),
        }
    }

    pub fn restart_icon(&self) -> Option<StatusIcon> {
        match self.restart_phase? {
            RestartPhase::Restarting => Some(StatusIcon::Restarting),
            RestartPhase::LoadingUi => Some(StatusIcon::Connecting),
            RestartPhase::Loaded => self.status.steam_running.then_some(StatusIcon::Running),
        }
    }

    pub fn restart_status_text(&self) -> &'static str {
        if self.loading {
            "Checking Steam…"
        } else if let Some(label) = self.restart_label() {
            label
        } else if self.status.steam_running {
            "Steam is running"
        } else if self.has_steam_path() {
            NOT_RUNNING
        } else {
            NO_STEAM
        }
    }

    pub fn restart_button_label(&self) -> Option<&'static str> {
        if self.is_restart_running() {
            self.restart_label()
        } else if self.status.steam_running {
            Some("Restart Steam")
        } else {
            Some("Start Steam")
        }
    }

    pub fn can_restart(&self) -> bool {
        !self.is_restart_running() && self.steam_controls_available()
    }

    // ── Steamy Friends: network ──────────────────────────────────────────

    pub fn network_label(&self) -> &'static str {
        if self.is_changing_network() && self.status.network_paused {
            "Restoring connection…"
        } else if self.loading {
            "Connecting…"
        } else {
            self.connection_label()
        }
    }

    pub fn network_icon(&self) -> Option<StatusIcon> {
        let status = &self.status;
        if (self.is_changing_network() && status.network_paused) || status.is_restoring() || self.loading {
            Some(StatusIcon::Connecting)
        } else if status.network_paused {
            Some(StatusIcon::Offline)
        } else if status.steam_running && status.steam_online.is_none() {
            Some(StatusIcon::Unknown)
        } else if status.steam_online == Some(true) {
            Some(StatusIcon::Connected)
        } else if status.steam_running && status.steam_online == Some(false) {
            Some(StatusIcon::Offline)
        } else {
            None
        }
    }

    pub fn network_heading(&self) -> &'static str {
        if self.status.network_paused { "Network paused" } else { "Stop network" }
    }

    pub fn network_button_label(&self) -> &'static str {
        if self.is_changing_network() && self.status.network_paused {
            "Restoring and reconnecting…"
        } else if self.status.network_paused {
            "Restore and reconnect"
        } else {
            "Stop network"
        }
    }

    pub fn can_toggle_network(&self) -> bool {
        !self.is_changing_network() && !self.is_restart_running() && self.steam_controls_available()
    }

    // ── Tool summary (sidebar) ───────────────────────────────────────────

    pub fn tool_icon(&self) -> Option<StatusIcon> {
        if self.is_restart_phase_active() { self.restart_icon() } else { self.network_icon().or(self.restart_icon()) }
    }

    pub fn tool_label(&self) -> &'static str {
        if self.error.is_some() {
            "Needs attention"
        } else if self.is_restart_phase_active() {
            self.restart_label().unwrap_or_default()
        } else if !self.running.is_idle() || self.loading {
            if self.running.oldest() == Some(Action::Network) { "Changing network state" } else { "Checking Steam" }
        } else if self.status.network_paused {
            "Steam network paused"
        } else {
            self.connection_label()
        }
    }

    // ── Updates (Settings row, update dialog, update toast) ──────────────

    pub fn is_installing(&self) -> bool {
        self.running.has(Action::InstallUpdate)
    }

    /// An update can be installed now: one is available and nothing else runs.
    pub fn can_install(&self) -> bool {
        self.update.available.is_some() && !self.is_busy()
    }

    pub fn update_settings_title(&self) -> String {
        match &self.update.available {
            Some(version) => format!("Update v{version} ready"),
            None => "Updates".into(),
        }
    }

    pub fn update_settings_description(&self) -> &str {
        let fallback = if self.update.available.is_some() {
            "Download from GitHub and restart to finish updating."
        } else {
            "Checks GitHub automatically when you open the app."
        };
        self.update.error.as_deref().or(self.update.feedback.as_deref()).unwrap_or(fallback)
    }

    pub fn update_settings_button_label(&self) -> &'static str {
        if self.is_installing() {
            "Downloading…"
        } else if self.running.has(Action::CheckUpdate) {
            "Checking…"
        } else if self.update.available.is_some() {
            "Update"
        } else {
            "Check for updates"
        }
    }

    pub fn install_button_label(&self) -> &'static str {
        if self.is_installing() { "Downloading…" } else { "Update" }
    }

    // ── Toasts and Settings ──────────────────────────────────────────────

    pub fn shows_update_button(&self) -> bool {
        self.notice.as_ref().is_some_and(|notice| notice.offers_update) && self.update.available.is_some()
    }

    pub fn steam_path_label(&self) -> &str {
        self.status.steam_path.as_deref().unwrap_or("Not detected yet")
    }

    /// The version, plus the edition outside the test view.
    pub fn settings_footnote(&self) -> String {
        let version = format!("RBX Tools v{}", env!("CARGO_PKG_VERSION"));
        if self.test_view { version } else { format!("{version} · Windows desktop edition") }
    }

    // ── Internals ────────────────────────────────────────────────────────

    /// Steam is known and no non-Steam action is in the way.
    fn steam_controls_available(&self) -> bool {
        !self.running.has_non_steam_action() && !self.loading && self.has_steam_path()
    }

    fn is_restart_phase_active(&self) -> bool {
        matches!(self.restart_phase, Some(RestartPhase::Restarting | RestartPhase::LoadingUi))
    }

    /// Steam's connection, without claiming online just because Steam runs or a pause ended.
    fn connection_label(&self) -> &'static str {
        let status = &self.status;
        if status.steam_path.is_none() {
            NO_STEAM
        } else if !status.steam_running {
            NOT_RUNNING
        } else if status.network_paused {
            "Steam offline"
        } else if status.is_restoring() {
            "Restoring connection…"
        } else if status.connection_pending && status.steam_online.is_none() {
            "Connecting…"
        } else if status.connection_stale && status.steam_online.is_some() {
            if status.steam_online == Some(true) { "Last confirmed online" } else { "Last confirmed offline" }
        } else {
            match status.steam_online {
                Some(true) => "Steam online",
                Some(false) => "Steam offline",
                None => "Steam connection unavailable",
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StatusIcon;
    use crate::model::{
        running::{Action, RunningActions},
        state::{AppState, ErrorNotice, Notice, RestartPhase},
        status::SteamStatus,
        testview::fixtures::{steam_status, SteamState},
    };

    fn live() -> AppState {
        AppState { loading: false, ..AppState::initial(false) }
    }

    fn in_state(state: SteamState) -> AppState {
        AppState { status: steam_status(state), ..live() }
    }

    fn reading(change: impl FnOnce(&mut SteamStatus)) -> AppState {
        let mut status = SteamStatus {
            steam_path: Some("C:\\Steam\\steam.exe".into()),
            steam_running: true,
            steam_online: Some(false),
            ..SteamStatus::default()
        };
        change(&mut status);
        AppState { status, ..live() }
    }

    #[test]
    fn connection_label_shows_connecting_during_the_grace_period_and_restoring_during_recovery() {
        assert_eq!(reading(|s| (s.steam_online, s.connection_pending) = (None, true)).network_label(), "Connecting…");
        assert_eq!(reading(|s| (s.steam_online, s.restoring_since) = (None, Some(0))).network_label(), "Restoring connection…");
    }

    #[test]
    fn connection_label_does_not_claim_online_because_steam_runs_or_a_pause_ended() {
        assert_eq!(reading(|_| ()).network_label(), "Steam offline");
        assert_eq!(reading(|s| s.steam_online = None).network_label(), "Steam connection unavailable");
        assert_eq!(reading(|s| s.steam_online = Some(true)).network_label(), "Steam online");
        assert_eq!(reading(|s| (s.steam_online, s.network_paused) = (Some(true), true)).network_label(), "Steam offline");
        assert_eq!(reading(|s| (s.steam_online, s.steam_running) = (Some(true), false)).network_label(), "Steam is not running");
    }

    #[test]
    fn connection_label_identifies_retained_readings_without_hiding_paused_or_stopped_states() {
        let stale = |change: fn(&mut SteamStatus)| {
            reading(|s| {
                s.connection_stale = true;
                change(s);
            })
            .network_label()
        };
        assert_eq!(stale(|s| s.steam_online = Some(true)), "Last confirmed online");
        assert_eq!(stale(|_| ()), "Last confirmed offline");
        assert_eq!(stale(|s| s.steam_online = None), "Steam connection unavailable");
        assert_eq!(stale(|s| s.network_paused = true), "Steam offline");
        assert_eq!(stale(|s| s.steam_running = false), "Steam is not running");
        assert_eq!(stale(|s| s.steam_path = None), "Steam location needed");
    }

    #[test]
    fn restart_control_names_each_phase_and_yields_to_other_actions() {
        let phase = |phase| AppState { restart_phase: Some(phase), ..in_state(SteamState::Online) };
        let restarting = AppState { running: RunningActions::of(&[Action::Restart]), ..phase(RestartPhase::Restarting) };
        assert_eq!(restarting.restart_button_label(), Some("Restarting…"));
        assert_eq!(phase(RestartPhase::LoadingUi).restart_status_text(), "Loading UI…");
        assert_eq!(phase(RestartPhase::Loaded).restart_status_text(), "Loaded");
        assert_eq!(in_state(SteamState::Stopped).restart_button_label(), Some("Start Steam"));
        let running = |action| AppState { running: RunningActions::of(&[action]), ..in_state(SteamState::Online) };
        assert!(running(Action::Network).can_restart());
        assert!(!running(Action::Restart).can_toggle_network());
        assert!(in_state(SteamState::Online).can_toggle_network());
        assert!(!running(Action::CheckUpdate).can_restart());
        assert!(!in_state(SteamState::Missing).can_restart());
    }

    #[test]
    fn network_control_offers_and_reports_a_resume_and_marks_an_unknown_connection() {
        let paused = in_state(SteamState::Paused);
        assert_eq!(
            (paused.network_heading(), paused.network_button_label(), paused.network_icon()),
            ("Network paused", "Restore and reconnect", Some(StatusIcon::Offline))
        );
        let resuming = AppState { running: RunningActions::of(&[Action::Network]), ..paused };
        assert_eq!(
            (resuming.network_label(), resuming.network_button_label(), resuming.network_icon()),
            ("Restoring connection…", "Restoring and reconnecting…", Some(StatusIcon::Connecting))
        );
        assert_eq!(in_state(SteamState::Connecting).network_icon(), Some(StatusIcon::Unknown));
    }

    #[test]
    fn tool_summary_puts_errors_first_then_restarts_then_the_connection() {
        let error = Some(ErrorNotice { message: "Failed".into(), offers_steam_restart: false });
        assert_eq!(AppState { error, ..in_state(SteamState::Online) }.tool_label(), "Needs attention");
        let restarting = AppState { restart_phase: Some(RestartPhase::Restarting), ..in_state(SteamState::Online) };
        assert_eq!((restarting.tool_label(), restarting.tool_icon()), ("Restarting…", Some(StatusIcon::Restarting)));
        assert_eq!(in_state(SteamState::Paused).tool_label(), "Steam network paused");
        assert_eq!(in_state(SteamState::Stopped).tool_label(), "Steam is not running");
        assert_eq!(in_state(SteamState::Missing).tool_label(), "Steam location needed");
    }

    #[test]
    fn updates_invite_a_check_then_offer_the_found_release() {
        let mut state = live();
        assert_eq!((state.update_settings_title(), state.update_settings_button_label()), ("Updates".into(), "Check for updates"));
        assert!(!state.can_install());
        state.running = RunningActions::of(&[Action::CheckUpdate]);
        assert_eq!(state.update_settings_button_label(), "Checking…");
        state.running = RunningActions::default();
        state.update.available = Some("2.0.0".into());
        assert_eq!((state.update_settings_title(), state.install_button_label()), ("Update v2.0.0 ready".into(), "Update"));
        assert!(state.can_install());
        state.running = RunningActions::of(&[Action::InstallUpdate]);
        assert_eq!(state.install_button_label(), "Downloading…");
        assert!(!state.can_install());
    }

    #[test]
    fn update_description_prefers_an_error_then_feedback() {
        let mut state = live();
        state.update.feedback = Some("Up to date.".into());
        assert_eq!(state.update_settings_description(), "Up to date.");
        state.update.error = Some("GitHub is down.".into());
        assert_eq!(state.update_settings_description(), "GitHub is down.");
    }

    #[test]
    fn the_update_toast_offers_an_update_only_when_one_is_found() {
        let notice = Some(Notice { message: "RBX Tools v2.0.0 is available.".into(), offers_update: true });
        let announced = AppState { notice, ..live() };
        assert!(!announced.shows_update_button());
        let mut offered = announced;
        offered.update.available = Some("2.0.0".into());
        assert!(offered.shows_update_button());
    }

    #[test]
    fn settings_name_the_edition_outside_the_test_view_and_a_missing_steam() {
        let version = env!("CARGO_PKG_VERSION");
        assert_eq!(live().settings_footnote(), format!("RBX Tools v{version} · Windows desktop edition"));
        assert_eq!(AppState::initial(true).settings_footnote(), format!("RBX Tools v{version}"));
        assert_eq!(live().steam_path_label(), "Not detected yet");
    }
}
