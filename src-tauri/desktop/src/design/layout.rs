//! The web UI's width breakpoints (`max-width: 1000px` and `760px` in
//! base.css, pocket-theme.css and typography.css), from the window size.

use super::theme::Type;

/// Width the web UI always reserves for the page scrollbar (`scrollbar-gutter: stable`).
pub const SCROLLBAR_GUTTER: f32 = 15.;

#[derive(Clone, Copy)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
}

impl Layout {
    /// `max-width: 1000px`: a narrower sidebar and one library column.
    pub fn narrow(self) -> bool {
        self.width <= 1000.
    }

    /// `max-width: 760px`: stacked cards and smaller titles.
    pub fn compact(self) -> bool {
        self.width <= 760.
    }

    /// `--sidebar-width`.
    pub fn sidebar_width(self) -> f32 {
        if self.compact() {
            232.
        } else if self.narrow() {
            240.
        } else {
            260.
        }
    }

    /// The workspace beside the sidebar, short of the scrollbar gutter.
    pub fn workspace_width(self) -> f32 {
        self.width - self.sidebar_width() - SCROLLBAR_GUTTER
    }

    /// `main`'s padding: top, sides and bottom.
    pub fn main_padding(self) -> (f32, f32, f32) {
        if self.compact() {
            (26., 20., 50.)
        } else if self.narrow() {
            (36., 25., 64.)
        } else {
            (36., 38., 64.)
        }
    }

    /// `main`'s content width: at most 1180 wide, padding included.
    pub fn content_width(self) -> f32 {
        self.workspace_width().min(1180.) - 2. * self.main_padding().1
    }

    /// `main`'s content height in a window-tall `main` (`height: 100dvh`).
    pub fn content_height(self) -> f32 {
        let (top, _, bottom) = self.main_padding();
        self.height - top - bottom
    }

    /// Page titles drop to the 18px face at 760px (`--font-page-title: 18px`).
    pub fn page_title(self) -> Type {
        if self.compact() { Type::CARD_TITLE } else { Type::PAGE_TITLE }
    }
}

/// Grid columns rounded down to even widths: `round(down, calc((100% - gap) / 2), 2px)`.
pub fn half_column(width: f32, gap: f32) -> f32 {
    (((width - gap) / 2.) / 2.).floor() * 2.
}
