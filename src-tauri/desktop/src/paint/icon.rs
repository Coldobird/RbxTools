//! Icons: glyphs as elements, in every colour and state the app shows them.

use super::{
    glyph::Glyph,
    pixels::{bits, covered, paint_runs, snapped},
    rects::offset,
};
use gpui::{canvas, px, Bounds, Hsla, IntoElement, Pixels, Styled, Window};

/// An element `size` pixels square showing `glyph` in `color`.
pub fn icon(glyph: Glyph, size_px: f32, color: Hsla) -> impl IntoElement {
    shadowed_icon(glyph, size_px, color, None)
}

/// [`icon`] with a CSS `drop-shadow(dx dy 0 color)` beneath.
pub fn shadowed_icon(glyph: Glyph, size_px: f32, color: Hsla, shadow: Option<(f32, f32, Hsla)>) -> impl IntoElement {
    canvas(|_, _, _| {}, move |bounds, _, window, _| {
        let layers = shadow.map(|(dx, dy, c)| (offset(bounds, dx, dy), c)).into_iter().chain([(bounds, color)]);
        for (bounds, color) in layers {
            paint_glyph(glyph, bounds, color, 0., window);
        }
    })
    .size(px(size_px))
    .flex_shrink_0()
}

/// [`icon`] in the inherited text colour (`fill="currentColor"`), so hover and
/// pressed text colours recolour it.
pub fn current_icon(glyph: Glyph, size_px: f32) -> impl IntoElement {
    canvas(|_, _, _| {}, move |bounds, _, window, _| {
        let color = window.text_style().color;
        paint_glyph(glyph, bounds, color, 0., window)
    })
    .size(px(size_px))
    .flex_shrink_0()
}

/// [`current_icon`] inside a `.ui-label`, whose `#pixel-type` filter
/// (`feFuncA type="discrete" tableValues="0 1"`) makes each pixel's coverage
/// fully on from one half up, else off.
pub fn label_icon(glyph: Glyph, size_px: f32) -> impl IntoElement {
    canvas(|_, _, _| {}, move |bounds, _, window, _| {
        let color = window.text_style().color;
        let edges = glyph.edges();
        let (device, scale) = snapped(bounds, window);
        let (w, h) = (device.size.width as f32, device.size.height as f32);
        paint_runs(window, device, scale, ("label", glyph.path, glyph.grid, bits(color)), |x, y| {
            let sampled = covered(color, x, y, |sx, sy| edges.winding(sx * glyph.grid as f32 / w, sy * glyph.grid as f32 / h) != 0)?;
            (sampled.a >= color.a * 0.5).then_some(color)
        });
    })
    .size(px(size_px))
    .flex_shrink_0()
}

/// [`icon`] turned by `degrees` about its centre (`transform: rotate()`).
pub fn rotated_icon(glyph: Glyph, size_px: f32, color: Hsla, degrees: f32) -> impl IntoElement {
    canvas(|_, _, _| {}, move |bounds, _, window, _| paint_glyph(glyph, bounds, color, degrees, window))
        .size(px(size_px))
        .flex_shrink_0()
}

/// `IconSpinner`: four 7px blocks on the 24 grid, each at `opacity[i]`.
pub fn spinner(size_px: f32, color: Hsla, opacity: [f32; 4]) -> impl IntoElement {
    canvas(|_, _, _| {}, move |bounds, _, window, _| {
        let (device, scale) = snapped(bounds, window);
        let (w, h) = (device.size.width as f32, device.size.height as f32);
        let blocks = [(2., 2.), (15., 2.), (15., 15.), (2., 15.)];
        paint_runs(window, device, scale, ("spinner", bits(color), opacity.map(f32::to_bits)), |x, y| {
            // The blocks never share a pixel's samples, so each pixel takes the one it touches.
            blocks.iter().enumerate().find_map(|(block, &(bx, by))| {
                let lit = Hsla { a: color.a * opacity[block], ..color };
                covered(lit, x, y, |sx, sy| {
                    let (gx, gy) = (sx * 24. / w, sy * 24. / h);
                    (bx..bx + 7.).contains(&gx) && (by..by + 7.).contains(&gy)
                })
            })
        });
    })
    .size(px(size_px))
    .flex_shrink_0()
}

/// Paints a glyph over its snapped box, each device pixel covered by the
/// samples that, turned back by `degrees` about the box centre, fall inside.
fn paint_glyph(glyph: Glyph, bounds: Bounds<Pixels>, color: Hsla, degrees: f32, window: &mut Window) {
    let edges = glyph.edges();
    let (device, scale) = snapped(bounds, window);
    let (w, h) = (device.size.width as f32, device.size.height as f32);
    let (sin, cos) = (-degrees).to_radians().sin_cos();
    paint_runs(window, device, scale, ("glyph", glyph.path, glyph.grid, bits(color), degrees.to_bits()), |x, y| {
        covered(color, x, y, |sx, sy| {
            let (dx, dy) = (sx - w / 2., sy - h / 2.);
            let (gx, gy) = (dx * cos - dy * sin + w / 2., dx * sin + dy * cos + h / 2.);
            edges.winding(gx * glyph.grid as f32 / w, gy * glyph.grid as f32 / h) != 0
        })
    });
}
