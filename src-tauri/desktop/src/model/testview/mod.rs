//! The UI test view's simulated states (`TestViewControls.ts`): put the real
//! interface into a state for inspection, without touching the computer.

pub mod fixtures;

use super::{
    running::{Action, RunningActions},
    state::{AppState, ErrorNotice, Modal, Notice, Page, RestartPhase, UpdateState},
};
use fixtures::SteamState;

/// One simulated choice, as the panel and `--scene name=value` name it.
pub struct Setting {
    pub name: &'static str,
    pub caption: &'static str,
    /// Each option's value and wording.
    pub options: &'static [(&'static str, &'static str)],
    /// The option that describes a state.
    pub current: fn(&AppState) -> &'static str,
    choose: fn(&mut AppState, &str),
}

pub const SETTINGS: [Setting; 6] = [
    Setting {
        name: "page",
        caption: "Page",
        options: &[("library", "Tool Library"), ("steamy", "Steamy Friends"), ("loadshare", "LoadShare")],
        current: |state| match state.page {
            Page::Library => "library",
            Page::Steamy => "steamy",
            Page::LoadShare => "loadshare",
        },
        choose: |state, choice| {
            state.page = match choice {
                "steamy" => Page::Steamy,
                "loadshare" => Page::LoadShare,
                _ => Page::Library,
            }
        },
    },
    Setting {
        name: "steam",
        caption: "Steam state",
        options: &[
            ("online", "online"),
            ("offline", "offline"),
            ("online-last-confirmed", "online (last confirmed)"),
            ("offline-last-confirmed", "offline (last confirmed)"),
            ("connecting", "connecting"),
            ("paused", "paused"),
            ("stopped", "stopped"),
            ("missing", "missing"),
        ],
        current: |state| match SteamState::of(&state.status) {
            SteamState::Online => "online",
            SteamState::Offline => "offline",
            SteamState::OnlineLastConfirmed => "online-last-confirmed",
            SteamState::OfflineLastConfirmed => "offline-last-confirmed",
            SteamState::Connecting => "connecting",
            SteamState::Paused => "paused",
            SteamState::Stopped => "stopped",
            SteamState::Missing => "missing",
        },
        choose: |state, choice| {
            state.status = fixtures::steam_status(match choice {
                "offline" => SteamState::Offline,
                "online-last-confirmed" => SteamState::OnlineLastConfirmed,
                "offline-last-confirmed" => SteamState::OfflineLastConfirmed,
                "connecting" => SteamState::Connecting,
                "paused" => SteamState::Paused,
                "stopped" => SteamState::Stopped,
                "missing" => SteamState::Missing,
                _ => SteamState::Online,
            });
            state.loading = false;
            state.restart_phase = None;
        },
    },
    Setting {
        name: "toast",
        caption: "Toast",
        options: &[
            ("none", "None"),
            ("success", "Success"),
            ("error", "Error"),
            ("restart-error", "Error with Restart Steam"),
            ("update", "Update with button"),
            ("stacked", "Error + update stack"),
        ],
        current: |state| match (&state.error, &state.notice) {
            (Some(_), Some(_)) => "stacked",
            (Some(error), None) if error.offers_steam_restart => "restart-error",
            (Some(_), None) => "error",
            (None, Some(notice)) if notice.offers_update => "update",
            (None, Some(_)) => "success",
            (None, None) => "none",
        },
        choose: |state, choice| {
            state.error = match choice {
                "error" | "stacked" => Some(ErrorNotice {
                    message: "Steam could not reconnect. Check your connection and try again.".into(),
                    offers_steam_restart: false,
                }),
                "restart-error" => Some(ErrorNotice { message: fixtures::RESTART_ERROR.into(), offers_steam_restart: true }),
                _ => None,
            };
            state.notice = match choice {
                "update" | "stacked" => {
                    state.update.available = Some(fixtures::UPDATE_VERSION.into());
                    Some(Notice { message: format!("RBX Tools v{} is available.", fixtures::UPDATE_VERSION), offers_update: true })
                }
                "success" => Some(Notice { message: "Steam network access is restored.".into(), offers_update: false }),
                _ => None,
            };
        },
    },
    Setting {
        name: "modal",
        caption: "Modal",
        options: &[("none", "None"), ("settings", "Settings"), ("update", "Startup update"), ("force", "Force restart confirmation")],
        current: |state| match state.modal {
            None => "none",
            Some(Modal::Settings) => "settings",
            Some(Modal::Update) => "update",
            Some(Modal::Force) => "force",
        },
        choose: |state, choice| {
            state.modal = match choice {
                "settings" => Some(Modal::Settings),
                "update" => Some(Modal::Update),
                "force" => Some(Modal::Force),
                _ => None,
            };
            if choice == "update" {
                state.update.available = Some(fixtures::UPDATE_VERSION.into());
            }
        },
    },
    Setting {
        name: "busy",
        caption: "Busy state",
        options: &[
            ("none", "Idle"),
            ("status", "Initial Steam check"),
            ("restart", "Restarting Steam"),
            ("confirm-startup", "Loading UI"),
            ("loaded", "Loaded"),
            ("network", "Changing network"),
            ("check-update", "Checking updates"),
            ("install-update", "Downloading update"),
        ],
        current: |state| match (state.restart_phase, state.running.oldest()) {
            (Some(RestartPhase::LoadingUi), _) => "confirm-startup",
            (_, Some(Action::Restart)) => "restart",
            (_, Some(Action::Network)) => "network",
            (_, Some(Action::CheckUpdate)) => "check-update",
            (_, Some(Action::InstallUpdate)) => "install-update",
            _ if state.loading => "status",
            (Some(RestartPhase::Loaded), _) => "loaded",
            _ => "none",
        },
        choose: |state, choice| {
            state.running = match choice {
                "restart" | "confirm-startup" => RunningActions::of(&[Action::Restart]),
                "network" => RunningActions::of(&[Action::Network]),
                "check-update" => RunningActions::of(&[Action::CheckUpdate]),
                "install-update" => RunningActions::of(&[Action::InstallUpdate]),
                _ => RunningActions::default(),
            };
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
        },
    },
    Setting {
        name: "update",
        caption: "Update state",
        options: &[("available", "Update available"), ("current", "Up to date"), ("error", "Update error")],
        current: |state| match &state.update {
            update if update.error.is_some() => "error",
            update if update.available.is_some() => "available",
            _ => "current",
        },
        choose: |state, choice| {
            state.update = UpdateState {
                available: (choice != "current").then(|| fixtures::UPDATE_VERSION.into()),
                error: (choice == "error").then(|| "GitHub could not be reached. Try again.".into()),
                feedback: (choice == "current").then(|| "RBX Tools is up to date.".into()),
            }
        },
    },
];

pub fn apply(state: &mut AppState, name: &str, value: &str) -> Result<(), String> {
    let setting = SETTINGS.iter().find(|setting| setting.name == name).ok_or_else(|| format!("unknown scene setting: {name}"))?;
    if !setting.options.iter().any(|(option, _)| *option == value) {
        return Err(format!("unknown {name} choice: {value}"));
    }
    (setting.choose)(state, value);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_option_reads_back_as_the_current_one() {
        for setting in &SETTINGS {
            for (option, _) in setting.options {
                let mut state = AppState::initial(true);
                apply(&mut state, setting.name, option).unwrap();
                assert_eq!((setting.current)(&state), *option, "{}", setting.name);
            }
        }
        assert!(apply(&mut AppState::initial(true), "modal", "nope").is_err());
    }

    #[test]
    fn scenes_set_what_the_panel_sets() {
        let mut state = AppState::initial(true);
        apply(&mut state, "toast", "stacked").unwrap();
        assert!(state.error.is_some() && state.notice.as_ref().is_some_and(|n| n.offers_update));
        apply(&mut state, "busy", "confirm-startup").unwrap();
        assert_eq!((state.restart_phase, state.running.oldest()), (Some(RestartPhase::LoadingUi), Some(Action::Restart)));
        apply(&mut state, "steam", "paused").unwrap();
        assert!(state.status.network_paused && state.restart_phase.is_none());
    }
}
