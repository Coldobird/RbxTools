//! The UI test view's simulated states (`TestViewControls.ts`): put the real
//! interface into a state for inspection, without touching the computer.

pub mod fixtures;

use super::{
    running::{Action, RunningActions},
    state::{AppState, ErrorNotice, Modal, Notice, Page, RestartPhase, UpdateState},
};
use fixtures::SteamState;

/// One simulated choice, as the test view panel and `--scene name=value` name it.
pub fn apply(state: &mut AppState, name: &str, value: &str) -> Result<(), String> {
    let unknown = || format!("unknown {name} choice: {value}");
    match name {
        "page" => {
            state.page = match value {
                "library" => Page::Library,
                "steamy" => Page::Steamy,
                "loadshare" => Page::LoadShare,
                _ => return Err(unknown()),
            }
        }
        "steam" => simulate_steam(state, steam_state(value).ok_or_else(unknown)?),
        "toast" => simulate_toast(state, value).ok_or_else(unknown)?,
        "modal" => simulate_modal(state, value).ok_or_else(unknown)?,
        "busy" => simulate_busy(state, value).ok_or_else(unknown)?,
        "update" => simulate_update(state, value).ok_or_else(unknown)?,
        _ => return Err(format!("unknown scene setting: {name}")),
    }
    Ok(())
}

fn steam_state(value: &str) -> Option<SteamState> {
    use SteamState::*;
    Some(match value {
        "online" => Online,
        "offline" => Offline,
        "online-last-confirmed" => OnlineLastConfirmed,
        "offline-last-confirmed" => OfflineLastConfirmed,
        "connecting" => Connecting,
        "paused" => Paused,
        "stopped" => Stopped,
        "missing" => Missing,
        _ => return None,
    })
}

pub fn simulate_steam(state: &mut AppState, steam: SteamState) {
    state.status = fixtures::steam_status(steam);
    state.loading = false;
    state.restart_phase = None;
}

pub fn simulate_toast(state: &mut AppState, choice: &str) -> Option<()> {
    let with_error = matches!(choice, "error" | "stacked");
    let with_update = matches!(choice, "update" | "stacked");
    if !matches!(choice, "none" | "success" | "error" | "restart-error" | "update" | "stacked") {
        return None;
    }
    state.error = if with_error {
        Some(ErrorNotice { message: "Steam could not reconnect. Check your connection and try again.".into(), offers_steam_restart: false })
    } else if choice == "restart-error" {
        Some(ErrorNotice { message: fixtures::RESTART_ERROR.into(), offers_steam_restart: true })
    } else {
        None
    };
    state.notice = if with_update {
        Some(Notice { message: format!("RBX Tools v{} is available.", fixtures::UPDATE_VERSION), offers_update: true })
    } else if choice == "success" {
        Some(Notice { message: "Steam network access is restored.".into(), offers_update: false })
    } else {
        None
    };
    if with_update {
        state.update.available = Some(fixtures::UPDATE_VERSION.into());
    }
    Some(())
}

pub fn simulate_modal(state: &mut AppState, choice: &str) -> Option<()> {
    state.modal = match choice {
        "none" => None,
        "settings" => Some(Modal::Settings),
        "update" => Some(Modal::Update),
        "force" => Some(Modal::Force),
        _ => return None,
    };
    if choice == "update" {
        state.update.available = Some(fixtures::UPDATE_VERSION.into());
    }
    Some(())
}

pub fn simulate_busy(state: &mut AppState, choice: &str) -> Option<()> {
    let action = match choice {
        "none" | "status" | "loaded" => None,
        "restart" | "confirm-startup" => Some(Action::Restart),
        "network" => Some(Action::Network),
        "check-update" => Some(Action::CheckUpdate),
        "install-update" => Some(Action::InstallUpdate),
        _ => return None,
    };
    state.running = action.map_or_else(RunningActions::default, |action| RunningActions::of(&[action]));
    state.loading = choice == "status";
    state.restart_phase = match choice {
        "restart" => Some(RestartPhase::Restarting),
        "confirm-startup" => Some(RestartPhase::LoadingUi),
        "loaded" => Some(RestartPhase::Loaded),
        _ => None,
    };
    if choice == "loaded" {
        state.status = fixtures::steam_status(SteamState::Online);
    }
    Some(())
}

pub fn simulate_update(state: &mut AppState, choice: &str) -> Option<()> {
    state.update = match choice {
        "available" => UpdateState { available: Some(fixtures::UPDATE_VERSION.into()), ..UpdateState::default() },
        "current" => UpdateState { feedback: Some("RBX Tools is up to date.".into()), ..UpdateState::default() },
        "error" => UpdateState {
            available: Some(fixtures::UPDATE_VERSION.into()),
            error: Some("GitHub could not be reached. Try again.".into()),
            ..UpdateState::default()
        },
        _ => return None,
    };
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_set_what_the_panel_sets() {
        let mut state = AppState::initial(true);
        apply(&mut state, "toast", "stacked").unwrap();
        assert!(state.error.is_some() && state.notice.as_ref().is_some_and(|n| n.offers_update));
        apply(&mut state, "busy", "confirm-startup").unwrap();
        assert_eq!((state.restart_phase, state.running.oldest()), (Some(RestartPhase::LoadingUi), Some(Action::Restart)));
        apply(&mut state, "steam", "paused").unwrap();
        assert!(state.status.network_paused && state.restart_phase.is_none());
        assert!(apply(&mut state, "modal", "nope").is_err());
    }
}
