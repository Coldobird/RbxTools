//! Error and update notices, stacked in the corner (`ToastStack.tsx`).

use super::{
    widgets::{button, clickable, nudged, Backdrop, TOAST_ACTION},
    RbxApp, SCROLLBAR_GUTTER,
};
use crate::{
    icons,
    paint::{current_icon, shadow, Fill, Panel},
    paragraph::paragraph,
    theme::*,
};
use gpui::{div, prelude::*, px, AnyElement, Context, Stateful, Div};

struct Look {
    border: u32,
    text: u32,
    background: u32,
}

const ERROR: Look = Look { border: 0xdf8c72, text: 0xffe0cb, background: 0x59303a };
const SUCCESS: Look = Look { border: 0xa5bd82, text: 0xe2efc7, background: 0x384031 };

pub fn stack(app: &RbxApp, viewport_width: f32, cx: &mut Context<RbxApp>) -> Option<impl IntoElement> {
    let state = &app.state;
    if state.error.is_none() && state.notice.is_none() {
        return None;
    }
    let mut toasts: Vec<AnyElement> = Vec::new();
    if let Some(error) = &state.error {
        let action = error.offers_steam_restart.then(|| {
            let backdrop = Backdrop::new(Fill::Solid(color(ERROR.background)));
            let enabled = state.running.can_start(crate::model::running::Action::Restart);
            button("toast-restart", &TOAST_ACTION, "Restart Steam", enabled, app.hovered, &backdrop, cx, |app, cx| {
                app.restart_steam(false, cx)
            })
        });
        let dismiss = dismiss_button("dismiss-error", cx, |app, cx| app.dismiss_error(cx));
        toasts.push(toast(&ERROR, icons::ALERT, error.message.clone(), action, dismiss));
    }
    if let Some(notice) = &state.notice {
        let action = state.shows_update_button().then(|| {
            let backdrop = Backdrop::new(Fill::Solid(color(SUCCESS.background)));
            button("toast-update", &TOAST_ACTION, "Update", state.can_install(), app.hovered, &backdrop, cx, |app, cx| app.install_update(cx))
        });
        let dismiss = dismiss_button("dismiss-notice", cx, |app, cx| app.dismiss_notice(cx));
        toasts.push(toast(&SUCCESS, icons::CHECK, notice.message.clone(), action, dismiss));
    }
    // `position: fixed; bottom: 24px; right: 28px; width: min(440px, 100vw - 40px)`,
    // against the viewport less the reserved scrollbar gutter.
    let room = viewport_width - SCROLLBAR_GUTTER;
    Some(
        div()
            .absolute()
            .bottom(px(24.))
            .left(px(room - 28. - 440f32.min(room - 40.)))
            .w(px(440f32.min(room - 40.)))
            .flex()
            .flex_col()
            .gap(px(10.))
            .children(toasts),
    )
}

fn dismiss_button(id: &'static str, cx: &mut Context<RbxApp>, on_click: impl Fn(&mut RbxApp, &mut Context<RbxApp>) + 'static) -> Stateful<Div> {
    let element = div().id(id).relative().p(px(3.)).flex_shrink_0().child(current_icon(icons::CLOSE, 16.));
    clickable(element, true, cx, on_click)
}

fn toast(look: &Look, glyph: crate::paint::Glyph, message: String, action: Option<Stateful<Div>>, dismiss: Stateful<Div>) -> AnyElement {
    let panel = Panel {
        background: Some(Fill::Solid(color(look.background))),
        border: 2.,
        border_color: Some(color(look.border)),
        inset: vec![shadow(2., 2., 0., color(0x79404b))],
        outer: vec![shadow(4., 5., 0., color(0x190e15))],
        ..Default::default()
    };
    text(panel.div(), Type::TOAST)
        .occlude()
        .flex()
        .items_center()
        .gap(px(10.))
        .py(px(2. + 13.))
        .px(px(2. + 14.))
        .text_color(color(look.text))
        .child(current_icon(glyph, 17.))
        .child(nudged(paragraph(message)).flex_1().min_w(px(0.)))
        .children(action)
        .child(dismiss)
        .into_any_element()
}
