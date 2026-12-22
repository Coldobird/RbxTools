//! Cards, and the backdrop faded controls inside them need.

use crate::{
    design::theme::*,
    paint::{shadow, Fill, Panel, Shadow},
};
use gpui::{Bounds, Pixels, Rgba};
use std::{cell::Cell, rc::Rc};

/// `.control-card`'s `linear-gradient(120deg, #88424d, #65303d)`.
pub const CARD_FILL: Fill = Fill::Gradient(120., color(0x88424d), color(0x65303d));

/// A parent box's background, for faded controls inside it (see [`crate::paint::Veil`]).
#[derive(Clone)]
pub struct Backdrop {
    pub fill: Fill,
    pub area: Rc<Cell<Bounds<Pixels>>>,
}

impl Backdrop {
    pub fn new(fill: impl Into<Fill>) -> Self {
        Self { fill: fill.into(), area: Rc::default() }
    }

    /// A card over this backdrop, recording its area for the faded controls inside.
    pub fn card(&self, border_color: Rgba) -> Panel {
        card_panel(self.fill, border_color).record(self.area.clone())
    }
}

/// `.control-card, .tool-card, .modal` (pocket-theme.css): a 3px border over
/// two inset rings, a dark outer ring and a hard drop shadow.
pub fn card_panel(background: Fill, border_color: Rgba) -> Panel {
    const INSET: &[Shadow] = &[shadow(0., 0., 3., color(0x994d57)), shadow(0., 0., 6., color(0x763945))];
    const OUTER: &[Shadow] = &[shadow(0., 0., 3., color(0x24131c)), shadow(5., 6., 0., colors::DROP_SHADOW)];
    Panel::new(background).border(3., border_color).inset(INSET).outer(OUTER)
}
