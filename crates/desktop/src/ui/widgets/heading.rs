//! Page titles and a tool page's heading.

use super::{clickable, tip};
use crate::{
    app::RbxApp,
    design::{icons, layout::Layout, theme::*},
    model::state::Page,
    paint::{current_icon, shadow},
    ui::tools::Tool,
};
use gpui::{div, prelude::*, px, Context, Div, Rgba};

/// A page's `h1`, with its `text-shadow: 3px 3px #1b1017`.
pub fn page_title(label: &'static str, layout: Layout) -> Div {
    shadowed_text(label, layout.page_title(), colors::TEXT, colors::TITLE_SHADOW)
}

/// `.tool-page-heading`: back to the library, the tool's 60px mark and its title.
pub fn tool_heading(tool: &Tool, layout: Layout, cx: &mut Context<RbxApp>) -> Div {
    div().pt(px(2.)).child(
        div()
            .row()
            .gap(px(20.))
            .mt(px(6.))
            .mb(px(28.))
            .child(back_button(cx))
            .child(tool.mark.large(shadow(3., 3., 0., colors::SELECTED_TEXT)))
            // `.tool-page-heading h1`'s 2px drop.
            .child(page_title(tool.name, layout).relative().top(px(2.))),
    )
}

/// Text over a hard `text-shadow: dx dy 0` copy of itself.
fn shadowed_text(label: &'static str, role: Type, ink: Rgba, shade: Rgba) -> Div {
    text(div(), role)
        .relative()
        .text_color(ink)
        .whitespace_nowrap()
        .child(text(div(), role).absolute().top(px(3.)).left(px(3.)).text_color(shade).child(label))
        .child(div().relative().child(label))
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
        .centered()
        .text_color(colors::ACCENT_SOFT)
        .hover(|style| style.text_color(colors::HIGHLIGHT).left(px(-2.)))
        .child(current_icon(icons::BACK, 41.));
    let button = clickable(element, true, cx, |app, cx| app.show_page(Page::Library, cx));
    tip(button, "Back to tool library").active(|style| style.text_color(color(0xf39897)).left(px(-4.)).top(px(0.)))
}
