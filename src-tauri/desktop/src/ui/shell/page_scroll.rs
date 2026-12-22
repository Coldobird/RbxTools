//! The page scrollbar in the window's 15px gutter: Edge's dark Fluent
//! scrollbar, copied from a capture of the web UI (`color-scheme: dark`).
//! An 18px arrow button at each end, then the track; the 9px thumb lightens
//! under the pointer and while dragged.

use crate::{
    design::{layout::SCROLLBAR_GUTTER, theme::color},
    ui::scroll::Look,
};
use gpui::{fill, point, px, size, Bounds, Pixels, Rgba, Window};

const THUMB: f32 = 9.;
/// The thumb's and arrows' left edge in the gutter.
const INSET: f32 = 3.;
const TRACK: Rgba = color(0x2c2c2c);
const INK: Rgba = color(0x9f9f9f);
const INK_HOT: Rgba = color(0xd1d1d1);

/// The up arrow's coverage, 9 wide from row 6; the down arrow mirrors it
/// from 12px above the bottom.
const ARROW: [[f32; 9]; 6] = [
    [0., 0., 0., 0.626, 1., 0.626, 0., 0., 0.],
    [0., 0., 0.383, 1., 1., 1., 0.383, 0., 0.],
    [0., 0.087, 0.948, 1., 1., 1., 0.948, 0.087, 0.],
    [0., 0.748, 1., 1., 1., 1., 1., 0.748, 0.],
    [0.383, 1., 1., 1., 1., 1., 1., 1., 0.383],
    [0.383, 1., 1., 1., 1., 1., 1., 1., 0.383],
];
/// The thumb's top rows' coverage (the bottom mirrors them); rows below are full.
const CAP: [[f32; 9]; 4] = [
    [0., 0., 0.530, 0.896, 1., 0.896, 0.530, 0., 0.],
    [0., 0.765, 1., 1., 1., 1., 1., 0.765, 0.],
    [0.530, 1., 1., 1., 1., 1., 1., 1., 0.530],
    [0.896, 1., 1., 1., 1., 1., 1., 1., 0.896],
];

pub const PAGE_LOOK: Look = Look { width: SCROLLBAR_GUTTER, button: 18., min_thumb: 2. * CAP.len() as f32, paint };

fn paint(bounds: Bounds<Pixels>, (top, length): (f32, f32), hot: bool, window: &mut Window) {
    window.paint_quad(fill(bounds, TRACK));
    // Paints `rows` down from `first`, and mirrored up from `last`.
    let mut mirrored = |rows: &[[f32; 9]], first: f32, last: f32, ink: Rgba| {
        for (row, coverage) in rows.iter().enumerate() {
            for (x, coverage) in coverage.iter().enumerate().filter(|(_, coverage)| **coverage > 0.) {
                for y in [first + row as f32, last - row as f32] {
                    let origin = point(bounds.left() + px(INSET + x as f32), bounds.top() + px(y));
                    window.paint_quad(fill(Bounds::new(origin, size(px(1.), px(1.))), ink.opacity(*coverage)));
                }
            }
        }
    };
    let ink = if hot { INK_HOT } else { INK };
    mirrored(&ARROW, 6., f32::from(bounds.size.height) - 7., INK);
    mirrored(&CAP, top, top + length - 1., ink);
    let caps = CAP.len() as f32;
    let body = Bounds::new(point(bounds.left() + px(INSET), bounds.top() + px(top + caps)), size(px(THUMB), px(length - 2. * caps)));
    window.paint_quad(fill(body, ink));
}
