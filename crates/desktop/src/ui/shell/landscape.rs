//! The night landscape behind every page (`.pocket-landscape`): the bundled
//! 384x256 art scaled to `cover` its box, anchored centre bottom, sampled
//! nearest-neighbour (`pixelated`), and faded in from the top by
//! `mask-image: linear-gradient(transparent, #000 28%)`.

use crate::{
    design::{assets, theme::colors},
    paint::raster,
};
use gpui::{px, IntoElement, Rgba, Styled};
use image::RgbaImage;

/// The layer for a window `viewport_height` tall: `min(78vh, 820px)` high.
pub fn layer(viewport_height: f32) -> impl IntoElement {
    raster("landscape", render).absolute().left_0().right_0().bottom_0().h(px((viewport_height * 0.78).min(820.)))
}

fn page_rgb() -> [u8; 3] {
    let Rgba { r, g, b, .. } = colors::PAGE;
    [r, g, b].map(|c| (c * 255.).round() as u8)
}

/// The layer at w x h device pixels, composited onto the page colour so it is opaque.
fn render(w: u32, h: u32) -> RgbaImage {
    let art = assets::landscape();
    let (wf, hf) = (w as f32, h as f32);
    let scale = (wf / art.width() as f32).max(hf / art.height() as f32);
    let left = (wf - art.width() as f32 * scale) / 2.;
    let top = hf - art.height() as f32 * scale;
    // Each output column and row samples one art column and row.
    let columns: Vec<u32> = (0..w).map(|x| (((x as f32 + 0.5 - left) / scale) as u32).min(art.width() - 1)).collect();
    let page = page_rgb();
    let mut out = vec![0u8; w as usize * h as usize * 4];
    let stride = w as usize * 4;
    let mut previous: Option<(u32, f32)> = None;
    for y in 0..h {
        let sy = (((y as f32 + 0.5 - top) / scale) as u32).min(art.height() - 1);
        let mask = ((y as f32 + 0.5) / hf / 0.28).clamp(0., 1.);
        let row = y as usize * stride;
        if previous == Some((sy, mask)) {
            // Below the fade, rows of one art row repeat.
            out.copy_within(row - stride..row, row);
            continue;
        }
        previous = Some((sy, mask));
        for (x, &sx) in columns.iter().enumerate() {
            let [r, g, b, a] = art.get_pixel(sx, sy).0;
            let alpha = mask * a as f32 / 255.;
            let mix = |c: u8, under: u8| (c as f32 * alpha + under as f32 * (1. - alpha)).round() as u8;
            out[row + x * 4..row + x * 4 + 4].copy_from_slice(&[mix(r, page[0]), mix(g, page[1]), mix(b, page[2]), 255]);
        }
    }
    RgbaImage::from_raw(w, h, out).expect("buffer matches its size")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each pixel straight from the `cover` + mask formula, as the rows must give.
    fn pixel(w: u32, h: u32, x: u32, y: u32) -> [u8; 4] {
        let art = assets::landscape();
        let (wf, hf) = (w as f32, h as f32);
        let scale = (wf / art.width() as f32).max(hf / art.height() as f32);
        let sx = (((x as f32 + 0.5 - (wf - art.width() as f32 * scale) / 2.) / scale) as u32).min(art.width() - 1);
        let sy = (((y as f32 + 0.5 - (hf - art.height() as f32 * scale)) / scale) as u32).min(art.height() - 1);
        let [r, g, b, a] = art.get_pixel(sx, sy).0;
        let alpha = ((y as f32 + 0.5) / hf / 0.28).clamp(0., 1.) * a as f32 / 255.;
        let page = page_rgb();
        let mix = |c: u8, under: u8| (c as f32 * alpha + under as f32 * (1. - alpha)).round() as u8;
        [mix(r, page[0]), mix(g, page[1]), mix(b, page[2]), 255]
    }

    #[test]
    fn rows_match_the_formula() {
        for (w, h) in [(890, 530), (1601, 640), (500, 820)] {
            let image = render(w, h);
            for (x, y, got) in image.enumerate_pixels() {
                assert_eq!(got.0, pixel(w, h, x, y), "{w}x{h} at {x},{y}");
            }
        }
    }
}
