//! Everything the interface shows, as one value.

use super::{running::RunningActions, status::SteamStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Library,
    Steamy,
    LoadShare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modal {
    Settings,
    Update,
    Force,
}

/// A restart's progress: Steam closing and starting, its window loading, then loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestartPhase {
    Restarting,
    LoadingUi,
    Loaded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub message: String,
    /// The notice announces an update: it carries an Update button and stays until dismissed.
    pub offers_update: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorNotice {
    pub message: String,
    /// Restarting Steam from RBX Tools fixes it: the toast carries a Restart Steam button.
    pub offers_steam_restart: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpdateState {
    /// The version of a newer release.
    pub available: Option<String>,
    pub error: Option<String>,
    /// A short result line, such as "RBX Tools is up to date."
    pub feedback: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppState {
    pub test_view: bool,
    pub page: Page,
    pub status: SteamStatus,
    /// The first live status reading has not arrived yet.
    pub loading: bool,
    pub running: RunningActions,
    pub error: Option<ErrorNotice>,
    pub notice: Option<Notice>,
    pub update: UpdateState,
    pub modal: Option<Modal>,
    pub restart_phase: Option<RestartPhase>,
}

impl AppState {
    /// The state a session starts in: live, or the UI test view.
    pub fn initial(test_view: bool) -> Self {
        Self {
            test_view,
            page: Page::Library,
            status: if test_view { super::fixtures::steam_status(super::fixtures::SteamState::Online) } else { SteamStatus::not_detected() },
            loading: !test_view,
            running: RunningActions::default(),
            error: None,
            notice: None,
            update: UpdateState {
                available: test_view.then(|| super::fixtures::UPDATE_VERSION.to_owned()),
                ..UpdateState::default()
            },
            modal: None,
            restart_phase: None,
        }
    }
}
