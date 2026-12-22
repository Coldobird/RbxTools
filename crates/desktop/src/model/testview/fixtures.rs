//! The simulated data the UI test view shows.

use crate::model::status::SteamStatus;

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

impl SteamState {
    /// The simulated state that matches `status`.
    pub fn of(status: &SteamStatus) -> Self {
        match status {
            status if status.steam_path.is_none() => Self::Missing,
            status if !status.steam_running => Self::Stopped,
            status if status.network_paused => Self::Paused,
            status => match (status.steam_online, status.connection_stale) {
                (None, _) => Self::Connecting,
                (Some(true), false) => Self::Online,
                (Some(true), true) => Self::OnlineLastConfirmed,
                (Some(false), false) => Self::Offline,
                (Some(false), true) => Self::OfflineLastConfirmed,
            },
        }
    }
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

/// LoadShare statuses the UI test view can show, by scene name.
pub fn loadshare(scene: &str) -> Option<rbx_core::addons::loadshare::LoadShareStatus> {
    use rbx_core::addons::loadshare::*;
    let saved = |id: &str, name: &str| GroupEntry { id: id.into(), name: name.into() };
    let member = |id, name: &str, you| MemberStatus { id, name: name.into(), you };
    let item = |id: &str, name: &str, owner: &str, total_bytes, file_count, folder, mine, uploads| ItemStatus {
        id: id.into(), name: name.into(), owner: owner.into(), total_bytes, file_count, folder, mine, uploads,
    };
    let download = |id: &str, name: &str, owner: &str, phase, total_bytes, done_bytes, bytes_per_second, error: Option<&str>| DownloadStatus {
        item: id.into(), name: name.into(), owner: owner.into(), phase, total_bytes, done_bytes, bytes_per_second,
        file_count: 1, error: error.map(Into::into),
    };
    let group = |phase, error: Option<&str>, uploads, items| GroupStatus {
        id: "night".into(), name: "Night Shift".into(), code: format!("rbx3-{}", "Q7mZ2xKp".repeat(6).get(..46).unwrap_or_default()),
        phase, error: error.map(Into::into), uploads,
        members: if phase == GroupPhase::Connected { vec![member(1, "DESKTOP-7Q2", true), member(2, "Mina", false), member(3, "Theo", false)] } else { Vec::new() },
        offline: if phase == GroupPhase::Connected { vec!["Ana".into()] } else { Vec::new() },
        items,
    };
    let mut status = LoadShareStatus {
        name: "DESKTOP-7Q2".into(),
        save_folder: "C:\\Users\\Preview\\Downloads\\LoadShare".into(),
        groups: vec![saved("night", "Night Shift"), saved("crew", "Studio Crew")],
        group: None,
        downloads: Vec::new(),
    };
    const MB: u64 = 1024 * 1024;
    match scene {
        "groups" => {}
        "empty" => status.groups.clear(),
        "connecting" => status.group = Some(group(GroupPhase::Connecting, None, 0, Vec::new())),
        "failed" => {
            let error = "Nobody in Night Shift answered.\nWhat to do: Ask someone in the group for a new code, then join again.";
            status.group = Some(group(GroupPhase::Failed, Some(error), 0, Vec::new()));
        }
        "connected" => {
            status.group = Some(group(GroupPhase::Connected, None, 1, vec![
                item("map", "Harbor map.rbxl", "Mina", 734 * MB, 1, false, false, 0),
                item("audio", "Ambience pack", "Theo", 2900 * MB, 48, true, false, 0),
                item("lights", "Lighting.rbxm", "Mina", 96 * MB, 1, false, false, 0),
                item("trees", "Tree models", "Theo", 410 * MB, 12, true, false, 0),
                item("ui", "Menu UI.rbxm", "DESKTOP-7Q2", 18 * MB, 1, false, true, 1),
            ]));
            status.downloads = vec![
                download("audio", "Ambience pack", "Theo", DownloadPhase::Transferring, 2900 * MB, 1218 * MB, 23.4 * MB as f64, None),
                download("lights", "Lighting.rbxm", "Mina", DownloadPhase::Paused, 96 * MB, 40 * MB, 0., None),
                download("trees", "Tree models", "Theo", DownloadPhase::Done, 410 * MB, 410 * MB, 0., None),
                download("old", "Old terrain.rbxl", "Ana", DownloadPhase::Failed, 512 * MB, 128 * MB, 0., Some("Ana left before the download finished.")),
            ];
        }
        "connected-empty" => status.group = Some(group(GroupPhase::Connected, None, 0, Vec::new())),
        _ => return None,
    }
    Some(status)
}
