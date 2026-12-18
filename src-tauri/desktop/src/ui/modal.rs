//! Dialogs: Settings, the startup update and the forced restart
//! (`ModalFrame.tsx`, `SettingsModal.tsx`, `UpdateModal.tsx`, `ForceRestartModal.tsx`).

use super::{
    widgets::{button, clickable, fade_when_disabled, Backdrop, MODAL_SECONDARY, PRIMARY, SMALL},
    RbxApp, SCROLLBAR_GUTTER,
};
use crate::{
    icons,
    model::state::{AppState, Modal},
    paint::{current_icon, icon, shadow, Fill, Panel},
    paragraph::paragraph,
    theme::*,
};
use gpui::{div, prelude::*, px, rgba, AnyElement, Context};

const BACKGROUND: u32 = 0x59303a;
const INTRO: u32 = 0xe2b6aa;
const ACCENT: u32 = 0xed7b80;

/// The open dialog over a dimmed window.
pub fn layer(app: &RbxApp, modal: Modal, viewport_width: f32, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let state = &app.state;
    let backdrop = Backdrop::new(Fill::Solid(color(BACKGROUND)));
    let body: Vec<AnyElement> = match modal {
        Modal::Settings => settings(state, app.hovered, &backdrop, cx),
        Modal::Update => update(state, app.hovered, &backdrop, cx),
        Modal::Force => force_restart(state, app.hovered, &backdrop, cx),
    };
    let can_close = app.can_close_modal();
    let close = div()
        .id("modal-close")
        .absolute()
        .top(px(3. + 24.))
        .right(px(3. + 20.))
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .text_color(color(0xffcfbc))
        .child(current_icon(icons::CLOSE, 19.));
    let close = clickable(fade_when_disabled(close, can_close, &backdrop, vec![]), can_close, cx, |app, cx| app.close_modal(cx));
    let dialog = text(
        Panel {
            background: Some(backdrop.fill),
            border: 3.,
            border_color: Some(color(0xce6971)),
            inset: vec![shadow(0., 0., 3., color(0x994d57)), shadow(0., 0., 6., color(0x763945))],
            outer: vec![shadow(0., 0., 3., color(0x24131c)), shadow(5., 6., 0., color(0x190e15))],
            ..Default::default()
        }
        .div(),
        Type::BODY,
    )
    .id("modal")
    .w(px(540.))
    .max_w_full()
    .p(px(3. + 24.))
    .text_color(color(colors::TEXT))
    .on_mouse_down_out(cx.listener(|app, _, _, cx| app.dismiss_modal(cx)))
    .child(close)
    .children(body);
    // `position: fixed; inset: 0` spans the viewport less the reserved scrollbar gutter.
    div()
        .id("modal-backdrop")
        .occlude()
        .absolute()
        .top_0()
        .left_0()
        .bottom_0()
        .w(px(viewport_width - SCROLLBAR_GUTTER))
        .p(px(25.))
        .flex()
        .items_center()
        .justify_center()
        // shortcut: the web backdrop also blurs the window 6px; GPUI has no backdrop filter, so it only dims.
        .bg(rgba(0x080b0acc))
        .child(dialog)
}

fn heading(glyph: crate::paint::Glyph, title: &'static str) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .pr(px(28.))
        .min_h(px(28.))
        .child(icon(glyph, 26., color(ACCENT)))
        .child(text(div(), Type::CARD_TITLE).relative().top(px(1.)).min_w(px(0.)).child(paragraph(title)))
        .into_any_element()
}

fn intro(text_value: String) -> AnyElement {
    div().mt(px(18.)).text_color(color(INTRO)).child(paragraph(text_value)).into_any_element()
}

fn actions(children: [AnyElement; 2]) -> AnyElement {
    div().mt(px(24.)).flex().flex_wrap().justify_end().gap(px(14.)).children(children).into_any_element()
}

/// A dialog's action button: at least 132 x 42.
fn action(element: gpui::Stateful<gpui::Div>) -> AnyElement {
    element.min_w(px(132.)).min_h(px(42.)).into_any_element()
}

fn force_restart(state: &AppState, hovered: Option<&'static str>, backdrop: &Backdrop, cx: &mut Context<RbxApp>) -> Vec<AnyElement> {
    let paused = if state.status.network_paused { "The network will stay paused. " } else { "" };
    vec![
        heading(icons::RESTART, "Force restart Steam?"),
        intro(format!("Force-close Steam and restart it? {paused}This can interrupt downloads and cloud sync.")),
        actions([
            action(button("force-cancel", &MODAL_SECONDARY, "Cancel", true, hovered, backdrop, cx, |app, cx| app.close_modal(cx))),
            action(button("force-restart", &PRIMARY, "Force restart", true, hovered, backdrop, cx, |app, cx| app.restart_steam(true, cx))),
        ]),
    ]
}

fn update(state: &AppState, hovered: Option<&'static str>, backdrop: &Backdrop, cx: &mut Context<RbxApp>) -> Vec<AnyElement> {
    let version = state.update.available.clone().unwrap_or_default();
    let mut body = vec![
        heading(icons::RESTART, "Update available"),
        intro(format!("RBX Tools v{version} is ready. Update from GitHub and restart the app to finish installing.")),
    ];
    body.extend(state.update.error.clone().map(intro));
    body.push(actions([
        action(button("update-cancel", &MODAL_SECONDARY, "Cancel", !state.is_installing(), hovered, backdrop, cx, |app, cx| {
            app.close_modal(cx)
        })),
        action(button("update-install", &PRIMARY, state.install_button_label(), state.can_install(), hovered, backdrop, cx, |app, cx| {
            app.install_update(cx)
        })),
    ]));
    body
}

fn settings(state: &AppState, hovered: Option<&'static str>, backdrop: &Backdrop, cx: &mut Context<RbxApp>) -> Vec<AnyElement> {
    let enabled = !state.is_busy();
    vec![
        heading(icons::SETTINGS, "Settings"),
        setting_row(
            "Steam location".into(),
            state.steam_path_label().to_owned(),
            button("browse", &SMALL, "Browse", enabled, hovered, backdrop, cx, |app, cx| app.choose_steam_executable(cx)),
        ),
        // shortcut: the LoadShare name row arrives with the LoadShare page port.
        setting_row(
            state.update_settings_title(),
            state.update_settings_description().to_owned(),
            button("settings-update", &SMALL, state.update_settings_button_label(), enabled, hovered, backdrop, cx, |app, cx| {
                app.update_from_settings(cx)
            }),
        ),
        text(div(), Type::FOOTNOTE).mt(px(23.)).text_color(color(colors::VERSION)).child(paragraph(state.settings_footnote())).into_any_element(),
    ]
}

/// A label and description beside its control, over a rule.
fn setting_row(title: String, description: String, control: gpui::Stateful<gpui::Div>) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(18.))
        .py(px(21.))
        .border_b(px(1.))
        .border_color(color(0x9b5661))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .child(paragraph(title))
                .child(div().mt(px(5.)).text_color(color(INTRO)).child(paragraph(description))),
        )
        .child(control.flex_shrink_0().max_w(px(160.)))
        .into_any_element()
}
