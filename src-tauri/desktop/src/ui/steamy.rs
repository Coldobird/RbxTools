//! Steamy Friends: restart Steam, and pause and resume its network
//! (`SteamyFriendsPage.tsx`).

use super::{
    layout::{half_column, Layout},
    widgets::{button, clickable, fade_when_disabled, nudged, track_hover, Backdrop, IconPlace, AMBER, PRIMARY},
    RbxApp,
};
use crate::{
    assets, icons,
    model::{
        state::{AppState, Page},
        views::StatusIcon,
    },
    paint::{bitmap, current_icon, cut_corner_box, icon, shadow, Fill, Panel},
    paragraph::{label, paragraph},
    theme::*,
};
use gpui::{div, prelude::*, px, AnyElement, Context, ElementId};

const GRID_GAP: f32 = 20.;
/// `.control-card`'s `linear-gradient(120deg, #88424d, #65303d)`.
fn card_background() -> Fill {
    Fill::Gradient(120., color(0x88424d), color(0x65303d))
}

pub fn page(state: &AppState, layout: Layout, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> impl IntoElement {
    // Two columns rounded down to even widths, then one at 760px.
    let column = if layout.compact() { layout.content_width() } else { half_column(layout.content_width(), GRID_GAP) };
    // `.control-card` padding: 26, then 21 at 1000px.
    let padding = if layout.narrow() { 21. } else { 26. };
    div()
        .pt(px(2.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(20.))
                .mt(px(6.))
                .mb(px(28.))
                .child(back_button(cx))
                .child(bitmap(assets::steamy_friends_mark(), 60., 60., Some(color(colors::STEAM_MARK)), Some((3., 3., color(0x29151c)))))
                .child(super::library::shadowed_text("Steamy Friends", layout.page_title(), color(colors::TEXT), color(colors::TITLE_SHADOW)).relative().top(px(2.))),
        )
        .child(
            div()
                .flex()
                .when(layout.compact(), |grid| grid.flex_col())
                .gap(px(GRID_GAP))
                .child(restart_card(state, column, padding, hovered, cx))
                .child(network_card(state, column, padding, hovered, cx)),
        )
}

/// `.tool-back`: brightens and slides left on hover, further while pressed.
pub(super) fn back_button(cx: &mut Context<RbxApp>) -> impl IntoElement {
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

/// A `.control-card`, recording its background for the faded controls inside.
fn card(width: f32, padding: f32, paused: bool, backdrop: &Backdrop) -> gpui::Div {
    let panel = Panel {
        background: Some(backdrop.fill),
        border: 3.,
        border_color: Some(color(if paused { 0x8d7348 } else { 0xce6971 })),
        inset: vec![shadow(0., 0., 3., color(0x994d57)), shadow(0., 0., 6., color(0x763945))],
        outer: vec![shadow(0., 0., 3., color(0x24131c)), shadow(5., 6., 0., color(0x190e15))],
        record: Some(backdrop.area.clone()),
        ..Default::default()
    };
    text(panel.div(), Type::BODY)
        .w(px(width))
        .min_h(px(340.))
        .flex()
        .flex_col()
        .p(px(3. + padding))
        .text_color(color(colors::TEXT))
}

/// The framed icon well at a card's top.
fn control_icon(mark: AnyElement, paused: bool) -> impl IntoElement {
    let (ink, background, border) = if paused { (0xefca8c, 0x403622, 0x846f44) } else { (0xffd0b5, 0x351d28, 0xc56673) };
    Panel {
        background: Some(Fill::Solid(color(background))),
        border: 3.,
        border_color: Some(color(border)),
        inset: vec![shadow(3., 3., 0., color(0x62303d))],
        outer: vec![shadow(0., 0., 3., color(0x24121c))],
        ..Default::default()
    }
    .div()
    .size(px(62.))
    .mb(px(20.))
    .flex()
    .items_center()
    .justify_center()
    .text_color(color(ink))
    .child(mark)
}

/// The well's colour, for the glyph inside it.
fn well_ink(paused: bool) -> gpui::Hsla {
    color(if paused { 0xefca8c } else { 0xffd0b5 })
}

fn heading_and_summary(heading: &'static str, summary: &'static str) -> [AnyElement; 2] {
    [
        text(div(), Type::CARD_TITLE).child(paragraph(heading)).into_any_element(),
        div().mt(px(9.)).min_h(px(48.)).max_w(px(273.)).text_color(color(0xf5d0c1)).child(paragraph(summary)).into_any_element(),
    ]
}

/// The status line: a cut-cornered box with an icon and a label.
fn status_line(icon_state: Option<StatusIcon>, text_label: &'static str) -> impl IntoElement {
    // The Wi-Fi mark is top-heavy, so it drops 1px; "Network paused"'s descender
    // already centres its letters beside the Wi-Fi-off mark (alignment.css).
    let icon_element = icon_state.map(|state| {
        let element = state.element(IconPlace::Status);
        if state == StatusIcon::Connected { nudged(element).into_any_element() } else { element }
    });
    let text_element = if icon_state == Some(StatusIcon::Offline) { div().child(paragraph(text_label)) } else { nudged(paragraph(text_label)) };
    div()
        .relative()
        .mt(px(16.))
        .mb(px(20.))
        .p(px(12.))
        .min_h(px(43.))
        .flex()
        .items_center()
        .gap(px(9.))
        .text_color(color(0xffdac8))
        .child(cut_corner_box(color(0x512733), 5.).absolute().top_0().left_0().size_full())
        .children(icon_element)
        .child(text_element.flex_1().min_w(px(0.)))
}

/// `.text-button`: a folder icon and a label, centred under the card's button.
fn text_button(
    id: &'static str,
    text_label: &'static str,
    enabled: bool,
    backdrop: &Backdrop,
    cx: &mut Context<RbxApp>,
) -> impl IntoElement {
    let element = div()
        .id(ElementId::Name(id.into()))
        .relative()
        .mt(px(17.))
        .mx_auto()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .text_color(color(0xf3b4ab))
        .child(icon(icons::FOLDER, 15., color(0xf3b4ab)))
        .child(nudged(label(text_label)));
    let element = fade_when_disabled(element, enabled, backdrop, vec![]);
    clickable(track_hover(element, id, cx), enabled, cx, |app, cx| app.choose_steam_executable(cx))
}

fn restart_card(state: &AppState, width: f32, padding: f32, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let backdrop = Backdrop::new(card_background());
    let location = if state.has_steam_path() { "Change Steam location" } else { "Locate steam.exe" };
    card(width, padding, false, &backdrop)
        .child(control_icon(icon(icons::RESTART, 32., well_ink(false)).into_any_element(), false))
        .children(heading_and_summary("Restart Steam", "Close Steam, then bring it right back for a fresh session."))
        .child(status_line(state.restart_icon(), state.restart_status_text()))
        .child(button(
            "restart",
            &PRIMARY,
            state.restart_button_label().unwrap_or_default(),
            state.can_restart(),
            hovered,
            &backdrop,
            cx,
            |app, cx| app.restart_steam(false, cx),
        ))
        .child(text_button("locate-restart", location, !state.is_busy(), &backdrop, cx))
}

fn network_card(state: &AppState, width: f32, padding: f32, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let paused = state.status.network_paused;
    let backdrop = Backdrop::new(card_background());
    let glyph = if paused { icons::WIFI_OFF } else { icons::WIFI };
    card(width, padding, paused, &backdrop)
        .child(control_icon(icon(glyph, 26., well_ink(paused)).into_any_element(), paused))
        .children(heading_and_summary(state.network_heading(), "Pause incoming and outgoing traffic for Steam only."))
        .child(status_line(state.network_icon(), state.network_label()))
        .child(button(
            "network",
            if paused { &AMBER } else { &PRIMARY },
            state.network_button_label(),
            state.can_toggle_network(),
            hovered,
            &backdrop,
            cx,
            |app, cx| app.toggle_network(cx),
        ))
        .children((!state.has_steam_path()).then(|| text_button("locate-network", "Locate steam.exe", !state.is_busy(), &backdrop, cx)))
}
