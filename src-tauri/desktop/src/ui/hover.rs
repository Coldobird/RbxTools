//! Which control the pointer is over, for boxes painted by `Panel`, whose
//! colours GPUI's own `.hover()` styles can't change.

use gpui::{prelude::*, App, Div, Element, ElementId, Global, Stateful};

#[derive(Default)]
struct Hovered {
    id: Option<ElementId>,
    /// The control was rendered since the last frame began.
    shown: bool,
}

impl Global for Hovered {}

/// Forgets a control that left the screen, which never reports the pointer leaving it.
pub fn begin_frame(cx: &mut App) {
    let hovered = cx.default_global::<Hovered>();
    if !std::mem::take(&mut hovered.shown) {
        hovered.id = None;
    }
}

pub fn is_hovered(id: &ElementId, cx: &mut App) -> bool {
    cx.default_global::<Hovered>().id.as_ref() == Some(id)
}

/// Repaints the window when the pointer enters or leaves `element`.
pub fn track_hover(element: Stateful<Div>, cx: &mut App) -> Stateful<Div> {
    let Some(id) = Element::id(&element) else { return element };
    let hovered = cx.default_global::<Hovered>();
    hovered.shown |= hovered.id.as_ref() == Some(&id);
    element.on_hover(move |inside, window, cx| {
        let hovered = cx.default_global::<Hovered>();
        if *inside {
            *hovered = Hovered { id: Some(id.clone()), shown: true };
        } else if hovered.id.as_ref() == Some(&id) {
            hovered.id = None;
        }
        window.refresh();
    })
}
