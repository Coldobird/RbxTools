//! CSS gradients as GPUI backgrounds.

use gpui::{linear_color_stop, linear_gradient, Background, Bounds, Hsla, Pixels};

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

#[cfg(test)]
mod tests {
    use super::*;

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
