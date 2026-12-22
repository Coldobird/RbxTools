//! Icons: glyphs as elements, in every colour and state the app shows them.

use super::{
    glyph::Glyph,
    painted,
    pixels::{bits, covered, Snapped},
    rects::offset,
    Shadow,
};
use crate::design::arrange::Arrange;
use gpui::{Bounds, Hsla, IntoElement, Pixels, Rgba, Window};
use std::cell::LazyCell;

/// An element `side` pixels square showing `glyph` in `color`.
pub fn icon(glyph: Glyph, side: f32, color: Rgba) -> impl IntoElement {
    rotated_icon(glyph, side, color, 0.)
}

/// [`icon`] turned by `degrees` about its centre (`transform: rotate()`).
pub fn rotated_icon(glyph: Glyph, side: f32, color: Rgba, degrees: f32) -> impl IntoElement {
    painted(move |bounds, window| paint_glyph(glyph, bounds, color.into(), degrees, window)).square(side)
}

/// [`icon`] with a CSS `drop-shadow(dx dy 0 color)` beneath.
pub fn shadowed_icon(glyph: Glyph, side: f32, color: Rgba, shadow: Shadow) -> impl IntoElement {
    painted(move |bounds, window| {
        paint_glyph(glyph, offset(bounds, shadow.dx, shadow.dy), shadow.color.into(), 0., window);
        paint_glyph(glyph, bounds, color.into(), 0., window);
    })
    .square(side)
}

/// [`icon`] in the inherited text colour (`fill="currentColor"`), so hover and
/// pressed text colours recolour it.
pub fn current_icon(glyph: Glyph, side: f32) -> impl IntoElement {
    painted(move |bounds, window| paint_glyph(glyph, bounds, window.text_style().color, 0., window)).square(side)
}

/// [`current_icon`] inside a `.ui-label`, whose `#pixel-type` filter
/// (`feFuncA type="discrete" tableValues="0 1"`) makes each pixel's coverage
/// fully on from one half up, else off.
pub fn label_icon(glyph: Glyph, side: f32) -> impl IntoElement {
    painted(move |bounds, window| {
        let color = window.text_style().color;
        let edges = LazyCell::new(|| glyph.edges());
        let area = Snapped::new(bounds, window);
        let to_grid = to_grid(glyph.grid, area);
        area.fill(window, ("label", glyph.path, glyph.grid, bits(color)), |x, y| {
            let sampled = covered(color, x, y, |x, y| edges.contains(to_grid(x, y)))?;
            (sampled.a >= color.a * 0.5).then_some(color)
        });
    })
    .square(side)
}

/// `IconSpinner`: four 7px blocks on the 24 grid, each at `opacity[i]`.
pub fn spinner(side: f32, color: Rgba, opacity: [f32; 4]) -> impl IntoElement {
    let color = Hsla::from(color);
    painted(move |bounds, window| {
        let area = Snapped::new(bounds, window);
        let to_grid = to_grid(24, area);
        let blocks = [(2., 2.), (15., 2.), (15., 15.), (2., 15.)];
        area.fill(window, ("spinner", bits(color), opacity.map(f32::to_bits)), |x, y| {
            // The blocks never share a pixel's samples, so each pixel takes the one it touches.
            blocks.iter().zip(opacity).find_map(|(&(bx, by), opacity)| {
                covered(color.opacity(opacity), x, y, |x, y| {
                    let (x, y) = to_grid(x, y);
                    (bx..bx + 7.).contains(&x) && (by..by + 7.).contains(&y)
                })
            })
        });
    })
    .square(side)
}

/// Paints a glyph over its snapped box, each device pixel covered by the
/// samples that, turned back by `degrees` about the box centre, fall inside.
fn paint_glyph(glyph: Glyph, bounds: Bounds<Pixels>, color: Hsla, degrees: f32, window: &mut Window) {
    // Only a shape's first frame at a size needs its edges.
    let edges = LazyCell::new(|| glyph.edges());
    let area = Snapped::new(bounds, window);
    let to_grid = to_grid(glyph.grid, area);
    let (cx, cy) = (area.width as f32 / 2., area.height as f32 / 2.);
    let (sin, cos) = (-degrees).to_radians().sin_cos();
    area.fill(window, ("glyph", glyph.path, glyph.grid, bits(color), degrees.to_bits()), |x, y| {
        covered(color, x, y, |x, y| {
            let (dx, dy) = (x - cx, y - cy);
            edges.contains(to_grid(dx * cos - dy * sin + cx, dx * sin + dy * cos + cy))
        })
    });
}

/// Turns device pixels in `area` into units of a glyph's grid. Multiplying
/// first keeps samples that land exactly on an edge on a browser's side of it.
fn to_grid(grid: u32, area: Snapped) -> impl Fn(f32, f32) -> (f32, f32) {
    let (grid, width, height) = (grid as f32, area.width as f32, area.height as f32);
    move |x, y| (x * grid / width, y * grid / height)
}
