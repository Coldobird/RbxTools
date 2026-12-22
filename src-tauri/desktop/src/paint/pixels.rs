//! Drawing on whole device pixels: sampled shapes, bitmaps and rasters.

use gpui::{canvas, fill, point, px, size, Bounds, Corners, Hsla, IntoElement, Pixels, RenderImage, Styled, Window};
use image::RgbaImage;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    sync::{Arc, Mutex},
};

/// A solid box with `clip-path` corners cut at 45 degrees by `cut` pixels;
/// edge pixels the cut crosses are covered by the share of their area inside.
pub fn cut_corner_box(color: Hsla, cut: f32) -> gpui::Canvas<()> {
    canvas(|_, _, _| {}, move |bounds, _, window, _| {
        let (device, scale) = snapped(bounds, window);
        let (w, h) = (device.size.width, device.size.height);
        let cut = (cut * scale).round() as i32;
        let coverage = |x: i32, y: i32| {
            // Distance into the box along the cut's normal, from the nearest corner.
            let (cx, cy) = (x.min(w - 1 - x), y.min(h - 1 - y));
            let d = (cx + cy + 2 - cut) as f32;
            if d <= 0. {
                0.
            } else if d >= 2. {
                1.
            } else if d <= 1. {
                d * d / 2.
            } else {
                1. - (2. - d) * (2. - d) / 2.
            }
        };
        paint_runs(window, device, scale, ("cut", bits(color), cut), |x, y| {
            let a = coverage(x, y);
            (a > 0.).then_some(Hsla { a: color.a * a, ..color })
        });
    })
}

/// An element showing a bitmap scaled with nearest-neighbour sampling.
/// `tint` replaces every pixel's colour, keeping its alpha; `shadow` adds a
/// CSS `drop-shadow(dx dy 0 color)` beneath.
pub fn bitmap(
    image: &'static RgbaImage,
    width: f32,
    height: f32,
    tint: Option<Hsla>,
    shadow: Option<(f32, f32, Hsla)>,
) -> impl IntoElement {
    canvas(|_, _, _| {}, move |bounds, _, window, _| {
        let sample = |device: Bounds<i32>, x: i32, y: i32| {
            let sx = ((x as f32 + 0.5) * image.width() as f32 / device.size.width as f32) as u32;
            let sy = ((y as f32 + 0.5) * image.height() as f32 / device.size.height as f32) as u32;
            image.get_pixel(sx.min(image.width() - 1), sy.min(image.height() - 1)).0
        };
        let with_alpha = |color: Hsla, alpha: u8| Hsla { a: color.a * alpha as f32 / 255., ..color };
        if let Some((dx, dy, color)) = shadow {
            let moved = Bounds { origin: bounds.origin + point(px(dx), px(dy)), size: bounds.size };
            let (device, scale) = snapped(moved, window);
            paint_runs(window, device, scale, ("bitmap-shadow", image.as_ptr() as usize, bits(color)), |x, y| {
                let [.., a] = sample(device, x, y);
                (a > 0).then(|| with_alpha(color, a))
            });
        }
        let (device, scale) = snapped(bounds, window);
        paint_runs(window, device, scale, ("bitmap", image.as_ptr() as usize, tint.map(bits)), |x, y| {
            let [r, g, b, a] = sample(device, x, y);
            (a > 0).then(|| match tint {
                Some(tint) => with_alpha(tint, a),
                None => gpui::Rgba { r: r as f32 / 255., g: g as f32 / 255., b: b as f32 / 255., a: a as f32 / 255. }.into(),
            })
        });
    })
    .w(px(width))
    .h(px(height))
    .flex_shrink_0()
}

/// An element painted from an image drawn at device resolution, 1:1 so no
/// texture filtering blurs it. `render(w, h)` gives the straight RGBA image
/// for a w x h box; images are cached per size.
pub fn raster(key: &'static str, render: fn(u32, u32) -> RgbaImage) -> gpui::Canvas<()> {
    canvas(|_, _, _| {}, move |bounds, _, window, _| {
        let (device, scale) = snapped(bounds, window);
        let (w, h) = (device.size.width as u32, device.size.height as u32);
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
        let at = |v: i32| px(v as f32 / scale);
        let logical = Bounds {
            origin: point(at(device.origin.x), at(device.origin.y)),
            size: size(at(device.size.width), at(device.size.height)),
        };
        let _ = window.paint_image(logical, logical, Corners::default(), image, 0, false);
    })
}

/// Direct3D's standard 4x MSAA sample positions, in 1/16 pixel from the centre.
/// Chromium rasterizes `crispEdges` SVG with GPU MSAA through ANGLE, so a
/// glyph scaled by a non-integer factor gets these partly covered edge pixels.
pub const MSAA_4X: [(f32, f32); 4] = [(-2., -6.), (6., -2.), (-6., 2.), (2., 6.)];

/// `color` at the share of a pixel's MSAA samples that `inside` accepts.
pub fn covered(color: Hsla, x: i32, y: i32, inside: impl Fn(f32, f32) -> bool) -> Option<Hsla> {
    let hits = MSAA_4X.iter().filter(|(dx, dy)| inside(x as f32 + 0.5 + dx / 16., y as f32 + 0.5 + dy / 16.)).count();
    (hits > 0).then(|| Hsla { a: color.a * hits as f32 / 4., ..color })
}

/// Rounds a layout box to device pixels as Chromium's `PixelSnappedIntRect`:
/// each edge to the nearest pixel.
pub fn snapped(bounds: Bounds<Pixels>, window: &Window) -> (Bounds<i32>, f32) {
    let scale = window.scale_factor();
    let left = (f32::from(bounds.origin.x) * scale).round() as i32;
    let top = (f32::from(bounds.origin.y) * scale).round() as i32;
    let right = (f32::from(bounds.origin.x + bounds.size.width) * scale).round() as i32;
    let bottom = (f32::from(bounds.origin.y + bounds.size.height) * scale).round() as i32;
    (Bounds { origin: point(left, top), size: size((right - left).max(1), (bottom - top).max(1)) }, scale)
}

/// A colour's bits, for cache keys.
pub fn bits(color: Hsla) -> [u32; 4] {
    [color.h, color.s, color.l, color.a].map(f32::to_bits)
}

/// Horizontal runs of equal colour in a box: x, y, length and colour, in device pixels.
pub type Runs = Rc<Vec<(i32, i32, i32, Hsla)>>;

thread_local! {
    /// Runs per `paint_runs` key and box size, so each shape is sampled once, not every frame.
    static RUNS: RefCell<HashMap<u64, Runs>> = RefCell::default();
}

/// Fills each horizontal run of equal colour as one quad, in device pixels.
/// `key` names everything `color_at` reads besides the pixel and the box
/// size; the runs are cached under it.
pub fn paint_runs(window: &mut Window, device: Bounds<i32>, scale: f32, key: impl Hash, color_at: impl Fn(i32, i32) -> Option<Hsla>) {
    let at = |v: i32| px(v as f32 / scale);
    let logical = Bounds { origin: point(at(device.origin.x), at(device.origin.y)), size: size(at(device.size.width), at(device.size.height)) };
    // Boxes scrolled out of view paint nothing.
    if !window.content_mask().bounds.intersects(&logical) {
        return;
    }
    let mut hasher = DefaultHasher::new();
    (key, device.size.width, device.size.height).hash(&mut hasher);
    let runs = RUNS.with(|cache| {
        let mut cache = cache.borrow_mut();
        // Shapes are few; a long-running app that saw many sizes just starts over.
        if cache.len() > 1024 {
            cache.clear();
        }
        cache
            .entry(hasher.finish())
            .or_insert_with(|| {
                let mut runs = Vec::new();
                for y in 0..device.size.height {
                    let mut run: Option<(i32, Hsla)> = None;
                    for x in 0..=device.size.width {
                        let color = if x < device.size.width { color_at(x, y) } else { None };
                        if run.map(|(_, c)| Some(c)) != Some(color) {
                            if let Some((start, c)) = run {
                                runs.push((start, y, x - start, c));
                            }
                            run = color.map(|c| (x, c));
                        }
                    }
                }
                Rc::new(runs)
            })
            .clone()
    });
    for &(x, y, len, color) in runs.iter() {
        window.paint_quad(fill(
            Bounds { origin: point(at(device.origin.x + x), at(device.origin.y + y)), size: size(at(len), at(1)) },
            color,
        ));
    }
}
