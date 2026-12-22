//! Buttons in the shared styles, and what makes any element act as one.

use super::{nudged, Backdrop};
use crate::{
    app::RbxApp,
    design::theme::*,
    paint::{current_icon, label, shadow, Glyph, Panel, Shadow, Shadows, Veil},
    ui::{
        focus,
        hover::{is_hovered, track_hover},
        mark::mark,
    },
};
use gpui::{div, prelude::*, px, AnyElement, ClickEvent, Context, CursorStyle, Div, ElementId, Rgba, SharedString, Stateful};

/// `button:disabled { opacity: .62 }`.
const DISABLED_OPACITY: f32 = 0.62;

/// What a control does when clicked.
pub trait Handler: Fn(&mut RbxApp, &mut Context<RbxApp>) + 'static {}
impl<F: Fn(&mut RbxApp, &mut Context<RbxApp>) + 'static> Handler for F {}

/// A button's look in each state.
pub struct ButtonStyle {
    background: Rgba,
    hover_background: Rgba,
    text: Rgba,
    hover_text: Rgba,
    border: f32,
    border_color: Rgba,
    inset: &'static [Shadow],
    outer: &'static [Shadow],
    padding: (f32, f32),
    min_height: f32,
}

/// `.primary-button` (and `.secondary-button` outside dialogs).
pub const PRIMARY: ButtonStyle = ButtonStyle {
    background: color(0xc75260),
    hover_background: color(0xde6670),
    text: colors::BUTTON_TEXT,
    hover_text: colors::BUTTON_TEXT,
    border: 3.,
    border_color: colors::BUTTON_LIGHT,
    inset: &[shadow(-3., -3., 0., color(0x963848)), shadow(2., 2., 0., color(0xf09a95))],
    outer: &[shadow(0., 0., 3., color(0x2c1520)), shadow(3., 5., 0., color(0x211019))],
    padding: (10., 15.),
    min_height: 50.,
};

/// `.primary-button.amber-button`: resuming a paused network.
pub const AMBER: ButtonStyle = ButtonStyle {
    background: color(0x97654a),
    hover_background: color(0xa36d50),
    text: color(0xfff1d4),
    hover_text: color(0xfff5df),
    border_color: color(0xf3c08b),
    ..PRIMARY
};

/// `.modal .secondary-button`.
pub const MODAL_SECONDARY: ButtonStyle = ButtonStyle {
    background: colors::INSET,
    border_color: colors::BORDER,
    inset: &[shadow(2., 2., 0., colors::BEVEL)],
    outer: &[shadow(2., 3., 0., colors::DROP_SHADOW)],
    ..PRIMARY
};

/// `.small-button`. Its base-stylesheet hover darkens it.
pub const SMALL: ButtonStyle = ButtonStyle {
    background: color(0xa14856),
    hover_background: color(0x563038),
    text: colors::SMALL_TEXT,
    hover_text: colors::SMALL_TEXT,
    border: 2.,
    border_color: colors::SMALL_BORDER,
    inset: &[],
    outer: &[],
    padding: (9., 11.),
    min_height: 0.,
};

/// `.toast .toast-action`.
pub const TOAST_ACTION: ButtonStyle = ButtonStyle { padding: (5., 8.), ..SMALL };

impl ButtonStyle {
    /// The button's padded box, lit while `hover`.
    pub fn face(&self, hover: bool) -> Div {
        let (background, ink) = if hover { (self.hover_background, self.hover_text) } else { (self.background, self.text) };
        Panel::new(background)
            .border(self.border, self.border_color)
            .inset(self.inset)
            .outer(self.outer)
            .padded(self.padding.0, self.padding.1)
            .min_h(px(self.min_height))
            .text_color(ink)
    }
}

/// A labelled button on its way to the screen; [`Button::on_click`] finishes it.
pub struct Button {
    id: ElementId,
    /// `None` for a `.text-button`, which has no box.
    style: Option<&'static ButtonStyle>,
    leading: Option<AnyElement>,
    words: SharedString,
    /// Set while disabled: what the button fades into.
    disabled: Option<Backdrop>,
}

/// A button in one of the shared styles.
pub fn button(id: impl Into<ElementId>, style: &'static ButtonStyle, words: impl Into<SharedString>) -> Button {
    Button { style: Some(style), ..text_button(id, words) }
}

/// `.text-button`: a label, and maybe an icon, without a box.
pub fn text_button(id: impl Into<ElementId>, words: impl Into<SharedString>) -> Button {
    Button { id: id.into(), style: None, leading: None, words: words.into(), disabled: None }
}

impl Button {
    /// Artwork before the label, in its colour.
    pub fn icon(self, glyph: Glyph, side: f32) -> Self {
        self.leading(Some(current_icon(glyph, side)))
    }

    pub fn leading(self, artwork: Option<impl IntoElement>) -> Self {
        Self { leading: artwork.map(IntoElement::into_any_element), ..self }
    }

    /// Takes clicks only while `enabled`; otherwise it fades into `backdrop`.
    pub fn enabled(self, enabled: bool, backdrop: &Backdrop) -> Self {
        Self { disabled: (!enabled).then(|| backdrop.clone()), ..self }
    }

    pub fn on_click(self, cx: &mut Context<RbxApp>, handler: impl Handler) -> Stateful<Div> {
        let enabled = self.disabled.is_none();
        let words = mark(format_args!("{}-label", self.id), label(self.words));
        let (face, outer) = match self.style {
            Some(style) => {
                let face = text(style.face(enabled && is_hovered(&self.id, cx)), Type::BODY).centered().gap(px(9.));
                (face.children(self.leading).child(words), style.outer)
            }
            None => {
                let face = div().relative().row().gap(px(6.)).text_color(color(0xf3b4ab));
                (face.children(self.leading).child(nudged(words)), &[][..])
            }
        };
        let face = track_hover(face.id(self.id), cx);
        let face = match &self.disabled {
            Some(backdrop) => fade(face, backdrop, outer),
            None => face,
        };
        clickable(face, enabled, cx, handler)
    }
}

/// Clickable while `enabled`: a tab stop with the pointer cursor, the pressed
/// nudge and `handler`; otherwise the not-allowed cursor and no response.
pub fn clickable(element: Stateful<Div>, enabled: bool, cx: &mut Context<RbxApp>, handler: impl Handler) -> Stateful<Div> {
    let element = if enabled { focus::focusable(element, cx) } else { element };
    clickable_unfocused(element, enabled, cx, handler)
}

/// [`clickable`] for a control that makes itself focusable.
pub fn clickable_unfocused(element: Stateful<Div>, enabled: bool, cx: &mut Context<RbxApp>, handler: impl Handler) -> Stateful<Div> {
    if !enabled {
        return element.cursor(CursorStyle::OperationNotAllowed);
    }
    // `button:not(:disabled):active { transform: translateY(1px) }`
    element.cursor_pointer().active(|style| style.top(px(1.))).on_click(cx.listener(move |app, _: &ClickEvent, _, cx| handler(app, cx)))
}

/// The disabled look, over everything the control and its `outer` shadows painted.
pub fn fade(element: Stateful<Div>, backdrop: &Backdrop, outer: impl Into<Shadows>) -> Stateful<Div> {
    element.child(Veil { backdrop: backdrop.fill, area: backdrop.area.clone(), opacity: DISABLED_OPACITY, outer: outer.into() }.element())
}
