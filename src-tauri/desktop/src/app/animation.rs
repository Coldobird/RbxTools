//! Redraws for the stepped animations, asked for only while one shows.

use super::{now_ms, RbxApp};
use crate::{model::views::StatusIcon, platform::window::animations_enabled};
use gpui::Context;
use std::time::Duration;

impl RbxApp {
    /// Redraws at `due` (ms on [`now_ms`]'s clock), unless an earlier redraw is pending.
    pub fn redraw_at(&mut self, due: u64, cx: &mut Context<Self>) {
        if self.redraw.as_ref().is_some_and(|(pending, _)| *pending <= due) {
            return;
        }
        let wait = Duration::from_millis(due.saturating_sub(now_ms()));
        self.redraw = Some((due, self.after(wait, cx, |app, _| app.redraw = None)));
    }

    /// The sidebar icon's opacity: running and connected fade out over the
    /// fifth second after they appear (`status-icon-expire`).
    pub fn sidebar_icon_opacity(&mut self, icon: Option<StatusIcon>, cx: &mut Context<Self>) -> f32 {
        let now = now_ms();
        let expires = |icon: StatusIcon| matches!(icon, StatusIcon::Running | StatusIcon::Connected);
        self.sidebar_icon = match (icon, self.sidebar_icon) {
            // The animation runs on, unrestarted, when the icon swaps between the two.
            (Some(icon), Some((previous, since))) if expires(icon) && expires(previous) => Some((icon, since)),
            (Some(icon), _) => Some((icon, now)),
            (None, _) => None,
        };
        let Some((_, since)) = self.sidebar_icon.filter(|(icon, _)| expires(*icon) && animations_enabled()) else {
            return 1.;
        };
        let age = now - since;
        match age {
            0..4000 => {
                self.redraw_at(since + 4000, cx);
                1.
            }
            4000..5000 => {
                // A continuous fade: redraw every frame until it ends.
                self.redraw_at(now + 16, cx);
                1. - (age - 4000) as f32 / 1000.
            }
            _ => 0.,
        }
    }
}
