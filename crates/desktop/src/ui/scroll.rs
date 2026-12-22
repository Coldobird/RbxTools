//! Scrolling areas: their scrollbar's mouse, the scrolling keys, and bringing
//! a control Tab reached into view.

use super::focus;
use crate::paint::painted;
use gpui::{point, px, Action, App, Bounds, Canvas, DispatchPhase, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollHandle, Window};
use std::{cell::Cell, rc::Rc};

/// An arrow key's or a scrollbar arrow's step.
const LINE: f32 = 40.;
/// A page, as a share of the visible height.
const PAGE: f32 = 0.875;
/// Room kept around a control scrolled into view (`scroll-padding-block`).
const REVEAL: Pixels = px(12.);

/// A scrolling key.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = rbx_tools, no_json)]
pub enum Scroll {
    Lines(f32),
    Pages(f32),
    Start,
    End,
}

pub fn bind_keys(cx: &mut App) {
    // Space presses the focused control, so unlike in a browser it never scrolls.
    cx.bind_keys([
        KeyBinding::new("up", Scroll::Lines(-1.), None),
        KeyBinding::new("down", Scroll::Lines(1.), None),
        KeyBinding::new("pageup", Scroll::Pages(-1.), None),
        KeyBinding::new("pagedown", Scroll::Pages(1.), None),
        KeyBinding::new("home", Scroll::Start, None),
        KeyBinding::new("end", Scroll::End, None),
    ]);
}

/// A scrolling area's position, and a thumb drag's start (pointer y, scroll y).
#[derive(Clone, Default)]
pub struct Scroller {
    pub handle: ScrollHandle,
    drag: Rc<Cell<Option<(f32, f32)>>>,
}

/// How a scrollbar looks: its box is `width` wide at its area's right edge.
pub struct Look {
    pub width: f32,
    /// The arrow buttons' height, or 0 without them.
    pub button: f32,
    pub min_thumb: f32,
    /// Paints the bar with the thumb at `(top, length)`, lit while hovered or dragged.
    pub paint: fn(Bounds<Pixels>, (f32, f32), bool, &mut Window),
}

impl Look {
    /// The thumb's top and length, whole pixels, for a bar `height` tall.
    pub fn thumb(&self, height: f32, scrolled: f32, max: f32) -> (f32, f32) {
        let track = height - 2. * self.button;
        let length = (track * height / (height + max)).round().max(self.min_thumb);
        (self.button + ((track - length) * scrolled / max).round(), length)
    }
}

impl Scroller {
    fn max(&self) -> f32 {
        f32::from(self.handle.max_offset().y)
    }

    fn scrolled(&self) -> f32 {
        -f32::from(self.handle.offset().y)
    }

    fn scroll_to(&self, y: f32) {
        self.handle.set_offset(point(px(0.), px(-y.clamp(0., self.max()))));
    }

    pub fn scroll(&self, by: &Scroll) {
        let height = f32::from(self.handle.bounds().size.height);
        self.scroll_to(match by {
            Scroll::Lines(lines) => self.scrolled() + lines * LINE,
            Scroll::Pages(pages) => self.scrolled() + pages * height * PAGE,
            Scroll::Start => 0.,
            Scroll::End => self.max(),
        });
    }

    /// Scrolls just enough to show a control last painted at `bounds`.
    pub fn reveal(&self, bounds: Bounds<Pixels>) {
        let view = self.handle.bounds();
        let (above, below) = (view.top() + REVEAL - bounds.top(), bounds.bottom() - (view.bottom() - REVEAL));
        if above > px(0.) {
            self.scroll_to(self.scrolled() - f32::from(above));
        } else if below > px(0.) {
            self.scroll_to(self.scrolled() + f32::from(below));
        }
    }

    /// The scrollbar; nothing while the content fits. Place it over the area's right edge.
    pub fn bar(&self, look: &'static Look) -> Canvas<()> {
        let scroller = self.clone();
        painted(move |bounds, window| scroller.paint(bounds, look, window))
    }

    fn paint(self, bounds: Bounds<Pixels>, look: &'static Look, window: &mut Window) {
        let max = self.max();
        if max <= 0. {
            return;
        }
        let height = f32::from(bounds.size.height);
        let scrolled = self.scrolled();
        let (top, length) = look.thumb(height, scrolled, max);
        let y_in = move |position: Point<Pixels>| f32::from(position.y - bounds.top());
        let on_thumb = move |position: Point<Pixels>| bounds.contains(&position) && (top..top + length).contains(&y_in(position));
        let hot = self.drag.get().is_some() || on_thumb(window.mouse_position());
        (look.paint)(bounds, (top, length), hot, window);

        let scroller = self.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
            if phase != DispatchPhase::Bubble || event.button != MouseButton::Left || !bounds.contains(&event.position) {
                return;
            }
            // shortcut: one step per press; Edge repeats while the button is held.
            match y_in(event.position) {
                y if on_thumb(event.position) => scroller.drag.set(Some((y, scrolled))),
                y if y < look.button => scroller.scroll(&Scroll::Lines(-1.)),
                y if y >= height - look.button => scroller.scroll(&Scroll::Lines(1.)),
                y => scroller.scroll(&Scroll::Pages(if y < top { -1. } else { 1. })),
            }
            window.refresh();
        });
        let scroller = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            if let Some((from, start)) = scroller.drag.get() {
                let travel = height - 2. * look.button - length;
                scroller.scroll_to(start + (y_in(event.position) - from) * max / travel.max(1.));
                window.refresh();
            } else if on_thumb(event.position) != hot {
                window.refresh();
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, _| {
            if phase == DispatchPhase::Bubble && event.button == MouseButton::Left && self.drag.take().is_some() {
                window.refresh();
            }
        });
    }
}

/// Carries out a scrolling key on the focused control's area, else on the first of `areas` that can scroll.
pub fn on_key(by: &Scroll, areas: &[&Scroller], window: &mut Window, cx: &mut App) {
    let focused = focus::focused_scroller(window, cx);
    if let Some(area) = focused.iter().chain(areas.iter().copied()).find(|area| area.max() > 0.) {
        area.scroll(by);
        window.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::Look;

    #[test]
    fn the_thumb_matches_edge() {
        // Edge, 680px window over a 1106px page: 396px from 18 at the top, from 266 at the end.
        let page = Look { width: 15., button: 18., min_thumb: 8., paint: |_, _, _, _| {} };
        assert_eq!(page.thumb(680., 0., 426.), (18., 396.));
        assert_eq!(page.thumb(680., 426., 426.), (266., 396.));
    }

    #[test]
    fn a_long_list_keeps_a_thumb_to_grab() {
        let list = Look { width: 12., button: 0., min_thumb: 18., paint: |_, _, _, _| {} };
        assert_eq!(list.thumb(200., 10_000., 10_000.), (182., 18.));
    }
}
