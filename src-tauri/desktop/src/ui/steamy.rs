//! Steamy Friends: restart Steam, and pause and resume its network
//! (`SteamyFriendsPage.tsx`).

use super::{
    layout::{half_column, Layout},
    widgets::{button, card_fill, nudged, text_button, tool_heading, Backdrop, IconPlace, AMBER, PRIMARY},
    RbxApp,
};
use crate::{
    assets, icons,
    model::{
        state::AppState,
        views::StatusIcon,
    },
    paint::{bitmap, cut_corner_box, icon, shadow, Fill, Panel},
    paragraph::paragraph,
    theme::*,
};
use gpui::{div, prelude::*, px, AnyElement, Context};

const GRID_GAP: f32 = 20.;

pub fn page(state: &AppState, layout: Layout, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> impl IntoElement {
    // Two columns rounded down to even widths, then one at 760px.
    let column = if layout.compact() { layout.content_width() } else { half_column(layout.content_width(), GRID_GAP) };
    // `.control-card` padding: 26, then 21 at 1000px.
    let padding = if layout.narrow() { 21. } else { 26. };
    tool_heading(steam_mark(), "Steamy Friends", layout, cx)
        .child(
            div()
                .flex()
                .when(layout.compact(), |grid| grid.flex_col())
                .gap(px(GRID_GAP))
                .child(restart_card(state, column, padding, hovered, cx))
                .child(network_card(state, column, padding, hovered, cx)),
        )
}

/// `.steam-friend-logo`: the Steamy Friends mark at 60px with its drop shadow.
pub(super) fn steam_mark() -> impl IntoElement {
    bitmap(assets::steamy_friends_mark(), 60., 60., Some(color(colors::STEAM_MARK)), Some((3., 3., color(0x29151c))))
}

/// A `.control-card`, recording its background for the faded controls inside.
fn card(width: f32, padding: f32, paused: bool, backdrop: &Backdrop) -> gpui::Div {
    text(backdrop.card(if paused { 0x8d7348 } else { 0xce6971 }).div(), Type::BODY)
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
/// The Steam location link, centred under the card's button.
fn locate_button(id: &'static str, words: &'static str, enabled: bool, backdrop: &Backdrop, cx: &mut Context<RbxApp>) -> impl IntoElement {
    text_button(id, Some((icons::FOLDER, 15.)), words, enabled, backdrop, cx, |app, cx| app.choose_steam_executable(cx)).mt(px(17.)).mx_auto()
}

fn restart_card(state: &AppState, width: f32, padding: f32, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let backdrop = Backdrop::new(card_fill());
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
        .child(locate_button("locate-restart", location, !state.is_busy(), &backdrop, cx))
}

fn network_card(state: &AppState, width: f32, padding: f32, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let paused = state.status.network_paused;
    let backdrop = Backdrop::new(card_fill());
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
        .children((!state.has_steam_path()).then(|| locate_button("locate-network", "Locate steam.exe", !state.is_busy(), &backdrop, cx)))
}
