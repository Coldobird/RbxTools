//! Hover hints: the web UI's `title`s, in the app's own look.

use crate::{
    design::theme::*,
    paint::Panel,
};
use gpui::{prelude::*, Context, Div, SharedString, Stateful, Window};

struct Tooltip(SharedString);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        text(Panel::new(colors::INSET).border(2., colors::FIELD_BORDER).padded(3., 8.), Type::BODY)
            .text_color(colors::NOTE_TEXT)
            // GPUI gives a tooltip no width to wrap in.
            .whitespace_nowrap()
            .child(self.0.clone())
    }
}

/// Shows `words` once the pointer rests on `element`.
pub fn tip(element: Stateful<Div>, words: impl Into<SharedString>) -> Stateful<Div> {
    let words = words.into();
    element.tooltip(move |_, cx| cx.new(|_| Tooltip(words.clone())).into())
}
