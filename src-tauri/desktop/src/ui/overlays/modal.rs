//! Dialogs: Settings, the startup update and the forced restart
//! (`ModalFrame.tsx`, `SettingsModal.tsx`, `UpdateModal.tsx`, `ForceRestartModal.tsx`).

use crate::{
    app::RbxApp,
    design::{icons, layout::SCROLLBAR_GUTTER, theme::*},
    model::{
        loadshare::Confirm,
        state::{AppState, Modal},
    },
    paint::{current_icon, icon, paragraph, Glyph},
    ui::{
        focus,
        widgets::{text_field::placed, button, card_panel, clickable_unfocused, fade, Backdrop, MODAL_SECONDARY, PRIMARY, SMALL},
    },
};
use gpui::{div, prelude::*, px, AnyElement, Context, Div, Rgba, SharedString, Stateful};

/// What a dialog's close button or backdrop does.
type Close = fn(&mut RbxApp, &mut Context<RbxApp>);

/// The open dialog over a dimmed window.
pub fn layer(app: &RbxApp, modal: Modal, viewport_width: f32, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let state = &app.state;
    let backdrop = Backdrop::new(colors::DIALOG);
    let body: Vec<AnyElement> = match modal {
        Modal::Settings => settings(app, &backdrop, cx),
        Modal::Update => update(state, &backdrop, cx),
        Modal::Force => force_restart(state, cx),
    };
    frame(body, app.can_close_modal(), &backdrop, viewport_width, cx, |app, cx| app.close_modal(cx), |app, cx| app.dismiss_modal(cx))
}

/// LoadShare's question before a step that interrupts someone.
pub fn confirm_layer(confirm: &Confirm, viewport_width: f32, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let backdrop = Backdrop::new(colors::DIALOG);
    let body = vec![
        heading(icons::ALERT, confirm.title.clone()),
        intro(confirm.message.clone()),
        actions([
            action(button("confirm-no", &MODAL_SECONDARY, confirm.no).on_click(cx, |app, cx| app.answer(false, cx))),
            action(button("confirm-yes", &PRIMARY, confirm.yes).on_click(cx, |app, cx| app.answer(true, cx))),
        ]),
    ];
    let no: Close = |app, cx| app.answer(false, cx);
    frame(body, true, &backdrop, viewport_width, cx, no, no)
}

fn frame(
    body: Vec<AnyElement>,
    can_close: bool,
    backdrop: &Backdrop,
    viewport_width: f32,
    cx: &mut Context<RbxApp>,
    on_close: Close,
    dismiss: Close,
) -> impl IntoElement {
    let close = div()
        .id("modal-close")
        .absolute()
        .top(px(3. + 24.))
        .right(px(3. + 20.))
        .size(px(28.))
        .centered()
        .text_color(colors::CLOSE)
        .focus_visible(|style| style.text_color(colors::CLOSE_HOVER))
        .child(current_icon(icons::CLOSE, 19.));
    let close = if can_close { focus::focusable_underlined(close, cx) } else { fade(close, backdrop, vec![]) };
    let close = clickable_unfocused(close, can_close, cx, on_close);
    let dialog = text(card_panel(backdrop.fill, colors::CARD_BORDER).padded(24., 24.), Type::BODY)
    .id("modal")
    .w(px(540.))
    .max_w_full()
    .text_color(colors::TEXT)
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
        .centered()
        // shortcut: the web backdrop also blurs the window 6px; GPUI has no backdrop filter, so it only dims.
        .bg(color_alpha(0x080b0acc))
        // The test panel above occludes the backdrop, so its clicks never dismiss (`ignoreFocusFrom`).
        .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |app, _, _, cx| dismiss(app, cx)))
        .child(dialog)
}

fn heading(glyph: Glyph, title: impl Into<SharedString>) -> AnyElement {
    div()
        .row()
        .gap(px(12.))
        .pr(px(28.))
        .min_h(px(28.))
        .child(icon(glyph, 26., colors::ACCENT))
        .child(text(div(), Type::CARD_TITLE).relative().top(px(1.)).min_w(px(0.)).child(paragraph(title)))
        .into_any_element()
}

fn intro(text_value: String) -> AnyElement {
    div().mt(px(18.)).text_color(colors::DIALOG_TEXT).child(paragraph(text_value)).into_any_element()
}

fn actions(children: [AnyElement; 2]) -> AnyElement {
    div().mt(px(24.)).flex().flex_wrap().justify_end().gap(px(14.)).children(children).into_any_element()
}

/// A dialog's action button: at least 132 x 42.
fn action(element: Stateful<Div>) -> AnyElement {
    element.min_w(px(132.)).min_h(px(42.)).into_any_element()
}

fn force_restart(state: &AppState, cx: &mut Context<RbxApp>) -> Vec<AnyElement> {
    let paused = if state.status.network_paused { "The network will stay paused. " } else { "" };
    vec![
        heading(icons::RESTART, "Force restart Steam?"),
        intro(format!("Force-close Steam and restart it? {paused}This can interrupt downloads and cloud sync.")),
        actions([
            action(button("force-cancel", &MODAL_SECONDARY, "Cancel").on_click(cx, |app, cx| app.close_modal(cx))),
            action(button("force-restart", &PRIMARY, "Force restart").on_click(cx, |app, cx| app.restart_steam(true, cx))),
        ]),
    ]
}

fn update(state: &AppState, backdrop: &Backdrop, cx: &mut Context<RbxApp>) -> Vec<AnyElement> {
    let version = state.update.available.clone().unwrap_or_default();
    let mut body = vec![
        heading(icons::RESTART, "Update available"),
        intro(format!("RBX Tools v{version} is ready. Update from GitHub and restart the app to finish installing.")),
    ];
    body.extend(state.update.error.clone().map(intro));
    body.push(actions([
        action(button("update-cancel", &MODAL_SECONDARY, "Cancel").enabled(!state.is_installing(), backdrop).on_click(cx, |app, cx| {
            app.close_modal(cx)
        })),
        action(button("update-install", &PRIMARY, state.install_button_label()).enabled(state.can_install(), backdrop).on_click(cx, |app, cx| {
            app.install_update(cx)
        })),
    ]));
    body
}

fn settings(app: &RbxApp, backdrop: &Backdrop, cx: &mut Context<RbxApp>) -> Vec<AnyElement> {
    let state = &app.state;
    let enabled = !state.is_busy();
    let loadshare = &app.loadshare.state;
    vec![
        heading(icons::SETTINGS, "Settings"),
        setting_row(
            "Steam location".into(),
            state.steam_path_label().to_owned(),
            button("browse", &SMALL, "Browse").enabled(enabled, backdrop).on_click(cx, |app, cx| app.choose_steam_executable(cx)).into_any_element(),
        ),
        // LoadShare's row (`FastSendSettings.tsx`): the name the others see.
        setting_row_in(
            "LoadShare name".into(),
            loadshare.hints.name.clone().unwrap_or_else(|| "The others in your groups see this.".into()),
            if loadshare.hints.name.is_some() { colors::ERROR_HINT } else { colors::DIALOG_TEXT },
            div().w(px(160.)).child(placed(&app.loadshare.name, cx)).into_any_element(),
        ),
        setting_row(
            state.update_settings_title(),
            state.update_settings_description().to_owned(),
            button("settings-update", &SMALL, state.update_settings_button_label()).enabled(enabled, backdrop).on_click(cx, |app, cx| {
                app.update_from_settings(cx)
            })
            .into_any_element(),
        ),
        text(div(), Type::FOOTNOTE).mt(px(23.)).text_color(colors::VERSION).child(paragraph(state.settings_footnote())).into_any_element(),
    ]
}

/// A label and description beside its control, over a rule.
fn setting_row(title: String, description: String, control: AnyElement) -> AnyElement {
    setting_row_in(title, description, colors::DIALOG_TEXT, control)
}

fn setting_row_in(title: String, description: String, description_ink: Rgba, control: AnyElement) -> AnyElement {
    div()
        .row()
        .gap(px(18.))
        .py(px(21.))
        .border_b(px(1.))
        .border_color(color(0x9b5661))
        .child(
            div()
                .fill_width()
                .child(paragraph(title))
                .child(div().mt(px(5.)).text_color(description_ink).child(paragraph(description))),
        )
        .child(div().flex_shrink_0().max_w(px(160.)).child(control))
        .into_any_element()
}
