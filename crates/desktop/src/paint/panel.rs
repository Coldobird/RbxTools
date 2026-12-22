//! CSS boxes: outer shadows, background, inset shadows and border.

use super::{
    gradient::css_linear_gradient,
    painted,
    rects::{disjoint, grow, offset, subtract},
};
use crate::design::arrange::Arrange;
use gpui::{div, fill, outline, px, Background, BorderStyle, Bounds, ContentMask, Div, Hsla, IntoElement, ParentElement, Pixels, Rgba, Styled, Window};
use std::{borrow::Cow, cell::Cell, rc::Rc};

/// A hard CSS shadow: `dx dy 0 spread color`.
#[derive(Clone, Copy)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    pub spread: f32,
    pub color: Rgba,
}

pub const fn shadow(dx: f32, dy: f32, spread: f32, color: Rgba) -> Shadow {
    Shadow { dx, dy, spread, color }
}

/// A box's shadows, listed as in CSS: the first is drawn on top.
pub type Shadows = Cow<'static, [Shadow]>;

#[derive(Clone, Copy)]
pub enum Fill {
    Solid(Rgba),
    /// `linear-gradient(angle, from, to)`.
    Gradient(f32, Rgba, Rgba),
}

impl From<Rgba> for Fill {
    fn from(color: Rgba) -> Self {
        Self::Solid(color)
    }
}

/// A box's CSS decoration, painted beneath its children.
#[derive(Clone, Default)]
pub struct Panel {
    background: Option<Fill>,
    border: f32,
    border_color: Option<Rgba>,
    outer: Shadows,
    inset: Shadows,
    /// Receives the padding box when painted, for children that repaint this
    /// background (see [`Veil`]).
    record: Option<Rc<Cell<Bounds<Pixels>>>>,
}

impl Panel {
    pub fn new(background: impl Into<Fill>) -> Self {
        Self { background: Some(background.into()), ..Self::default() }
    }

    pub fn border(self, width: f32, color: Rgba) -> Self {
        Self { border: width, border_color: Some(color), ..self }
    }

    pub fn inset(self, shadows: impl Into<Shadows>) -> Self {
        Self { inset: shadows.into(), ..self }
    }

    pub fn outer(self, shadows: impl Into<Shadows>) -> Self {
        Self { outer: shadows.into(), ..self }
    }

    pub fn record(self, area: Rc<Cell<Bounds<Pixels>>>) -> Self {
        Self { record: Some(area), ..self }
    }

    /// A relatively positioned div that paints this decoration and reserves
    /// the border's width, like a CSS border box.
    pub fn div(self) -> Div {
        self.padded(0., 0.)
    }

    /// [`Panel::div`] with CSS `padding: y x` inside the border.
    pub fn padded(self, y: f32, x: f32) -> Div {
        let border = self.border;
        div().relative().py(px(border + y)).px(px(border + x)).child(painted(move |bounds, window| self.paint(bounds, window)).cover())
    }

    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        for s in self.outer.iter().rev() {
            let area = grow(offset(bounds, s.dx, s.dy), s.spread);
            for part in subtract(area, bounds) {
                window.paint_quad(fill(part, s.color));
            }
        }
        let padding = grow(bounds, -self.border);
        if let Some(record) = &self.record {
            record.set(padding);
        }
        match self.background {
            Some(Fill::Solid(color)) => window.paint_quad(fill(bounds, color)),
            Some(Fill::Gradient(angle, from, to)) => window.paint_quad(fill(bounds, css_linear_gradient(angle, from.into(), to.into(), padding))),
            None => {}
        }
        for s in self.inset.iter().rev() {
            let hole = grow(offset(padding, s.dx, s.dy), -s.spread);
            for part in subtract(padding, hole) {
                window.paint_quad(fill(part, s.color));
            }
        }
        if let (Some(color), true) = (self.border_color, self.border > 0.) {
            window.paint_quad(outline(bounds, color, BorderStyle::Solid).border_widths(px(self.border)));
        }
    }
}

/// CSS `opacity` on a box: paints the backdrop behind it at `1 - opacity`
/// over what the box painted, which is the same blend for opaque layers.
/// The backdrop is a parent [`Panel`]'s background, over the box and its outer shadows.
#[derive(Clone)]
pub struct Veil {
    pub backdrop: Fill,
    /// The backdrop's padding box, from [`Panel::record`].
    pub area: Rc<Cell<Bounds<Pixels>>>,
    pub opacity: f32,
    pub outer: Shadows,
}

impl Veil {
    /// An element to add last to the faded box.
    pub fn element(self) -> impl IntoElement {
        painted(move |bounds, window| {
            let fade = |color: Rgba| Hsla::from(color).opacity(1. - self.opacity);
            let area = self.area.get();
            let background: Background = match self.backdrop {
                Fill::Solid(color) => fade(color).into(),
                Fill::Gradient(angle, from, to) => css_linear_gradient(angle, fade(from), fade(to), area),
            };
            let shadows = self.outer.iter().map(|s| grow(offset(bounds, s.dx, s.dy), s.spread));
            for region in disjoint(shadows.chain([bounds]).collect()) {
                // A gradient is laid out over its own box, so paint that box and mask it.
                let quad = if matches!(self.backdrop, Fill::Gradient(..)) { area } else { region };
                window.with_content_mask(Some(ContentMask { bounds: region }), |window| window.paint_quad(fill(quad, background)));
            }
        })
        .cover()
    }
}
