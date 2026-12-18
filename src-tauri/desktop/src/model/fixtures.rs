//! The simulated data the UI test view shows.

use super::status::SteamStatus;

pub const STEAM_PATH: &str = "C:\\Preview\\Steam\\steam.exe";
pub const UPDATE_VERSION: &str = "99.0.0";
pub const RESTART_ERROR: &str =
    "Steam's client controls are unavailable. Restart Steam from RBX Tools once so it starts with fast offline controls.";

/// The Steam states the UI test view can simulate, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteamState {
    Online,
    Offline,
    OnlineLastConfirmed,
    OfflineLastConfirmed,
    Connecting,
    Paused,
    Stopped,
    Missing,
}

/// A Steam reading that looks like `state`.
pub fn steam_status(state: SteamState) -> SteamStatus {
    use SteamState::*;
    SteamStatus {
        steam_path: (state != Missing).then(|| STEAM_PATH.to_owned()),
        steam_running: !matches!(state, Stopped | Missing),
        steam_online: if state == Connecting { None } else { Some(matches!(state, Online | OnlineLastConfirmed)) },
        network_paused: state == Paused,
        connection_stale: matches!(state, OnlineLastConfirmed | OfflineLastConfirmed),
        ..SteamStatus::default()
    }
}
