//! Controls shared by every page and dialog, with the web UI's hover, pressed
//! and disabled looks.

mod button;
mod card;
mod heading;
mod status_icon;
pub mod text_field;

pub use button::*;
pub use card::*;
pub use heading::*;
pub use status_icon::*;

use gpui::{div, prelude::*, px, Div};

/// A `.ui-label` beside artwork: its letters sit 1px low to centre their ink.
pub fn nudged(element: impl IntoElement) -> Div {
    div().relative().top(px(1.)).child(element)
}
