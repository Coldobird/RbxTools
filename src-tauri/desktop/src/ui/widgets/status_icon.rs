//! Steam's status icons and the busy spinner.

use crate::{
    app::now_ms,
    design::{icons, theme::*},
    model::views::StatusIcon,
    paint::{icon, rotated_icon, spinner},
};
use gpui::{prelude::*, AnyElement, Rgba};

/// How long each block of [`chase`] stays lit.
pub const CHASE_STEP_MS: u64 = 300;

/// `pixel-spinner-chase`: each block lit for the first quarter of its 1.2s cycle, 0.3s apart.
/// The caller keeps redrawing while it shows.
pub fn chase(size: f32, ink: Rgba) -> AnyElement {
    let t = now_ms();
    let lit = |block: u64| if (t + CHASE_STEP_MS * block) % (4 * CHASE_STEP_MS) < CHASE_STEP_MS { 1. } else { 0.3 };
    spinner(size, ink, [lit(0), lit(1), lit(2), lit(3)]).into_any_element()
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

    /// Restart spins and the spinner chases; both step, so they redraw on a timer.
    pub fn is_animated(self) -> bool {
        matches!(self, Self::Restarting | Self::Connecting)
    }

    /// The icon (`StatusIcon.tsx`). 13-grid Wi-Fi glyphs stay at their native size.
    pub fn element(self, place: IconPlace) -> AnyElement {
        let ink = self.color();
        let size = if place == IconPlace::Sidebar { 19. } else { 17. };
        let t = now_ms();
        match self {
            // `pixel-restart-spin`: a turn in 8 steps every 1.2s.
            Self::Restarting => rotated_icon(icons::RESTART, size, ink, 45. * ((t % 1200) / 150) as f32).into_any_element(),
            // `pixel-spinner-chase`: each block lit for the first quarter of its 1.2s cycle, 0.3s apart.
            Self::Connecting => chase(size, ink),
            Self::Running => icon(icons::PLAY, size, ink).into_any_element(),
            Self::Offline => icon(icons::WIFI_OFF, 13., ink).into_any_element(),
            Self::Connected => icon(icons::WIFI, 13., ink).into_any_element(),
            Self::Unknown => icon(icons::ALERT, size, ink).into_any_element(),
        }
    }
}
