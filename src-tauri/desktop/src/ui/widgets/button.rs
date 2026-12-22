//! Buttons in the shared styles, and what makes any element act as one.

use super::{nudged, Backdrop};
use crate::{
    app::RbxApp,
    design::theme::*,
    paint::{current_icon, label, shadow, Fill, Glyph, Panel, Shadow, Veil},
    ui::focus,
};
use gpui::{div, prelude::*, px, AnyElement, ClickEvent, Context, CursorStyle, Div, ElementId, SharedString, Stateful};

/// `button:disabled { opacity: .62 }`.
pub const DISABLED_OPACITY: f32 = 0.62;

/// A button's look in each state.
pub struct ButtonStyle {
    pub background: u32,
    pub hover_background: u32,
    pub text: u32,
    pub hover_text: u32,
    pub border: f32,
    pub border_color: u32,
    pub inset: &'static [(f32, f32, f32, u32)],
    pub outer: &'static [(f32, f32, f32, u32)],
    pub padding: (f32, f32),
    pub min_height: f32,
}

impl ButtonStyle {
    /// The button's box, lit while `hover`.
    pub fn panel(&self, hover: bool) -> Panel {
        Panel {
            background: Some(Fill::Solid(color(if hover { self.hover_background } else { self.background }))),
            border: self.border,
            border_color: Some(color(self.border_color)),
            inset: shadows(self.inset),
            outer: shadows(self.outer),
            ..Default::default()
        }
    }
}

/// `.primary-button` (and `.secondary-button` outside dialogs).
pub const PRIMARY: ButtonStyle = ButtonStyle {
    background: 0xc75260,
    hover_background: 0xde6670,
    text: 0xffe1ca,
    hover_text: 0xffe1ca,
    border: 3.,
    border_color: 0xed9090,
    inset: &[(-3., -3., 0., 0x963848), (2., 2., 0., 0xf09a95)],
    outer: &[(0., 0., 3., 0x2c1520), (3., 5., 0., 0x211019)],
    padding: (10., 15.),
    min_height: 50.,
};

/// `.primary-button.amber-button`: resuming a paused network.
pub const AMBER: ButtonStyle = ButtonStyle {
    background: 0x97654a,
    hover_background: 0xa36d50,
    text: 0xfff1d4,
    hover_text: 0xfff5df,
    border_color: 0xf3c08b,
    ..PRIMARY
};

/// `.modal .secondary-button`.
pub const MODAL_SECONDARY: ButtonStyle = ButtonStyle {
    background: 0x512733,
    border_color: 0xa8535c,
    inset: &[(2., 2., 0., 0x79404b)],
    outer: &[(2., 3., 0., 0x190e15)],
    ..PRIMARY
};

/// `.small-button`. Its base-stylesheet hover darkens it.
pub const SMALL: ButtonStyle = ButtonStyle {
    background: 0xa14856,
    hover_background: 0x563038,
    text: 0xffe1cc,
    hover_text: 0xffe1cc,
    border: 2.,
    border_color: 0xd97b82,
    inset: &[],
    outer: &[],
    padding: (9., 11.),
    min_height: 0.,
};

/// `.toast .toast-action`.
pub const TOAST_ACTION: ButtonStyle = ButtonStyle { padding: (5., 8.), ..SMALL };

fn shadows(list: &[(f32, f32, f32, u32)]) -> Vec<Shadow> {
    list.iter().map(|&(dx, dy, spread, c)| shadow(dx, dy, spread, color(c))).collect()
}

/// A text button in one of the shared styles.
#[allow(clippy::too_many_arguments)]
pub fn button(
    id: &'static str,
    style: &ButtonStyle,
    text_label: impl Into<SharedString>,
    enabled: bool,
    hovered: Option<&'static str>,
    backdrop: &Backdrop,
    cx: &mut Context<RbxApp>,
    on_click: impl Fn(&mut RbxApp, &mut Context<RbxApp>) + 'static,
) -> Stateful<Div> {
    icon_button(id, style, None, text_label, enabled, hovered, backdrop, cx, on_click)
}

/// A shared-style button with artwork before its label.
#[allow(clippy::too_many_arguments)]
pub fn icon_button(
    id: &'static str,
    style: &ButtonStyle,
    leading: Option<AnyElement>,
    text_label: impl Into<SharedString>,
    enabled: bool,
    hovered: Option<&'static str>,
    backdrop: &Backdrop,
    cx: &mut Context<RbxApp>,
    on_click: impl Fn(&mut RbxApp, &mut Context<RbxApp>) + 'static,
) -> Stateful<Div> {
    let hover = enabled && hovered == Some(id);
    let element = text(style.panel(hover).div(), Type::BODY)
        .id(ElementId::Name(id.into()))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(9.))
        .min_h(px(style.min_height))
        .py(px(style.padding.0 + style.border))
        .px(px(style.padding.1 + style.border))
        .text_color(color(if hover { style.hover_text } else { style.text }))
        .children(leading)
        .child(label(text_label));
    let element = fade_when_disabled(element, enabled, backdrop, shadows(style.outer));
    clickable(track_hover(element, id, cx), enabled, cx, on_click)
}

/// `.text-button`: an optional icon (glyph and size) and a label, without a box.
pub fn text_button(
    id: &'static str,
    glyph: Option<(Glyph, f32)>,
    words: &'static str,
    enabled: bool,
    backdrop: &Backdrop,
    cx: &mut Context<RbxApp>,
    on_click: impl Fn(&mut RbxApp, &mut Context<RbxApp>) + 'static,
) -> Stateful<Div> {
    let element = div()
        .id(ElementId::Name(id.into()))
        .relative()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_color(color(0xf3b4ab))
        .children(glyph.map(|(glyph, size)| current_icon(glyph, size)))
        .child(nudged(label(words)));
    clickable(fade_when_disabled(element, enabled, backdrop, vec![]), enabled, cx, on_click)
}

/// Reports hover changes of the element `id` to the app.
pub fn track_hover(element: Stateful<Div>, id: &'static str, cx: &mut Context<RbxApp>) -> Stateful<Div> {
    element.on_hover(cx.listener(move |app, hovered: &bool, _, cx| {
        app.hovered = if *hovered { Some(id) } else { app.hovered.filter(|h| *h != id) };
        cx.notify();
    }))
}

/// Clickable while `enabled`: pointer cursor, pressed nudge and `on_click`;
/// otherwise the not-allowed cursor and no response.
pub fn clickable(
    element: Stateful<Div>,
    enabled: bool,
    cx: &mut Context<RbxApp>,
    on_click: impl Fn(&mut RbxApp, &mut Context<RbxApp>) + 'static,
) -> Stateful<Div> {
    if !enabled {
        return element.cursor(CursorStyle::OperationNotAllowed);
    }
    clickable_unfocused(focus::focusable(element, cx), true, cx, on_click)
}

/// [`clickable`] for a control that already made itself focusable.
pub fn clickable_unfocused(
    element: Stateful<Div>,
    enabled: bool,
    cx: &mut Context<RbxApp>,
    on_click: impl Fn(&mut RbxApp, &mut Context<RbxApp>) + 'static,
) -> Stateful<Div> {
    if !enabled {
        return element.cursor(CursorStyle::OperationNotAllowed);
    }
    // `button:not(:disabled):active { transform: translateY(1px) }`
    element.cursor_pointer().active(|style| style.top(px(1.))).on_click(cx.listener(move |app, _: &ClickEvent, _, cx| on_click(app, cx)))
}

/// Adds the disabled fade over everything the control painted.
pub fn fade_when_disabled(element: Stateful<Div>, enabled: bool, backdrop: &Backdrop, outer: Vec<Shadow>) -> Stateful<Div> {
    if enabled {
        return element;
    }
    element.child(Veil { backdrop: backdrop.fill, area: backdrop.area.clone(), opacity: DISABLED_OPACITY, outer }.element())
}
