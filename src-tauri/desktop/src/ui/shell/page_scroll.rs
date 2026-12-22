//! The page scrollbar in the window's 15px gutter: Edge's dark Fluent
//! scrollbar, copied from a capture of the web UI (`color-scheme: dark`).
//! An 18px arrow button at each end, then the track; the 9px thumb lightens
//! under the pointer and while dragged. Arrow clicks scroll 40px, track
//! clicks a page (87.5% of the window), and drags follow the pointer.

use crate::{
    design::{layout::SCROLLBAR_GUTTER, theme::color},
    paint::painted,
};
use gpui::{fill, point, px, size, Bounds, DispatchPhase, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Rgba, ScrollHandle, Styled, Window};
use std::{cell::Cell, rc::Rc};

const BUTTON: f32 = 18.;
const THUMB: f32 = 9.;
/// The thumb's and arrows' left edge in the gutter.
const INSET: f32 = 3.;
const LINE_STEP: f32 = 40.;
const PAGE_STEP: f32 = 0.875;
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

/// The page's scroll position, and a thumb drag's start (pointer y, scroll y).
#[derive(Default)]
pub struct PageScroll {
    pub handle: ScrollHandle,
    drag: Rc<Cell<Option<(f32, f32)>>>,
}

impl PageScroll {
    /// The gutter's scrollbar; nothing while the page fits the window.
    pub fn scrollbar(&self) -> impl IntoElement {
        let handle = self.handle.clone();
        let drag = self.drag.clone();
        painted(move |bounds, window| paint(bounds, &handle, &drag, window)).absolute().top_0().right_0().bottom_0().w(px(SCROLLBAR_GUTTER))
    }
}

/// The thumb's top and length, whole pixels, for a gutter `height` tall.
fn thumb(height: f32, scrolled: f32, max: f32) -> (f32, f32) {
    let track = height - 2. * BUTTON;
    // shortcut: no minimum thumb length; the pages are at most ~3 windows tall.
    let length = (track * height / (height + max)).round().max(2. * CAP.len() as f32);
    (BUTTON + ((track - length) * scrolled / max).round(), length)
}

fn paint(bounds: Bounds<Pixels>, handle: &ScrollHandle, drag: &Rc<Cell<Option<(f32, f32)>>>, window: &mut Window) {
    let max = f32::from(handle.max_offset().y);
    if max <= 0. {
        return;
    }
    let height = f32::from(bounds.size.height);
    let scrolled = -f32::from(handle.offset().y);
    let (top, length) = thumb(height, scrolled, max);
    let local = move |position: Point<Pixels>| (f32::from(position.x - bounds.left()), f32::from(position.y - bounds.top()));
    let on_thumb = move |(x, y): (f32, f32)| (0. ..SCROLLBAR_GUTTER).contains(&x) && (top..top + length).contains(&y);
    let hot = drag.get().is_some() || on_thumb(local(window.mouse_position()));

    window.paint_quad(fill(bounds, TRACK));
    let dot = |window: &mut Window, x: usize, y: f32, coverage: f32, ink: Rgba| {
        if coverage > 0. {
            let origin = point(bounds.left() + px(INSET + x as f32), bounds.top() + px(y));
            window.paint_quad(fill(Bounds::new(origin, size(px(1.), px(1.))), ink.opacity(coverage)));
        }
    };
    for (row, coverage) in ARROW.iter().enumerate() {
        for (x, c) in coverage.iter().enumerate() {
            dot(window, x, 6. + row as f32, *c, INK);
            dot(window, x, height - 7. - row as f32, *c, INK);
        }
    }
    let ink = if hot { INK_HOT } else { INK };
    let caps = CAP.len() as f32;
    for (row, coverage) in CAP.iter().enumerate() {
        for (x, c) in coverage.iter().enumerate() {
            dot(window, x, top + row as f32, *c, ink);
            dot(window, x, top + length - 1. - row as f32, *c, ink);
        }
    }
    let body = Bounds::new(point(bounds.left() + px(INSET), bounds.top() + px(top + caps)), size(px(THUMB), px(length - 2. * caps)));
    window.paint_quad(fill(body, ink));

    let scroll_to = move |handle: &ScrollHandle, y: f32| {
        handle.set_offset(point(px(0.), px(-y.clamp(0., max))));
    };
    let (press_handle, press_drag) = (handle.clone(), drag.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
        if phase != DispatchPhase::Bubble || event.button != MouseButton::Left || !bounds.contains(&event.position) {
            return;
        }
        let (x, y) = local(event.position);
        if on_thumb((x, y)) {
            press_drag.set(Some((y, scrolled)));
        } else if y < BUTTON {
            scroll_to(&press_handle, scrolled - LINE_STEP);
        } else if y >= height - BUTTON {
            scroll_to(&press_handle, scrolled + LINE_STEP);
        } else {
            // shortcut: one page per press; Edge repeats while the button is held.
            let page = height * PAGE_STEP;
            scroll_to(&press_handle, if y < top { scrolled - page } else { scrolled + page });
        }
        window.refresh();
    });
    let (move_handle, move_drag) = (handle.clone(), drag.clone());
    let was_hot = hot;
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        if let Some((from, start)) = move_drag.get() {
            let (_, y) = local(event.position);
            scroll_to(&move_handle, start + (y - from) * max / (height - 2. * BUTTON - length));
            window.refresh();
        } else if on_thumb(local(event.position)) != was_hot {
            window.refresh();
        }
    });
    let up_drag = drag.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, _| {
        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left && up_drag.take().is_some() {
            window.refresh();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::thumb;

    #[test]
    fn thumb_matches_edge() {
        // Edge, 680px window over a 1106px page: 396px from 18 at the top, from 266 at the end.
        assert_eq!(thumb(680., 0., 426.), (18., 396.));
        assert_eq!(thumb(680., 426., 426.), (266., 396.));
    }
}
