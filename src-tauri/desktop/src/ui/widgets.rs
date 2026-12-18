//! Controls shared by every page and dialog: buttons, status icons and
//! labels, with the web UI's hover, pressed and disabled looks.

use super::{controller::now_ms, RbxApp};
use crate::{
    icons,
    model::views::StatusIcon,
    paint::{icon, rotated_icon, shadow, spinner, Fill, Panel, Shadow, Veil},
    paragraph::label,
    theme::*,
};
use gpui::{
    div, prelude::*, px, AnyElement, Bounds, ClickEvent, Context, CursorStyle, Div, ElementId, Pixels, SharedString, Stateful,
};
use std::{cell::Cell, rc::Rc};

/// `button:disabled { opacity: .62 }`.
pub const DISABLED_OPACITY: f32 = 0.62;

/// A parent box's background, for faded controls inside it (see [`Veil`]).
#[derive(Clone)]
pub struct Backdrop {
    pub fill: Fill,
    pub area: Rc<Cell<Bounds<Pixels>>>,
}

impl Backdrop {
    pub fn new(fill: Fill) -> Self {
        Self { fill, area: Rc::default() }
    }
}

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
    super::focus::focusable(element, cx)
        .cursor_pointer()
        // `button:not(:disabled):active { transform: translateY(1px) }`
        .active(|style| style.top(px(1.)))
        .on_click(cx.listener(move |app, _: &ClickEvent, _, cx| on_click(app, cx)))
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
    element.cursor_pointer().active(|style| style.top(px(1.))).on_click(cx.listener(move |app, _: &ClickEvent, _, cx| on_click(app, cx)))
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
    let panel = Panel {
        background: Some(Fill::Solid(color(if hover { style.hover_background } else { style.background }))),
        border: style.border,
        border_color: Some(color(style.border_color)),
        inset: shadows(style.inset),
        outer: shadows(style.outer),
        ..Default::default()
    };
    let element = text(panel.div(), Type::BODY)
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

/// Adds the disabled fade over everything the control painted.
pub fn fade_when_disabled(element: Stateful<Div>, enabled: bool, backdrop: &Backdrop, outer: Vec<Shadow>) -> Stateful<Div> {
    if enabled {
        return element;
    }
    element.child(Veil { backdrop: backdrop.fill, area: backdrop.area.clone(), opacity: DISABLED_OPACITY, outer }.element())
}

/// A `.ui-label` beside artwork: its letters sit 1px low to centre their ink.
pub fn nudged(element: impl IntoElement) -> Div {
    div().relative().top(px(1.)).child(element)
}

/// `pixel-spinner-chase`: each block lit for the first quarter of its 1.2s cycle, 0.3s apart.
/// The caller keeps redrawing while it shows.
pub fn chase(size: f32, ink: gpui::Hsla) -> AnyElement {
    let t = now_ms();
    let lit = |block: u64| if (t + 300 * block) % 1200 < 300 { 1. } else { 0.3 };
    spinner(size, ink, [lit(0), lit(1), lit(2), lit(3)]).into_any_element()
}

/// Where a status icon is shown; the sidebar draws larger 24-grid icons.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconPlace {
    Status,
    Sidebar,
}

impl StatusIcon {
    pub fn color(self) -> u32 {
        match self {
            Self::Running | Self::Connected => 0xbed79e,
            Self::Restarting | Self::Connecting => 0xffd0bc,
            Self::Offline => 0xffd294,
            Self::Unknown => 0xefd0bd,
        }
    }

    /// Restart spins and the spinner chases; both step, so they redraw on a timer.
    pub fn is_animated(self) -> bool {
        matches!(self, Self::Restarting | Self::Connecting)
    }

    /// The icon (`StatusIcon.tsx`). 13-grid Wi-Fi glyphs stay at their native size.
    pub fn element(self, place: IconPlace) -> AnyElement {
        let ink = color(self.color());
        let size = if place == IconPlace::Sidebar { 19. } else { 17. };
        let t = now_ms();
        match self {
            // `pixel-restart-spin`: a turn in 8 steps every 1.2s.
            Self::Restarting => rotated_icon(icons::RESTART, size, ink, 45. * ((t % 1200) / 150) as f32).into_any_element(),
            // `pixel-spinner-chase`: each block lit for the first quarter of its 1.2s cycle, 0.3s apart.
            Self::Connecting => chase(size, ink),
            Self::Running => icon(icons::PLAY, size, ink).into_any_element(),
            Self::Offline => icon(icons::WIFI_OFF, 13., ink).into_any_element(),
            Self::Connected => icon(icons::WIFI, 13., ink).into_any_element(),
            Self::Unknown => icon(icons::ALERT, size, ink).into_any_element(),
        }
    }
}
