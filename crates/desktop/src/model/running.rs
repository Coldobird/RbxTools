//! Which user actions are running, and which may start next.

/// Every user action that can keep the app busy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Restart,
    Network,
    Path,
    CheckUpdate,
    InstallUpdate,
}

impl Action {
    /// A restart may start during a network change, which it waits for;
    /// nothing else overlaps.
    fn controls_steam(self) -> bool {
        matches!(self, Self::Restart | Self::Network)
    }
}

/// The actions running now, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunningActions(Vec<Action>);

impl RunningActions {
    /// Exactly these actions, as the UI test view simulates them.
    pub fn of(actions: &[Action]) -> Self {
        let mut running = Self::default();
        for &action in actions {
            running = running.with(action);
        }
        running
    }

    pub fn can_start(&self, next: Action) -> bool {
        !self.has(next) && (self.is_idle() || (next == Action::Restart && self.0.iter().all(|action| action.controls_steam())))
    }

    pub fn with(&self, action: Action) -> Self {
        let mut actions = self.0.clone();
        if !self.has(action) {
            actions.push(action);
        }
        Self(actions)
    }

    pub fn without(&self, action: Action) -> Self {
        Self(self.0.iter().copied().filter(|&running| running != action).collect())
    }

    pub fn has(&self, action: Action) -> bool {
        self.0.contains(&action)
    }

    pub fn is_idle(&self) -> bool {
        self.0.is_empty()
    }

    pub fn oldest(&self) -> Option<Action> {
        self.0.first().copied()
    }

    /// An action other than the two Steam controls is running.
    pub fn has_non_steam_action(&self) -> bool {
        self.0.iter().any(|action| !action.controls_steam())
    }
}

#[cfg(test)]
mod tests {
    use super::{Action::*, RunningActions};

    #[test]
    fn allows_a_restart_during_a_network_change_and_rejects_every_other_overlap() {
        assert!(RunningActions::default().can_start(Restart));
        assert!(RunningActions::of(&[Network]).can_start(Restart));
        assert!(!RunningActions::of(&[Restart]).can_start(Network));
        assert!(!RunningActions::of(&[Restart]).can_start(Restart));
        assert!(!RunningActions::of(&[Network]).can_start(Network));
        for exclusive in [Path, InstallUpdate, CheckUpdate] {
            assert!(!RunningActions::of(&[exclusive]).can_start(Restart));
            assert!(!RunningActions::of(&[Restart, Network]).can_start(exclusive));
        }
    }

    #[test]
    fn keeps_start_order() {
        let both = RunningActions::default().with(Network).with(Restart);
        assert_eq!(both.oldest(), Some(Network));
        assert_eq!(both.without(Network).oldest(), Some(Restart));
        assert!(both.without(Network).without(Restart).is_idle());
        assert!(!RunningActions::of(&[Restart, Network]).has_non_steam_action());
        assert!(RunningActions::of(&[CheckUpdate]).has_non_steam_action());
    }
}
