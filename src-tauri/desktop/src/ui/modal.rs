//! Dialogs: Settings, the startup update and the forced restart
//! (`ModalFrame.tsx`, `SettingsModal.tsx`, `UpdateModal.tsx`, `ForceRestartModal.tsx`).

use super::{
    widgets::{button, clickable_unfocused, fade_when_disabled, Backdrop, MODAL_SECONDARY, PRIMARY, SMALL},
    RbxApp, SCROLLBAR_GUTTER,
};
use crate::{
    icons,
    model::{
        loadshare::Confirm,
        state::{AppState, Modal},
    },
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
        Modal::Settings => settings(app, &backdrop, cx),
        Modal::Update => update(state, app.hovered, &backdrop, cx),
        Modal::Force => force_restart(state, app.hovered, &backdrop, cx),
    };
    frame(body, app.can_close_modal(), &backdrop, viewport_width, cx, |app, cx| app.close_modal(cx), |app, cx| app.dismiss_modal(cx))
}

/// LoadShare's question before a step that interrupts someone.
pub fn confirm_layer(app: &RbxApp, confirm: &Confirm, viewport_width: f32, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let backdrop = Backdrop::new(Fill::Solid(color(BACKGROUND)));
    let hovered = app.hovered;
    let body = vec![
        heading(icons::ALERT, confirm.title.clone()),
        intro(confirm.message.clone()),
        actions([
            action(button("confirm-no", &MODAL_SECONDARY, confirm.no, true, hovered, &backdrop, cx, |app, cx| app.answer_loadshare(false, cx))),
            action(button("confirm-yes", &PRIMARY, confirm.yes, true, hovered, &backdrop, cx, |app, cx| app.answer_loadshare(true, cx))),
        ]),
    ];
    let no = |app: &mut RbxApp, cx: &mut Context<RbxApp>| app.answer_loadshare(false, cx);
    frame(body, true, &backdrop, viewport_width, cx, no, no)
}

fn frame(
    body: Vec<AnyElement>,
    can_close: bool,
    backdrop: &Backdrop,
    viewport_width: f32,
    cx: &mut Context<RbxApp>,
    on_close: fn(&mut RbxApp, &mut Context<RbxApp>),
    dismiss: fn(&mut RbxApp, &mut Context<RbxApp>),
) -> impl IntoElement {
    let backdrop = backdrop.clone();
    let backdrop = &backdrop;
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
    let close = close.focus_visible(|style| style.text_color(color(0xfff1d4)));
    let close = if can_close { super::focus::focusable_underlined(close, cx) } else { close };
    let close = clickable_unfocused(fade_when_disabled(close, can_close, backdrop, vec![]), can_close, cx, on_close);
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
    // Presses inside the dialog stay here; the backdrop dismisses on the rest.
    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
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
        // The test panel above occludes the backdrop, so its clicks never dismiss (`ignoreFocusFrom`).
        .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |app, _, _, cx| dismiss(app, cx)))
        .child(dialog)
}

fn heading(glyph: crate::paint::Glyph, title: impl Into<gpui::SharedString>) -> AnyElement {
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

fn settings(app: &RbxApp, backdrop: &Backdrop, cx: &mut Context<RbxApp>) -> Vec<AnyElement> {
    let (state, hovered) = (&app.state, app.hovered);
    let enabled = !state.is_busy();
    let loadshare = &app.loadshare.state;
    vec![
        heading(icons::SETTINGS, "Settings"),
        setting_row(
            "Steam location".into(),
            state.steam_path_label().to_owned(),
            button("browse", &SMALL, "Browse", enabled, hovered, backdrop, cx, |app, cx| app.choose_steam_executable(cx)).into_any_element(),
        ),
        // LoadShare's row (`FastSendSettings.tsx`): the name the others see.
        {
            let handle = gpui::Focusable::focus_handle(app.loadshare.name.read(cx), cx);
            super::focus::register(&handle, cx);
            gpui::Empty.into_any_element()
        },
        setting_row_in(
            "LoadShare name".into(),
            loadshare.hints.name.clone().unwrap_or_else(|| "The others in your groups see this.".into()),
            if loadshare.hints.name.is_some() { 0xffb5a1 } else { INTRO },
            div().w(px(160.)).child(app.loadshare.name.clone()).into_any_element(),
        ),
        setting_row(
            state.update_settings_title(),
            state.update_settings_description().to_owned(),
            button("settings-update", &SMALL, state.update_settings_button_label(), enabled, hovered, backdrop, cx, |app, cx| {
                app.update_from_settings(cx)
            })
            .into_any_element(),
        ),
        text(div(), Type::FOOTNOTE).mt(px(23.)).text_color(color(colors::VERSION)).child(paragraph(state.settings_footnote())).into_any_element(),
    ]
}

/// A label and description beside its control, over a rule.
fn setting_row(title: String, description: String, control: AnyElement) -> AnyElement {
    setting_row_in(title, description, INTRO, control)
}

fn setting_row_in(title: String, description: String, description_ink: u32, control: AnyElement) -> AnyElement {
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
                .child(div().mt(px(5.)).text_color(color(description_ink)).child(paragraph(description))),
        )
        .child(div().flex_shrink_0().max_w(px(160.)).child(control))
        .into_any_element()
}
