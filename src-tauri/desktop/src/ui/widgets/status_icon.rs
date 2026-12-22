//! Steam's status icons and the busy spinner.

use crate::{
    design::{icons, theme::*},
    model::views::StatusIcon,
    paint::{icon, rotated_icon, spinner},
    ui::motion::step,
};
use gpui::{prelude::*, AnyElement, Rgba};

/// How long each block of [`chase`] stays lit.
pub const CHASE_STEP_MS: u64 = 300;
/// A step of the restart icon's turn.
const RESTART_STEP_MS: u64 = 150;

/// `pixel-spinner-chase`: each block lit for the first quarter of its 1.2s cycle, 0.3s apart.
/// The caller keeps redrawing while it shows.
pub fn chase(size: f32, ink: Rgba) -> AnyElement {
    let opacity = match step(CHASE_STEP_MS, 4) {
        Some(at) => [0, 3, 2, 1].map(|block| if at == block { 1. } else { 0.3 }),
        None => [1.; 4],
    };
    spinner(size, ink, opacity).into_any_element()
}

/// Where a status icon is shown; the sidebar draws larger 24-grid icons.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconPlace {
    Status,
    Sidebar,
}

impl StatusIcon {
    pub fn color(self) -> Rgba {
        match self {
            Self::Running | Self::Connected => colors::RECEIVE_FILL,
            Self::Restarting | Self::Connecting => colors::ACCENT_SOFT,
            Self::Offline => colors::AMBER,
            Self::Unknown => color(0xefd0bd),
        }
    }

    /// How often its animation steps, if it has one.
    pub fn step_ms(self) -> Option<u64> {
        match self {
            Self::Restarting => Some(RESTART_STEP_MS),
            Self::Connecting => Some(CHASE_STEP_MS),
            _ => None,
        }
    }

    /// The icon (`StatusIcon.tsx`). 13-grid Wi-Fi glyphs stay at their native size.
    pub fn element(self, place: IconPlace) -> AnyElement {
        let ink = self.color();
        let size = if place == IconPlace::Sidebar { 19. } else { 17. };
        match self {
            // `pixel-restart-spin`: a turn in 8 steps every 1.2s.
            Self::Restarting => rotated_icon(icons::RESTART, size, ink, 45. * step(RESTART_STEP_MS, 8).unwrap_or(0) as f32).into_any_element(),
            Self::Connecting => chase(size, ink),
            Self::Running => icon(icons::PLAY, size, ink).into_any_element(),
            Self::Offline => icon(icons::WIFI_OFF, 13., ink).into_any_element(),
            Self::Connected => icon(icons::WIFI, 13., ink).into_any_element(),
            Self::Unknown => icon(icons::ALERT, size, ink).into_any_element(),
        }
    }
}
