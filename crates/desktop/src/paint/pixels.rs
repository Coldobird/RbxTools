//! Drawing on whole device pixels: sampled shapes, bitmaps and rasters.

use super::{painted, rects::offset, Shadow};
use gpui::{fill, point, px, size, Bounds, Canvas, Corners, Hsla, IntoElement, Pixels, RenderImage, Rgba, Styled, Window};
use image::RgbaImage;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    sync::{Arc, Mutex},
};

/// A layout box rounded to device pixels as Chromium's `PixelSnappedIntRect`:
/// each edge to the nearest pixel.
#[derive(Clone, Copy)]
pub struct Snapped {
    left: i32,
    top: i32,
    pub width: i32,
    pub height: i32,
    pub scale: f32,
}

/// Horizontal runs of equal colour in a box: x, y, length and colour, in device pixels.
type Runs = Rc<Vec<(i32, i32, i32, Hsla)>>;

thread_local! {
    /// Runs per `Snapped::fill` key and box size, so each shape is sampled once, not every frame.
    static RUNS: RefCell<HashMap<u64, Runs>> = RefCell::default();
}

impl Snapped {
    pub fn new(bounds: Bounds<Pixels>, window: &Window) -> Self {
        let scale = window.scale_factor();
        let snap = |edge: Pixels| (f32::from(edge) * scale).round() as i32;
        let (left, top) = (snap(bounds.left()), snap(bounds.top()));
        Self { left, top, width: (snap(bounds.right()) - left).max(1), height: (snap(bounds.bottom()) - top).max(1), scale }
    }

    /// Part of the box in layout units, from device pixels relative to it.
    fn part(&self, x: i32, y: i32, width: i32, height: i32) -> Bounds<Pixels> {
        let at = |v: i32| px(v as f32 / self.scale);
        Bounds { origin: point(at(self.left + x), at(self.top + y)), size: size(at(width), at(height)) }
    }

    fn whole(&self) -> Bounds<Pixels> {
        self.part(0, 0, self.width, self.height)
    }

    /// Fills each horizontal run of equal colour as one quad.
    /// `key` names everything `color_at` reads besides the pixel and the box
    /// size; the runs are cached under it.
    pub fn fill(self, window: &mut Window, key: impl Hash, color_at: impl Fn(i32, i32) -> Option<Hsla>) {
        // Boxes scrolled out of view paint nothing.
        if !window.content_mask().bounds.intersects(&self.whole()) {
            return;
        }
        let mut hasher = DefaultHasher::new();
        (key, self.width, self.height).hash(&mut hasher);
        let runs = RUNS.with_borrow_mut(|cache| {
            // Shapes are few; a long-running app that saw many sizes just starts over.
            if cache.len() > 1024 {
                cache.clear();
            }
            cache.entry(hasher.finish()).or_insert_with(|| Rc::new(self.runs(color_at))).clone()
        });
        for &(x, y, length, color) in runs.iter() {
            window.paint_quad(fill(self.part(x, y, length, 1), color));
        }
    }

    fn runs(&self, color_at: impl Fn(i32, i32) -> Option<Hsla>) -> Vec<(i32, i32, i32, Hsla)> {
        let mut runs: Vec<(i32, i32, i32, Hsla)> = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                let Some(color) = color_at(x, y) else { continue };
                match runs.last_mut() {
                    Some((start, row, length, last)) if (*row, *start + *length, *last) == (y, x, color) => *length += 1,
                    _ => runs.push((x, y, 1, color)),
                }
            }
        }
        runs
    }
}

/// A colour's bits, for cache keys.
pub fn bits(color: Hsla) -> [u32; 4] {
    [color.h, color.s, color.l, color.a].map(f32::to_bits)
}

/// Direct3D's standard 4x MSAA sample positions, in 1/16 pixel from the centre.
/// Chromium rasterizes `crispEdges` SVG with GPU MSAA through ANGLE, so a
/// glyph scaled by a non-integer factor gets these partly covered edge pixels.
const MSAA_4X: [(f32, f32); 4] = [(-2., -6.), (6., -2.), (-6., 2.), (2., 6.)];

/// `color` at the share of a pixel's MSAA samples that `inside` accepts.
pub fn covered(color: Hsla, x: i32, y: i32, inside: impl Fn(f32, f32) -> bool) -> Option<Hsla> {
    let hits = MSAA_4X.iter().filter(|(dx, dy)| inside(x as f32 + 0.5 + dx / 16., y as f32 + 0.5 + dy / 16.)).count();
    (hits > 0).then(|| color.opacity(hits as f32 / 4.))
}

/// A solid box with `clip-path` corners cut at 45 degrees by `cut` pixels;
/// edge pixels the cut crosses are covered by the share of their area inside.
pub fn cut_corner_box(color: Rgba, cut: f32) -> Canvas<()> {
    let color = Hsla::from(color);
    painted(move |bounds, window| {
        let area = Snapped::new(bounds, window);
        let cut = (cut * area.scale).round() as i32;
        area.fill(window, ("cut", bits(color), cut), |x, y| {
            // Distance into the box along the cut's normal, from the nearest corner.
            let (cx, cy) = (x.min(area.width - 1 - x), y.min(area.height - 1 - y));
            let coverage = match (cx + cy + 2 - cut) as f32 {
                d if d <= 0. => return None,
                d if d <= 1. => d * d / 2.,
                d if d < 2. => 1. - (2. - d) * (2. - d) / 2.,
                _ => 1.,
            };
            Some(color.opacity(coverage))
        });
    })
}

/// An element showing a bitmap scaled with nearest-neighbour sampling.
/// `tint` replaces every pixel's colour, keeping its alpha; `shadow` adds a
/// CSS `drop-shadow(dx dy 0 color)` beneath.
pub fn bitmap(image: &'static RgbaImage, width: f32, height: f32, tint: Option<Rgba>, shadow: Option<Shadow>) -> impl IntoElement {
    painted(move |bounds, window| {
        let mut layer = |bounds, tint: Option<Hsla>| {
            let area = Snapped::new(bounds, window);
            let nearest = |at: i32, length: i32, source: u32| (((at as f32 + 0.5) * source as f32 / length as f32) as u32).min(source - 1);
            area.fill(window, ("bitmap", image.as_ptr() as usize, tint.map(bits)), |x, y| {
                let [r, g, b, a] = image.get_pixel(nearest(x, area.width, image.width()), nearest(y, area.height, image.height())).0.map(|c| c as f32 / 255.);
                (a > 0.).then(|| tint.map_or_else(|| Rgba { r, g, b, a }.into(), |tint| tint.opacity(a)))
            });
        };
        if let Some(shadow) = shadow {
            layer(offset(bounds, shadow.dx, shadow.dy), Some(shadow.color.into()));
        }
        layer(bounds, tint.map(Hsla::from));
    })
    .w(px(width))
    .h(px(height))
    .flex_shrink_0()
}

/// An element painted from an image drawn at device resolution, 1:1 so no
/// texture filtering blurs it. `render(w, h)` gives the straight RGBA image
/// for a w x h box; images are cached per size.
pub fn raster(key: &'static str, render: fn(u32, u32) -> RgbaImage) -> Canvas<()> {
    painted(move |bounds, window| {
        let area = Snapped::new(bounds, window);
        let (w, h) = (area.width as u32, area.height as u32);
        let image = {
            // The latest size per key; a resize replaces it.
            type Sized = (u32, u32, Arc<RenderImage>);
            static CACHE: Mutex<BTreeMap<&str, Sized>> = Mutex::new(BTreeMap::new());
            let mut cache = CACHE.lock().unwrap();
            match cache.get(key) {
                Some((cw, ch, image)) if (*cw, *ch) == (w, h) => image.clone(),
                _ => {
                    let mut buffer = render(w, h);
                    // GPUI takes BGRA.
                    buffer.pixels_mut().for_each(|pixel| pixel.0.swap(0, 2));
                    let image = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
                    cache.insert(key, (w, h, image.clone()));
                    image
                }
            }
        };
        let _ = window.paint_image(area.whole(), area.whole(), Corners::default(), image, 0, false);
    })
}
