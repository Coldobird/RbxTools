//! CSS boxes: outer shadows, background, inset shadows and border.

use super::{
    gradient::css_linear_gradient,
    rects::{disjoint, grow, offset, subtract},
};
use gpui::{canvas, div, fill, outline, px, Background, BorderStyle, Bounds, ContentMask, Div, Hsla, IntoElement, ParentElement, Pixels, Styled, Window};
use std::{cell::Cell, rc::Rc};

/// A hard CSS box shadow: `dx dy 0 spread color`.
#[derive(Clone, Copy)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    pub spread: f32,
    pub color: Hsla,
}

pub fn shadow(dx: f32, dy: f32, spread: f32, color: Hsla) -> Shadow {
    Shadow { dx, dy, spread, color }
}

#[derive(Clone, Copy)]
pub enum Fill {
    Solid(Hsla),
    /// `linear-gradient(angle, from, to)`.
    Gradient(f32, Hsla, Hsla),
}

/// A box's CSS decoration, painted beneath its children.
#[derive(Clone, Default)]
pub struct Panel {
    pub background: Option<Fill>,
    pub border: f32,
    pub border_color: Option<Hsla>,
    /// Listed as in CSS: the first is drawn on top.
    pub outer: Vec<Shadow>,
    pub inset: Vec<Shadow>,
    /// Receives the padding box when painted, for children that repaint this
    /// background (see [`Veil`]).
    pub record: Option<Rc<Cell<Bounds<Pixels>>>>,
}

impl Panel {
    /// A relatively positioned div that paints this decoration and reserves
    /// the border's width, like a CSS border box.
    pub fn div(self) -> Div {
        let border = self.border;
        div().relative().p(px(border)).child(
            canvas(|_, _, _| {}, move |bounds, _, window, _| self.paint(bounds, window))
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
        )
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
            Some(Fill::Gradient(angle, from, to)) => {
                window.paint_quad(fill(bounds, css_linear_gradient(angle, from, to, padding)))
            }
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
    pub outer: Vec<Shadow>,
}

impl Veil {
    /// An element to add last to the faded box.
    pub fn element(self) -> impl IntoElement {
        canvas(|_, _, _| {}, move |bounds, _, window, _| {
            let alpha = 1. - self.opacity;
            let fade = |c: Hsla| Hsla { a: c.a * alpha, ..c };
            let area = self.area.get();
            let background: Background = match self.backdrop {
                Fill::Solid(c) => fade(c).into(),
                Fill::Gradient(angle, from, to) => css_linear_gradient(angle, fade(from), fade(to), area),
            };
            let painted = std::iter::once(bounds).chain(self.outer.iter().map(|s| grow(offset(bounds, s.dx, s.dy), s.spread)));
            for region in disjoint(painted.collect()) {
                // A gradient is laid out over its own box, so paint that box and mask it.
                let quad = if matches!(self.backdrop, Fill::Gradient(..)) { area } else { region };
                window.with_content_mask(Some(ContentMask { bounds: region }), |window| {
                    window.paint_quad(fill(quad, background));
                });
            }
        })
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}
