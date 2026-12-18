//! The night landscape behind every page (`.pocket-landscape`): the bundled
//! 384x256 art scaled to `cover` its box, anchored centre bottom, sampled
//! nearest-neighbour (`pixelated`), and faded in from the top by
//! `mask-image: linear-gradient(transparent, #000 28%)`.

use crate::{assets, paint::raster, theme::colors};
use gpui::{px, IntoElement, Styled};

/// The layer for a window `viewport_height` tall: `min(78vh, 820px)` high.
pub fn layer(viewport_height: f32) -> impl IntoElement {
    raster("landscape", pixel).absolute().left_0().right_0().bottom_0().h(px((viewport_height * 0.78).min(820.)))
}

fn pixel(w: u32, h: u32, x: u32, y: u32) -> [u8; 4] {
    let art = assets::landscape();
    let (w, h) = (w as f32, h as f32);
    let scale = (w / art.width() as f32).max(h / art.height() as f32);
    let left = (w - art.width() as f32 * scale) / 2.;
    let top = h - art.height() as f32 * scale;
    let sx = (((x as f32 + 0.5 - left) / scale) as u32).min(art.width() - 1);
    let sy = (((y as f32 + 0.5 - top) / scale) as u32).min(art.height() - 1);
    let [r, g, b, a] = art.get_pixel(sx, sy).0;
    let mask = ((y as f32 + 0.5) / h / 0.28).clamp(0., 1.);
    // Composite onto the page colour here, so the layer is opaque.
    let alpha = mask * a as f32 / 255.;
    let page = colors::PAGE.to_be_bytes();
    let mix = |c: u8, under: u8| (c as f32 * alpha + under as f32 * (1. - alpha)).round() as u8;
    [mix(r, page[1]), mix(g, page[2]), mix(b, page[3]), 255]
}
