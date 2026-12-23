//! Rectangle arithmetic for shadows and fades.

use gpui::{point, px, size, Bounds, Pixels};

pub fn offset(b: Bounds<Pixels>, dx: f32, dy: f32) -> Bounds<Pixels> {
    Bounds { origin: b.origin + point(px(dx), px(dy)), size: b.size }
}

pub fn grow(b: Bounds<Pixels>, by: f32) -> Bounds<Pixels> {
    Bounds {
        origin: b.origin - point(px(by), px(by)),
        size: size(b.size.width + px(2. * by), b.size.height + px(2. * by)).max(&size(px(0.), px(0.))),
    }
}

/// The union of `rects` as rectangles that do not overlap, band by band.
pub fn disjoint(rects: Vec<Bounds<Pixels>>) -> Vec<Bounds<Pixels>> {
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
pub fn subtract(area: Bounds<Pixels>, hole: Bounds<Pixels>) -> Vec<Bounds<Pixels>> {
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
}
