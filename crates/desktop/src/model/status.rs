//! What the app knows about the Steam client between readings.

use rbx_core::app::Status;

/// How long a missing reading may keep showing the last confirmed connection.
pub const CONNECTION_GRACE_MS: u64 = 30_000;

/// A reading of the Steam client, with the memory the interface keeps between
/// readings. Merges keep the connection label stable across slow or missing
/// readings, and keep each concurrent action's fields from being undone by another.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SteamStatus {
    pub steam_path: Option<String>,
    pub steam_running: bool,
    /// `None` when Steam's login could not be read.
    pub steam_online: Option<bool>,
    /// RBX Tools has paused Steam's network by taking it offline.
    pub network_paused: bool,
    /// The connection value was retained after the grace period expired.
    pub connection_stale: bool,
    /// No reading yet, but the grace period has not expired.
    pub connection_pending: bool,
    /// When a restore started (ms); cleared once Steam confirms or the grace period ends.
    pub restoring_since: Option<u64>,
}

impl From<&Status> for SteamStatus {
    fn from(status: &Status) -> Self {
        Self {
            steam_path: status.steam_path.clone(),
            steam_running: status.steam_running,
            steam_online: status.steam_online,
            network_paused: status.network_paused,
            ..Self::default()
        }
    }
}

impl SteamStatus {
    /// No Steam found yet: the state before the first reading.
    pub fn not_detected() -> Self {
        Self { steam_online: Some(false), ..Self::default() }
    }

    pub fn is_restoring(&self) -> bool {
        self.restoring_since.is_some()
    }

    /// Steam runs with its network resumed, but has not confirmed it is online.
    pub fn awaits_connection(&self) -> bool {
        self.steam_running && !self.network_paused && self.steam_online != Some(true)
    }

    /// Applies a polled reading. A missing connection value keeps the previous
    /// one for the same running session whose network is not paused; it is
    /// marked stale once the grace period expires.
    pub fn merge_polled(&self, next: &Self, grace_expired: bool, now: u64) -> Self {
        let keep_connection = next.steam_online.is_none()
            && self.steam_online.is_some()
            && next.steam_path.is_some()
            && next.steam_path == self.steam_path
            && self.steam_running
            && next.steam_running
            && !self.network_paused
            && !next.network_paused;
        let still_restoring = self
            .restoring_since
            .is_some_and(|since| now.saturating_sub(since) < CONNECTION_GRACE_MS && next.awaits_connection());
        Self {
            steam_online: if keep_connection { self.steam_online } else { next.steam_online },
            connection_stale: keep_connection && grace_expired,
            connection_pending: next.steam_online.is_none() && !grace_expired,
            restoring_since: if still_restoring { self.restoring_since } else { None },
            ..next.clone()
        }
    }

    /// Applies a restart result without undoing a newer network pause or restore.
    pub fn merge_restart_result(&self, result: &Self) -> Self {
        Self {
            network_paused: self.network_paused,
            steam_online: if self.network_paused {
                Some(false)
            } else if result.network_paused {
                None
            } else {
                result.steam_online
            },
            ..result.clone()
        }
    }

    /// Applies a network result. Its connection reading is discarded when Steam
    /// restarted meanwhile, because it describes the previous session. A resume
    /// started at `resumed_at` shows as restoring until Steam confirms it is online.
    pub fn merge_network_result(&self, result: &Self, restarted_meanwhile: bool, resumed_at: Option<u64>) -> Self {
        let session_changed = restarted_meanwhile || result.steam_running != self.steam_running;
        Self {
            network_paused: result.network_paused,
            steam_online: if result.network_paused {
                Some(false)
            } else if session_changed {
                None
            } else {
                result.steam_online
            },
            connection_stale: false,
            restoring_since: if result.awaits_connection() { resumed_at } else { None },
            ..self.clone()
        }
    }
}

/// Tracks how long Steam has gone without a definite connection reading.
/// Reset on resume, so time spent minimized never ages a retained reading.
pub struct ConnectionGrace {
    last_response: u64,
}

impl ConnectionGrace {
    pub fn new(now: u64) -> Self {
        Self { last_response: now }
    }

    pub fn reset(&mut self, now: u64) {
        self.last_response = now;
    }

    /// Records a reading (or a failed one) and reports whether the grace period has expired.
    pub fn observe(&mut self, status: Option<&SteamStatus>, now: u64) -> bool {
        if status.is_some_and(|status| status.steam_online.is_some() || !status.steam_running || status.network_paused) {
            self.last_response = now;
        }
        now.saturating_sub(self.last_response) >= CONNECTION_GRACE_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn online() -> SteamStatus {
        SteamStatus {
            steam_path: Some("C:\\Steam\\steam.exe".into()),
            steam_running: true,
            steam_online: Some(true),
            ..SteamStatus::default()
        }
    }

    fn missing() -> SteamStatus {
        SteamStatus { steam_online: None, ..online() }
    }

    #[test]
    fn keeps_restoring_through_missing_or_offline_readings_until_confirmation_or_30_seconds() {
        let restoring = SteamStatus { restoring_since: Some(0), ..missing() };
        assert_eq!(restoring.merge_polled(&missing(), false, 29_999).restoring_since, Some(0));
        let offline = SteamStatus { steam_online: Some(false), ..online() };
        assert_eq!(restoring.merge_polled(&offline, false, 29_999).restoring_since, Some(0));
        assert_eq!(restoring.merge_polled(&missing(), true, 30_000).restoring_since, None);
        assert_eq!(restoring.merge_polled(&online(), false, 1000).restoring_since, None);
    }

    #[test]
    fn retains_a_confirmed_connection_across_unavailable_checks_then_accepts_a_real_response() {
        for confirmed in [true, false] {
            let status = SteamStatus { steam_online: Some(confirmed), ..online() };
            let retained = status.merge_polled(&missing(), true, 0);
            assert_eq!((retained.steam_online, retained.connection_stale), (Some(confirmed), true));
            assert_eq!(retained.merge_polled(&missing(), true, 0), retained);
            let answered = retained.merge_polled(&SteamStatus { steam_online: Some(!confirmed), ..online() }, true, 0);
            assert_eq!((answered.steam_online, answered.connection_stale), (Some(!confirmed), false));
        }
    }

    #[test]
    fn does_not_invent_a_connection_or_reuse_one_from_another_session() {
        assert_eq!(missing().merge_polled(&missing(), true, 0).steam_online, None);
        let changes = [
            SteamStatus { steam_path: Some("C:\\Other\\steam.exe".into()), ..missing() },
            SteamStatus { steam_path: None, ..missing() },
            SteamStatus { steam_running: false, ..missing() },
            SteamStatus { network_paused: true, ..missing() },
        ];
        for next in changes {
            let merged = online().merge_polled(&next, true, 0);
            assert_eq!((merged.steam_online, merged.connection_stale), (None, false), "{next:?}");
        }
        let previous = [
            SteamStatus { steam_running: false, ..online() },
            SteamStatus { network_paused: true, ..online() },
            missing(),
        ];
        for previous in previous {
            assert_eq!(previous.merge_polled(&missing(), true, 0).steam_online, None);
        }
    }

    #[test]
    fn a_restart_cannot_undo_a_newer_network_pause_or_restore() {
        let merged = SteamStatus { network_paused: true, ..online() }.merge_restart_result(&online());
        assert_eq!((merged.steam_running, merged.network_paused, merged.steam_online), (true, true, Some(false)));
        let paused = SteamStatus { network_paused: true, steam_online: Some(false), ..online() };
        let merged = online().merge_restart_result(&paused);
        assert_eq!((merged.steam_running, merged.network_paused, merged.steam_online), (true, false, None));
    }

    #[test]
    fn network_results_cannot_undo_startup_or_apply_an_older_sessions_connection() {
        let stopped = SteamStatus { steam_running: false, steam_online: Some(false), ..online() };
        let merged = online().merge_network_result(&stopped, true, None);
        assert_eq!((merged.steam_running, merged.network_paused, merged.steam_online), (true, false, None));
        let merged = online().merge_network_result(&SteamStatus { network_paused: true, ..online() }, true, None);
        assert_eq!((merged.steam_running, merged.network_paused, merged.steam_online), (true, true, Some(false)));
        let merged = online().merge_network_result(&SteamStatus { steam_online: Some(false), ..online() }, false, None);
        assert_eq!((merged.steam_running, merged.steam_online), (true, Some(false)));
    }

    #[test]
    fn grace_expires_30_seconds_after_the_last_definite_reading() {
        let mut grace = ConnectionGrace::new(0);
        assert!(!grace.observe(Some(&missing()), 29_999));
        assert!(grace.observe(None, 30_000));
        assert!(!grace.observe(Some(&online()), 30_000));
    }

    #[test]
    fn resume_gives_a_fresh_grace_period() {
        let mut grace = ConnectionGrace::new(0);
        grace.reset(120_000);
        assert!(!grace.observe(Some(&missing()), 149_999));
        assert!(grace.observe(Some(&missing()), 150_000));
    }

    #[test]
    fn stopped_and_paused_readings_are_definite() {
        for reading in [SteamStatus { steam_running: false, ..missing() }, SteamStatus { network_paused: true, ..missing() }] {
            assert!(!ConnectionGrace::new(0).observe(Some(&reading), 30_000));
        }
    }
}
