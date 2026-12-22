//! Keyboard focus: Tab order, the `:focus-visible` ring and the dialog's focus trap.
//!
//! Every enabled control gets a lasting focus handle, keyed by its element id,
//! and is recorded in render order within its region. Tab walks the regions in
//! the web page's DOM order; an open dialog keeps Tab inside it (`ModalFrame.tsx`).

use super::scroll::Scroller;
use crate::{
    design::theme::{colors, Arrange},
    paint::painted,
};
use gpui::{prelude::*, px, App, Bounds, Div, ElementId, FocusHandle, Global, Pixels, Rgba, Stateful, Window};
use std::{cell::Cell, collections::HashMap, rc::Rc};

/// Where a control sits, in the web page's DOM order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Region {
    Panel,
    Sidebar,
    Page,
    Toasts,
    Dialog,
}

const ORDER: [Region; 4] = [Region::Panel, Region::Sidebar, Region::Page, Region::Toasts];
/// `button:focus-visible { outline: 2px solid var(--accent); outline-offset: 4px }`.
const RING: Rgba = colors::ACCENT;

/// A control on screen this frame.
#[derive(Clone)]
struct Control {
    handle: FocusHandle,
    /// The area it scrolls with.
    scroller: Option<Scroller>,
    /// Where it was painted.
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

#[derive(Default)]
pub struct Focusables {
    handles: HashMap<ElementId, FocusHandle>,
    region: Option<Region>,
    scroller: Option<Scroller>,
    /// This frame's controls per region, in render order.
    frame: HashMap<Region, Vec<Control>>,
}

impl Global for Focusables {}

/// Starts a frame's recording.
pub fn begin_frame(cx: &mut App) {
    let focusables = cx.default_global::<Focusables>();
    focusables.frame.clear();
    (focusables.region, focusables.scroller) = (None, None);
}

/// Records the controls rendered from now on under `region`.
pub fn enter(region: Region, cx: &mut App) {
    cx.default_global::<Focusables>().region = Some(region);
}

/// Records the controls rendered from now on as scrolling with `scroller`.
pub fn scrolls_with(scroller: Option<&Scroller>, cx: &mut App) {
    cx.default_global::<Focusables>().scroller = scroller.cloned();
}

/// The area the focused control scrolls with.
pub fn focused_scroller(window: &Window, cx: &App) -> Option<Scroller> {
    let focused = window.focused(cx)?;
    cx.global::<Focusables>().frame.values().flatten().find(|control| control.handle == focused)?.scroller.clone()
}

/// A lasting handle for `id`.
pub fn handle(id: &ElementId, cx: &mut App) -> FocusHandle {
    if let Some(handle) = cx.default_global::<Focusables>().handles.get(id) {
        return handle.clone();
    }
    let handle = cx.focus_handle().tab_stop(true);
    cx.global_mut::<Focusables>().handles.insert(id.clone(), handle.clone());
    handle
}

/// Records a focus handle owned elsewhere, such as a text field's, in tab
/// order. The cell takes the control's place on screen, once it is painted.
pub fn register(handle: &FocusHandle, cx: &mut App) -> Rc<Cell<Bounds<Pixels>>> {
    let focusables = cx.default_global::<Focusables>();
    let bounds = Rc::<Cell<Bounds<Pixels>>>::default();
    if let Some(region) = focusables.region {
        let control = Control { handle: handle.clone(), scroller: focusables.scroller.clone(), bounds: bounds.clone() };
        focusables.frame.entry(region).or_default().push(control);
    }
    bounds
}

/// Makes `element` a tab stop with the keyboard focus ring.
pub fn focusable(element: Stateful<Div>, cx: &mut App) -> Stateful<Div> {
    with_indicator(element, cx, paint_ring)
}

/// `.modal-close:focus-visible::after`: a 2px bar 1px above the bottom, 6px in from each side.
pub fn focusable_underlined(element: Stateful<Div>, cx: &mut App) -> Stateful<Div> {
    with_indicator(element, cx, |ring, bounds, window| {
        if ring.is_focused(window) && window.last_input_was_keyboard() {
            let bar = Bounds::new(gpui::point(bounds.left() + px(6.), bounds.bottom() - px(3.)), gpui::size(bounds.size.width - px(12.), px(2.)));
            window.paint_quad(gpui::fill(bar, RING));
        }
    })
}

/// Makes `element` a tab stop whose focus `paint` draws over it.
fn with_indicator(element: Stateful<Div>, cx: &mut App, paint: fn(&FocusHandle, Bounds<Pixels>, &mut Window)) -> Stateful<Div> {
    let Some(id) = gpui::Element::id(&element) else { return element };
    let handle = handle(&id, cx);
    let place = register(&handle, cx);
    let element = element.track_focus(&handle);
    let indicator = painted(move |bounds, window| {
        place.set(bounds);
        paint(&handle, bounds, window);
    });
    element.child(indicator.cover())
}

/// The outline, 4px outside the border box, above the control's own shadows.
fn paint_ring(handle: &FocusHandle, bounds: Bounds<Pixels>, window: &mut Window) {
    if !handle.is_focused(window) || !window.last_input_was_keyboard() {
        return;
    }
    let outer = bounds.dilate(px(6.));
    window.paint_quad(gpui::outline(outer, RING, gpui::BorderStyle::Solid).border_widths(px(2.)));
}

/// Moves focus to the next (or previous) control, wrapping around: through the
/// open dialog's, or else through every region's.
pub fn step(forward: bool, window: &mut Window, cx: &mut App) {
    let focused = window.focused(cx);
    let frame = &cx.default_global::<Focusables>().frame;
    let region = |region: Region| frame.get(&region).map_or(&[][..], Vec::as_slice);
    let has_focus = |control: &Control| Some(&control.handle) == focused.as_ref();
    // The test panel's keys are left alone by the dialog's trap (`ignoreFocusFrom`).
    let trapped = !region(Region::Dialog).is_empty() && !region(Region::Panel).iter().any(has_focus);
    let controls: Vec<&Control> = if trapped { region(Region::Dialog).iter().collect() } else { ORDER.iter().flat_map(|&r| region(r)).collect() };
    if controls.is_empty() {
        return;
    }
    let next = match (controls.iter().position(|control| has_focus(control)), forward) {
        (Some(at), true) => (at + 1) % controls.len(),
        (Some(at), false) => (at + controls.len() - 1) % controls.len(),
        (None, true) => 0,
        (None, false) => controls.len() - 1,
    };
    let next = controls[next].clone();
    if let Some(scroller) = &next.scroller {
        scroller.reveal(next.bounds.get());
    }
    window.focus(&next.handle, cx);
}

/// Focus for a dialog: its close button when it opens, the previous control when it closes.
#[derive(Default)]
pub struct DialogFocus {
    open: bool,
    previous: Option<FocusHandle>,
}

impl DialogFocus {
    pub fn update(&mut self, open: bool, close_id: &'static str, window: &mut Window, cx: &mut App) {
        if open == self.open {
            return;
        }
        self.open = open;
        if open {
            self.previous = window.focused(cx);
            let close = handle(&close_id.into(), cx);
            window.focus(&close, cx);
        } else if let Some(previous) = self.previous.take() {
            window.focus(&previous, cx);
        }
    }
}
