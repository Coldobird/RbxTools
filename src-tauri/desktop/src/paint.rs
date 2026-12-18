//! Drawing the web UI's CSS exactly where GPUI's own styles differ.
//!
//! - Pixel glyphs and bitmaps: Chromium snaps an SVG root or `<img>` to whole
//!   device pixels, then fills each pixel whose centre is inside the shape
//!   (`crispEdges`) or samples the nearest source pixel (`pixelated`).
//! - Boxes: CSS paints outer shadows, background, inset shadows and border, in
//!   that order, with gradients sized to the padding box. [`Panel`] does that.

use gpui::{
    canvas, div, fill, linear_color_stop, linear_gradient, outline, point, px, size, Background, Bounds,
    BorderStyle, Div, Hsla, IntoElement, ParentElement, Pixels, Styled, Window,
};
use gpui::{ContentMask, Corners, RenderImage};
use image::RgbaImage;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    sync::{Arc, Mutex},
};

/// A shape made of axis-aligned SVG path data on a square grid.
#[derive(Clone, Copy)]
pub struct Glyph {
    pub grid: u32,
    pub path: &'static str,
}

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

/// Direct3D's standard 4x MSAA sample positions, in 1/16 pixel from the centre.
/// Chromium rasterizes `crispEdges` SVG with GPU MSAA through ANGLE, so a
/// glyph scaled by a non-integer factor gets these partly covered edge pixels.
const MSAA_4X: [(f32, f32); 4] = [(-2., -6.), (6., -2.), (-6., 2.), (2., 6.)];

/// `color` at the share of a pixel's MSAA samples that `inside` accepts.
fn covered(color: Hsla, x: i32, y: i32, inside: impl Fn(f32, f32) -> bool) -> Option<Hsla> {
    let hits = MSAA_4X.iter().filter(|(dx, dy)| inside(x as f32 + 0.5 + dx / 16., y as f32 + 0.5 + dy / 16.)).count();
    (hits > 0).then(|| Hsla { a: color.a * hits as f32 / 4., ..color })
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

/// An element painted from a per-pixel function at device resolution, drawn
/// 1:1 so no texture filtering blurs it. `pixel(w, h, x, y)` gives straight
/// RGBA for device pixel (x, y) of a w x h box; images are cached per size.
pub fn raster(key: &'static str, pixel: fn(u32, u32, u32, u32) -> [u8; 4]) -> gpui::Canvas<()> {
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
                    let buffer = RgbaImage::from_fn(w, h, |x, y| {
                        let [r, g, b, a] = pixel(w, h, x, y);
                        image::Rgba([b, g, r, a])
                    });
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

/// Rounds a layout box to device pixels as Chromium's `PixelSnappedIntRect`:
/// each edge to the nearest pixel.
fn snapped(bounds: Bounds<Pixels>, window: &Window) -> (Bounds<i32>, f32) {
    let scale = window.scale_factor();
    let left = (f32::from(bounds.origin.x) * scale).round() as i32;
    let top = (f32::from(bounds.origin.y) * scale).round() as i32;
    let right = (f32::from(bounds.origin.x + bounds.size.width) * scale).round() as i32;
    let bottom = (f32::from(bounds.origin.y + bounds.size.height) * scale).round() as i32;
    (Bounds { origin: point(left, top), size: size((right - left).max(1), (bottom - top).max(1)) }, scale)
}

/// A colour's bits, for cache keys.
fn bits(color: Hsla) -> [u32; 4] {
    [color.h, color.s, color.l, color.a].map(f32::to_bits)
}

/// Horizontal runs of equal colour in a box: x, y, length and colour, in device pixels.
type Runs = Rc<Vec<(i32, i32, i32, Hsla)>>;

thread_local! {
    /// Runs per `paint_runs` key and box size, so each shape is sampled once, not every frame.
    static RUNS: RefCell<HashMap<u64, Runs>> = RefCell::default();
}

/// Fills each horizontal run of equal colour as one quad, in device pixels.
/// `key` names everything `color_at` reads besides the pixel and the box
/// size; the runs are cached under it.
fn paint_runs(window: &mut Window, device: Bounds<i32>, scale: f32, key: impl Hash, color_at: impl Fn(i32, i32) -> Option<Hsla>) {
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

/// The vertical edges of a glyph's path, for nonzero winding tests.
struct Edges(Vec<(f32, f32, f32)>);

impl Glyph {
    fn edges(&self) -> Edges {
        let mut edges = Vec::new();
        let mut tokens = Tokens(self.path);
        let (mut start, mut at) = ((0., 0.), (0., 0.));
        let mut command = 'M';
        while let Some(token) = tokens.next_command_or_number() {
            if let Token::Command(next) = token {
                command = next;
                if command.eq_ignore_ascii_case(&'z') {
                    if at.0 == start.0 && at.1 != start.1 {
                        edges.push((at.0, at.1, start.1));
                    }
                    debug_assert!(at.0 == start.0 || at.1 == start.1, "glyph paths must be axis-aligned");
                    at = start;
                    continue;
                }
                continue;
            }
            let Token::Number(value) = token else { unreachable!() };
            let relative = command.is_ascii_lowercase();
            match command.to_ascii_uppercase() {
                'M' => {
                    let y = tokens.number();
                    at = if relative { (at.0 + value, at.1 + y) } else { (value, y) };
                    start = at;
                    // Further pairs after a moveto are linetos.
                    command = if relative { 'l' } else { 'L' };
                }
                'L' => {
                    let y = tokens.number();
                    let to = if relative { (at.0 + value, at.1 + y) } else { (value, y) };
                    debug_assert!(to.0 == at.0 || to.1 == at.1, "glyph paths must be axis-aligned");
                    if to.0 == at.0 && to.1 != at.1 {
                        edges.push((at.0, at.1, to.1));
                    }
                    at = to;
                }
                'H' => at.0 = if relative { at.0 + value } else { value },
                'V' => {
                    let y = if relative { at.1 + value } else { value };
                    edges.push((at.0, at.1, y));
                    at.1 = y;
                }
                other => panic!("unsupported glyph path command {other}"),
            }
        }
        Edges(edges)
    }
}

impl Edges {
    /// The nonzero winding number of a ray from (x, y) towards +x.
    fn winding(&self, x: f32, y: f32) -> i32 {
        self.0
            .iter()
            .filter(|(ex, ..)| *ex > x)
            .map(|&(_, y0, y1)| {
                if y0 <= y && y < y1 {
                    1
                } else if y1 <= y && y < y0 {
                    -1
                } else {
                    0
                }
            })
            .sum()
    }
}

enum Token {
    Command(char),
    Number(f32),
}

struct Tokens<'a>(&'a str);

impl Tokens<'_> {
    fn next_command_or_number(&mut self) -> Option<Token> {
        self.0 = self.0.trim_start_matches([' ', ',', '\n']);
        let first = self.0.chars().next()?;
        if first.is_ascii_alphabetic() {
            self.0 = &self.0[1..];
            return Some(Token::Command(first));
        }
        let end = self.0[1..].find(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(self.0.len(), |i| i + 1);
        let (number, rest) = self.0.split_at(end);
        self.0 = rest;
        Some(Token::Number(number.parse().expect("bad number in glyph path")))
    }

    fn number(&mut self) -> f32 {
        match self.next_command_or_number() {
            Some(Token::Number(value)) => value,
            _ => panic!("glyph path is missing a coordinate"),
        }
    }
}

/// A CSS `linear-gradient(angle, from, to)` over `bounds`, as a GPUI background.
///
/// GPUI scales the direction by the box's aspect ratio and measures along its
/// longer side; CSS keeps the angle and uses a line of `|W sin a| + |H cos a|`.
/// This picks the GPUI angle and stops that give CSS's colour at every point.
pub fn css_linear_gradient(angle_deg: f32, from: Hsla, to: Hsla, bounds: Bounds<Pixels>) -> Background {
    let (angle, start, span) = gradient_geometry(angle_deg, f32::from(bounds.size.width), f32::from(bounds.size.height));
    linear_gradient(angle, linear_color_stop(from, start), linear_color_stop(to, start + span))
}

/// GPUI's angle, first stop and stop span for a CSS gradient over `w` x `h`.
fn gradient_geometry(angle_deg: f32, w: f32, h: f32) -> (f32, f32, f32) {
    let theta = angle_deg.to_radians();
    let css_length = (w * theta.sin()).abs() + (h * theta.cos()).abs();
    let phi = (h * theta.sin()).atan2(w * theta.cos());
    let (dx, dy) = if w > h { (phi.sin(), -phi.cos() * h / w) } else { (phi.sin() * w / h, -phi.cos()) };
    let extent = if dx.abs() > dy.abs() { w } else { h };
    let span = css_length / extent;
    (phi.to_degrees().rem_euclid(360.), 0.5 - span / 2., span)
}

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

fn offset(b: Bounds<Pixels>, dx: f32, dy: f32) -> Bounds<Pixels> {
    Bounds { origin: b.origin + point(px(dx), px(dy)), size: b.size }
}

fn grow(b: Bounds<Pixels>, by: f32) -> Bounds<Pixels> {
    Bounds {
        origin: b.origin - point(px(by), px(by)),
        size: size(b.size.width + px(2. * by), b.size.height + px(2. * by)).max(&size(px(0.), px(0.))),
    }
}

/// The union of `rects` as rectangles that do not overlap, band by band.
fn disjoint(rects: Vec<Bounds<Pixels>>) -> Vec<Bounds<Pixels>> {
    let mut ys: Vec<Pixels> = rects.iter().flat_map(|r| [r.top(), r.bottom()]).collect();
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
    ys.dedup();
    let mut parts = Vec::new();
    for band in ys.windows(2) {
        let (top, bottom) = (band[0], band[1]);
        let mut spans: Vec<(Pixels, Pixels)> =
            rects.iter().filter(|r| r.top() <= top && r.bottom() >= bottom).map(|r| (r.left(), r.right())).collect();
        spans.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let mut merged: Vec<(Pixels, Pixels)> = Vec::new();
        for (left, right) in spans {
            match merged.last_mut() {
                Some(last) if left <= last.1 => last.1 = last.1.max(right),
                _ => merged.push((left, right)),
            }
        }
        parts.extend(merged.into_iter().map(|(l, r)| Bounds { origin: point(l, top), size: size(r - l, bottom - top) }));
    }
    parts
}

/// `area` minus `hole`, as up to four rectangles.
fn subtract(area: Bounds<Pixels>, hole: Bounds<Pixels>) -> Vec<Bounds<Pixels>> {
    let (l, t, r, b) = (area.left(), area.top(), area.right(), area.bottom());
    let hl = hole.left().clamp(l, r);
    let hr = hole.right().clamp(l, r);
    let ht = hole.top().clamp(t, b);
    let hb = hole.bottom().clamp(t, b);
    if hl >= hr || ht >= hb {
        return vec![area];
    }
    let rect = |l: Pixels, t: Pixels, r: Pixels, b: Pixels| Bounds { origin: point(l, t), size: size(r - l, b - t) };
    [rect(l, t, r, ht), rect(l, hb, r, b), rect(l, ht, hl, hb), rect(hr, ht, r, hb)]
        .into_iter()
        .filter(|part| part.size.width > px(0.) && part.size.height > px(0.))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disjoint_covers_a_ring_and_its_offset_copy_once() {
        let b = |l: f32, t: f32, w: f32, h: f32| Bounds { origin: point(px(l), px(t)), size: size(px(w), px(h)) };
        let parts = disjoint(vec![b(0., 0., 10., 10.), b(-3., -3., 16., 16.), b(3., 5., 10., 10.)]);
        let area: f32 = parts.iter().map(|p| f32::from(p.size.width) * f32::from(p.size.height)).sum();
        // The offset box (3..13, 5..15) overlaps the ring (-3..13, -3..13) in 10 x 8.
        let overlap = 10. * 8.;
        assert_eq!(area, 256. + 100. - overlap);
    }

    #[test]
    fn plus_glyph_fills_its_cross_at_native_size() {
        let edges = crate::icons::PLUS.edges();
        let inside = |x: u32, y: u32| edges.winding(x as f32 + 0.5, y as f32 + 0.5) != 0;
        assert!(inside(11, 5) && inside(5, 11) && inside(11, 11));
        assert!(!inside(5, 5) && !inside(19, 19) && !inside(3, 11));
    }

    #[test]
    fn pause_glyph_keeps_its_holes() {
        let edges = crate::icons::PAUSE.edges();
        let inside = |x: f32, y: f32| edges.winding(x, y) != 0;
        assert!(inside(4.5, 4.5) && inside(12.5, 4.5));
        assert!(!inside(6.5, 10.5) && !inside(14.5, 10.5), "the bars are outlines with hollow centres");
    }

    /// Replays GPUI's D3D11 gradient shader (`background_color`, tag 1)
    /// against the CSS gradient position at points across the box.
    #[test]
    fn css_gradient_matches_css_at_every_point() {
        let css = |angle: f32, w: f32, h: f32, x: f32, y: f32| {
            let t = angle.to_radians();
            let length = (w * t.sin()).abs() + (h * t.cos()).abs();
            (((x - w / 2.) * t.sin() - (y - h / 2.) * t.cos()) / length + 0.5).clamp(0., 1.)
        };
        let gpui = |angle: f32, start: f32, span: f32, w: f32, h: f32, x: f32, y: f32| {
            let r = (angle.rem_euclid(360.) - 90.).to_radians();
            let (mut dx, mut dy) = (r.cos(), r.sin());
            if w > h { dy *= h / w } else { dx *= w / h }
            let extent = if dx.abs() > dy.abs() { w } else { h };
            let length = (dx * dx + dy * dy).sqrt();
            let g = (dx / (length * extent * span), dy / (length * extent * span), (0.5 - start) / span);
            ((x - w / 2.) * g.0 + (y - h / 2.) * g.1 + g.2).clamp(0., 1.)
        };
        for (angle, w, h) in [(110., 254., 854.), (120., 372., 284.), (0., 200., 100.), (90., 200., 100.), (30., 100., 300.)] {
            let (gpui_angle, start, span) = gradient_geometry(angle, w, h);
            for (fx, fy) in [(0., 0.), (1., 1.), (0.25, 0.75), (0.9, 0.1), (0.5, 0.5)] {
                let (x, y) = (fx * w, fy * h);
                let (want, got) = (css(angle, w, h, x, y), gpui(gpui_angle, start, span, w, h, x, y));
                assert!((want - got).abs() < 1e-4, "{angle}deg {w}x{h} at ({x}, {y}): CSS {want}, GPUI {got}");
            }
        }
    }
}
