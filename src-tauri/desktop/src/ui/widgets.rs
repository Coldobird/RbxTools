//! Controls shared by every page and dialog: buttons, status icons and
//! labels, with the web UI's hover, pressed and disabled looks.

use super::{controller::now_ms, layout::Layout, RbxApp};
use crate::{
    icons,
    model::{state::Page, views::StatusIcon},
    paint::{current_icon, icon, rotated_icon, shadow, spinner, Fill, Glyph, Panel, Shadow, Veil},
    paragraph::label,
    theme::*,
};
use gpui::{
    div, prelude::*, px, AnyElement, Bounds, ClickEvent, Context, CursorStyle, Div, ElementId, Hsla, Pixels, SharedString, Stateful,
};
use std::{cell::Cell, rc::Rc};

/// How long each block of [`chase`] stays lit.
pub const CHASE_STEP_MS: u64 = 300;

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

    /// A card over this backdrop, recording its area for the faded controls inside.
    pub fn card(&self, border_color: u32) -> Panel {
        Panel { record: Some(self.area.clone()), ..card_panel(self.fill, border_color) }
    }
}

/// `.control-card`'s `linear-gradient(120deg, #88424d, #65303d)`.
pub fn card_fill() -> Fill {
    Fill::Gradient(120., color(0x88424d), color(0x65303d))
}

/// `.control-card, .tool-card, .modal` (pocket-theme.css): a 3px border over
/// two inset rings, a dark outer ring and a hard drop shadow.
pub fn card_panel(background: Fill, border_color: u32) -> Panel {
    Panel {
        background: Some(background),
        border: 3.,
        border_color: Some(color(border_color)),
        inset: vec![shadow(0., 0., 3., color(0x994d57)), shadow(0., 0., 6., color(0x763945))],
        outer: vec![shadow(0., 0., 3., color(0x24131c)), shadow(5., 6., 0., color(0x190e15))],
        ..Default::default()
    }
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
    clickable_unfocused(super::focus::focusable(element, cx), true, cx, on_click)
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
    let lit = |block: u64| if (t + CHASE_STEP_MS * block) % (4 * CHASE_STEP_MS) < CHASE_STEP_MS { 1. } else { 0.3 };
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

/// Text over a hard `text-shadow: dx dy 0` copy of itself.
fn shadowed_text(label: &'static str, role: Type, ink: Hsla, shade: Hsla) -> Div {
    text(div(), role)
        .relative()
        .text_color(ink)
        .whitespace_nowrap()
        .child(text(div(), role).absolute().top(px(3.)).left(px(3.)).text_color(shade).child(label))
        .child(div().relative().child(label))
}

/// A page's `h1`, with its `text-shadow: 3px 3px #1b1017`.
pub fn page_title(label: &'static str, layout: Layout) -> Div {
    shadowed_text(label, layout.page_title(), color(colors::TEXT), color(colors::TITLE_SHADOW))
}

/// `.tool-page-heading`: back to the library, the tool's 60px mark and its title.
pub fn tool_heading(mark: impl IntoElement, title: &'static str, layout: Layout, cx: &mut Context<RbxApp>) -> Div {
    div().pt(px(2.)).child(
        div()
            .flex()
            .items_center()
            .gap(px(20.))
            .mt(px(6.))
            .mb(px(28.))
            .child(back_button(cx))
            .child(mark)
            // `.tool-page-heading h1`'s 2px drop.
            .child(page_title(title, layout).relative().top(px(2.))),
    )
}

/// `.tool-back`: brightens and slides left on hover, further while pressed.
fn back_button(cx: &mut Context<RbxApp>) -> impl IntoElement {
    let element = div()
        .id("tool-back")
        .relative()
        .w(px(48.))
        .h(px(56.))
        .mr(px(-14.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .text_color(color(colors::ACCENT_SOFT))
        .hover(|style| style.text_color(color(0xfff0dc)).left(px(-2.)))
        .child(current_icon(icons::BACK, 41.));
    clickable(element, true, cx, |app, cx| app.show_page(Page::Library, cx))
        .active(|style| style.text_color(color(0xf39897)).left(px(-4.)).top(px(0.)))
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
