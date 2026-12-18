//! Keyboard focus: Tab order, the `:focus-visible` ring and the dialog's focus trap.
//!
//! Every enabled control gets a lasting focus handle, keyed by its element id,
//! and is recorded in render order within its region. Tab walks the regions in
//! the web page's DOM order; an open dialog keeps Tab inside it (`ModalFrame.tsx`).

use crate::theme::color;
use gpui::{canvas, prelude::*, px, App, Bounds, Div, ElementId, FocusHandle, Global, Stateful, Window};
use std::collections::HashMap;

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
/// `button:focus-visible { outline: 2px solid var(--accent) }`.
const RING: u32 = 0xed7b80;

#[derive(Default)]
pub struct Focusables {
    handles: HashMap<ElementId, FocusHandle>,
    region: Option<Region>,
    /// This frame's controls per region, in render order.
    frame: HashMap<Region, Vec<FocusHandle>>,
}

impl Global for Focusables {}

/// Starts a frame's recording.
pub fn begin_frame(cx: &mut App) {
    let focusables = cx.default_global::<Focusables>();
    focusables.frame.clear();
    focusables.region = None;
}

/// Records the controls rendered from now on under `region`.
pub fn enter(region: Region, cx: &mut App) {
    cx.default_global::<Focusables>().region = Some(region);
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

/// Records a focus handle owned elsewhere, such as a text field's, in tab order.
pub fn register(handle: &FocusHandle, cx: &mut App) {
    let focusables = cx.default_global::<Focusables>();
    if let Some(region) = focusables.region {
        focusables.frame.entry(region).or_default().push(handle.clone());
    }
}

/// Makes `element` a tab stop with the keyboard focus ring.
pub fn focusable(element: Stateful<Div>, cx: &mut App) -> Stateful<Div> {
    let Some(id) = gpui::Element::id(&element) else { return element };
    let handle = handle(&id, cx);
    register(&handle, cx);
    let ring = handle.clone();
    element.track_focus(&handle).child(
        canvas(|_, _, _| {}, move |bounds, _, window, _| paint_ring(&ring, bounds, window))
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
    )
}

/// `.modal-close:focus-visible::after`: a 2px bar 1px above the bottom, 6px in from each side.
pub fn focusable_underlined(element: Stateful<Div>, cx: &mut App) -> Stateful<Div> {
    let Some(id) = gpui::Element::id(&element) else { return element };
    let handle = handle(&id, cx);
    register(&handle, cx);
    let ring = handle.clone();
    element.track_focus(&handle).child(
        canvas(|_, _, _| {}, move |bounds, _, window, _| {
            if ring.is_focused(window) && window.last_input_was_keyboard() {
                let bar = Bounds::new(gpui::point(bounds.left() + px(6.), bounds.bottom() - px(3.)), gpui::size(bounds.size.width - px(12.), px(2.)));
                window.paint_quad(gpui::fill(bar, color(RING)));
            }
        })
        .absolute()
        .top_0()
        .left_0()
        .size_full(),
    )
}

/// The outline: 2px outside the border box, above the control's own shadows.
fn paint_ring(handle: &FocusHandle, bounds: Bounds<gpui::Pixels>, window: &mut Window) {
    if !handle.is_focused(window) || !window.last_input_was_keyboard() {
        return;
    }
    let outer = bounds.dilate(px(2.));
    window.paint_quad(gpui::outline(outer, color(RING), gpui::BorderStyle::Solid).border_widths(px(2.)));
}

/// The controls Tab cycles through now: the dialog's while one is open.
fn cycle(cx: &App) -> Vec<FocusHandle> {
    let focusables = cx.global::<Focusables>();
    let region = |r: Region| focusables.frame.get(&r).cloned().unwrap_or_default();
    match focusables.frame.get(&Region::Dialog) {
        Some(dialog) if !dialog.is_empty() => dialog.clone(),
        _ => ORDER.iter().flat_map(|&r| region(r)).collect(),
    }
}

/// Moves focus to the next (or previous) control, wrapping around.
pub fn step(forward: bool, window: &mut Window, cx: &mut App) {
    if !cx.has_global::<Focusables>() {
        return;
    }
    let focused = window.focused(cx);
    // The test panel's keys are left alone by the dialog's trap (`ignoreFocusFrom`).
    let in_panel = cx.global::<Focusables>().frame.get(&Region::Panel).is_some_and(|p| p.iter().any(|h| Some(h) == focused.as_ref()));
    let controls = if in_panel { ORDER.iter().flat_map(|r| cx.global::<Focusables>().frame.get(r).cloned().unwrap_or_default()).collect() } else { cycle(cx) };
    if controls.is_empty() {
        return;
    }
    let at = focused.as_ref().and_then(|f| controls.iter().position(|h| h == f));
    let next = match (at, forward) {
        (Some(i), true) => (i + 1) % controls.len(),
        (Some(i), false) => (i + controls.len() - 1) % controls.len(),
        (None, true) => 0,
        (None, false) => controls.len() - 1,
    };
    window.focus(&controls[next], cx);
}

/// Focus for a dialog: its close button when it opens, the previous control when it closes.
#[derive(Default)]
pub struct DialogFocus {
    open: bool,
    previous: Option<FocusHandle>,
}

impl DialogFocus {
    pub fn update(&mut self, open: bool, close_id: &str, window: &mut Window, cx: &mut App) {
        if open == self.open {
            return;
        }
        self.open = open;
        if open {
            self.previous = window.focused(cx);
            let close = handle(&ElementId::Name(close_id.to_owned().into()), cx);
            window.focus(&close, cx);
        } else if let Some(previous) = self.previous.take() {
            window.focus(&previous, cx);
        }
    }
}
