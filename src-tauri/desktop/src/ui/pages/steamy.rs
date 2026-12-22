//! Steamy Friends: restart Steam, and pause and resume its network
//! (`SteamyFriendsPage.tsx`).

use crate::{
    app::RbxApp,
    design::{
        icons,
        layout::{half_column, Layout},
        theme::*,
    },
    model::{state::AppState, views::StatusIcon},
    paint::{current_icon, cut_corner_box, paragraph, shadow, Glyph, Panel},
    ui::{
        mark::mark,
        tools::STEAMY,
        widgets::{button, nudged, text_button, tool_heading, Backdrop, IconPlace, AMBER, CARD_FILL, PRIMARY},
    },
};
use gpui::{div, prelude::*, px, AnyElement, Context, Div};

const GRID_GAP: f32 = 20.;

pub fn page(state: &AppState, layout: Layout, cx: &mut Context<RbxApp>) -> impl IntoElement {
    // Two columns rounded down to even widths, then one at 760px.
    let column = if layout.compact() { layout.content_width() } else { half_column(layout.content_width(), GRID_GAP) };
    // `.control-card` padding: 26, then 21 at 1000px.
    let padding = if layout.narrow() { 21. } else { 26. };
    tool_heading(&STEAMY, layout, cx)
        .child(
            div()
                .flex()
                .when(layout.compact(), |grid| grid.flex_col())
                .gap(px(GRID_GAP))
                .child(restart_card(state, column, padding, cx))
                .child(network_card(state, column, padding, cx)),
        )
}

/// A `.control-card`, recording its background for the faded controls inside.
fn card(width: f32, padding: f32, paused: bool, backdrop: &Backdrop) -> Div {
    let border = if paused { color(0x8d7348) } else { colors::CARD_BORDER };
    text(backdrop.card(border).padded(padding, padding), Type::BODY).w(px(width)).min_h(px(340.)).column().text_color(colors::TEXT)
}

/// The framed icon well at a card's top.
fn control_icon(glyph: Glyph, side: f32, paused: bool) -> impl IntoElement {
    let (ink, background, border) = if paused {
        (color(0xefca8c), color(0x403622), color(0x846f44))
    } else {
        (colors::SEND_INK, colors::SUNKEN, colors::FIELD_BORDER)
    };
    Panel::new(background)
        .border(3., border)
        .inset(vec![shadow(3., 3., 0., color(0x62303d))])
        .outer(vec![shadow(0., 0., 3., colors::FIELD_SHADOW)])
        .div()
        .size(px(62.))
        .mb(px(20.))
        .centered()
        .text_color(ink)
        .child(current_icon(glyph, side))
}

fn heading_and_summary(heading: &'static str, summary: &'static str) -> [AnyElement; 2] {
    [
        text(div(), Type::CARD_TITLE).child(paragraph(heading)).into_any_element(),
        div().mt(px(9.)).min_h(px(48.)).max_w(px(273.)).text_color(colors::DESCRIPTION).child(paragraph(summary)).into_any_element(),
    ]
}

/// The status line: a cut-cornered box with an icon and a label.
fn status_line(name: &'static str, icon_state: Option<StatusIcon>, text_label: &'static str) -> impl IntoElement {
    // The Wi-Fi mark is top-heavy, so it drops 1px; "Network paused"'s descender
    // already centres its letters beside the Wi-Fi-off mark (alignment.css).
    let icon_element = icon_state.map(|state| {
        let element = state.element(IconPlace::Status);
        if state == StatusIcon::Connected { nudged(element).into_any_element() } else { element }
    });
    let text_element = if icon_state == Some(StatusIcon::Offline) { div().child(paragraph(text_label)) } else { nudged(paragraph(text_label)) };
    let line = div()
        .relative()
        .mt(px(16.))
        .mb(px(20.))
        .p(px(12.))
        .min_h(px(43.))
        .row()
        .gap(px(9.))
        .text_color(colors::NOTE_TEXT)
        .child(cut_corner_box(colors::INSET, 5.).cover())
        .children(icon_element.map(|icon| mark(format_args!("{name}-icon"), icon)))
        .child(mark(format_args!("{name}-label"), text_element.fill_width()));
    mark(name, line)
}

/// The Steam location link, centred under the card's button.
fn locate_button(id: &'static str, words: &'static str, enabled: bool, backdrop: &Backdrop, cx: &mut Context<RbxApp>) -> impl IntoElement {
    text_button(id, words)
        .icon(icons::FOLDER, 15.)
        .enabled(enabled, backdrop)
        .on_click(cx, |app, cx| app.choose_steam_executable(cx))
        .mt(px(17.))
        .mx_auto()
}

fn restart_card(state: &AppState, width: f32, padding: f32, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let backdrop = Backdrop::new(CARD_FILL);
    let location = if state.has_steam_path() { "Change Steam location" } else { "Locate steam.exe" };
    card(width, padding, false, &backdrop)
        .child(control_icon(icons::RESTART, 32., false))
        .children(heading_and_summary("Restart Steam", "Close Steam, then bring it right back for a fresh session."))
        .child(status_line("restart-status", state.restart_icon(), state.restart_status_text()))
        .child(
            button("restart", &PRIMARY, state.restart_button_label().unwrap_or_default())
                .enabled(state.can_restart(), &backdrop)
                .on_click(cx, |app, cx| app.restart_steam(false, cx)),
        )
        .child(locate_button("locate-restart", location, !state.is_busy(), &backdrop, cx))
}

fn network_card(state: &AppState, width: f32, padding: f32, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let paused = state.status.network_paused;
    let backdrop = Backdrop::new(CARD_FILL);
    card(width, padding, paused, &backdrop)
        .child(control_icon(if paused { icons::WIFI_OFF } else { icons::WIFI }, 26., paused))
        .children(heading_and_summary(state.network_heading(), "Pause incoming and outgoing traffic for Steam only."))
        .child(status_line("network-status", state.network_icon(), state.network_label()))
        .child(
            button("network", if paused { &AMBER } else { &PRIMARY }, state.network_button_label())
                .enabled(state.can_toggle_network(), &backdrop)
                .on_click(cx, |app, cx| app.toggle_network(cx)),
        )
        .children((!state.has_steam_path()).then(|| locate_button("locate-network", "Locate steam.exe", !state.is_busy(), &backdrop, cx)))
}
