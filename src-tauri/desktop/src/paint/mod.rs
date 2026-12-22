//! Drawing the web UI's CSS exactly where GPUI's own styles differ.
//!
//! - Pixel glyphs and bitmaps: Chromium snaps an SVG root or `<img>` to whole
//!   device pixels, then fills each pixel whose centre is inside the shape
//!   (`crispEdges`) or samples the nearest source pixel (`pixelated`).
//! - Boxes: CSS paints outer shadows, background, inset shadows and border, in
//!   that order, with gradients sized to the padding box. [`Panel`] does that.

pub mod gradient;
pub mod glyph;
pub mod icon;
pub mod panel;
pub mod paragraph;
pub mod pixels;
pub mod rects;

pub use glyph::Glyph;
pub use icon::{current_icon, icon, label_icon, rotated_icon, shadowed_icon, spinner};
pub use panel::{shadow, Fill, Panel, Shadow, Shadows, Veil};
pub use paragraph::{label, paragraph, path};
pub use pixels::{bitmap, cut_corner_box, raster};

use gpui::{canvas, Bounds, Canvas, Pixels, Window};

/// An element that only draws, in the box its styles give it.
pub fn painted(draw: impl FnOnce(Bounds<Pixels>, &mut Window) + 'static) -> Canvas<()> {
    canvas(|_, _, _| {}, move |bounds, _, window, _| draw(bounds, window))
}
