//! Cards, and the backdrop faded controls inside them need.

use crate::{
    design::theme::*,
    paint::{shadow, Fill, Panel},
};
use gpui::{Bounds, Pixels};
use std::{cell::Cell, rc::Rc};

/// A parent box's background, for faded controls inside it (see [`Veil`]).
#[derive(Clone)]
pub struct Backdrop {
    pub fill: Fill,
    pub area: Rc<Cell<Bounds<Pixels>>>,
}

impl Backdrop {
    pub fn new(fill: Fill) -> Self {
        Self { fill, area: Rc::default() }
    }

    /// A card over this backdrop, recording its area for the faded controls inside.
    pub fn card(&self, border_color: u32) -> Panel {
        Panel { record: Some(self.area.clone()), ..card_panel(self.fill, border_color) }
    }
}

/// `.control-card`'s `linear-gradient(120deg, #88424d, #65303d)`.
pub fn card_fill() -> Fill {
    Fill::Gradient(120., color(0x88424d), color(0x65303d))
}

/// `.control-card, .tool-card, .modal` (pocket-theme.css): a 3px border over
/// two inset rings, a dark outer ring and a hard drop shadow.
pub fn card_panel(background: Fill, border_color: u32) -> Panel {
    Panel {
        background: Some(background),
        border: 3.,
        border_color: Some(color(border_color)),
        inset: vec![shadow(0., 0., 3., color(0x994d57)), shadow(0., 0., 6., color(0x763945))],
        outer: vec![shadow(0., 0., 3., color(0x24131c)), shadow(5., 6., 0., color(0x190e15))],
        ..Default::default()
    }
}
