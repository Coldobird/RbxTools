//! Error and update notices, stacked in the corner (`ToastStack.tsx`).

use crate::{
    app::RbxApp,
    design::{icons, layout::SCROLLBAR_GUTTER, theme::*},
    model::running::Action,
    paint::{current_icon, paragraph, shadow, Glyph, Panel},
    ui::{
        mark::mark,
        widgets::{button, clickable, nudged, Backdrop, Handler, TOAST_ACTION},
    },
};
use gpui::{div, prelude::*, px, AnyElement, Context, Div, Rgba, Stateful};

struct Look {
    glyph: Glyph,
    background: Rgba,
    border: Rgba,
    text: Rgba,
}

const ERROR: Look = Look { glyph: icons::ALERT, background: colors::DIALOG, border: color(0xdf8c72), text: color(0xffe0cb) };
const SUCCESS: Look = Look { glyph: icons::CHECK, background: colors::SUCCESS, border: color(0xa5bd82), text: colors::SUCCESS_TEXT };

pub fn stack(app: &RbxApp, viewport_width: f32, cx: &mut Context<RbxApp>) -> Option<impl IntoElement> {
    let state = &app.state;
    if state.error.is_none() && state.notice.is_none() {
        return None;
    }
    let error = state.error.as_ref().map(|error| {
        let action = error.offers_steam_restart.then(|| {
            let button = button("toast-restart", &TOAST_ACTION, "Restart Steam")
                .enabled(state.running.can_start(Action::Restart), &Backdrop::new(ERROR.background))
                .on_click(cx, |app, cx| app.restart_steam(false, cx));
            mark("toast-restart", button)
        });
        toast(&ERROR, &error.message, action, dismiss_button("dismiss-error", cx, |app, cx| app.dismiss_error(cx)))
    });
    let notice = state.notice.as_ref().map(|notice| {
        let action = state.shows_update_button().then(|| {
            let button = button("toast-update", &TOAST_ACTION, "Update")
                .enabled(state.can_install(), &Backdrop::new(SUCCESS.background))
                .on_click(cx, |app, cx| app.install_update(cx));
            mark("toast-update", button)
        });
        toast(&SUCCESS, &notice.message, action, dismiss_button("dismiss-notice", cx, |app, cx| app.dismiss_notice(cx)))
    });
    // `position: fixed; bottom: 24px; right: 28px; width: min(440px, 100vw - 40px)`,
    // against the viewport less the reserved scrollbar gutter.
    let room = viewport_width - SCROLLBAR_GUTTER;
    let width = 440f32.min(room - 40.);
    Some(div().absolute().bottom(px(24.)).left(px(room - 28. - width)).w(px(width)).column().gap(px(10.)).children(error).children(notice))
}

fn dismiss_button(id: &'static str, cx: &mut Context<RbxApp>, handler: impl Handler) -> Stateful<Div> {
    let element = div().id(id).relative().p(px(3.)).flex_shrink_0().child(current_icon(icons::CLOSE, 16.));
    clickable(element, true, cx, handler)
}

fn toast(look: &Look, message: &str, action: Option<impl IntoElement>, dismiss: Stateful<Div>) -> AnyElement {
    let panel = Panel::new(look.background)
        .border(2., look.border)
        .inset(vec![shadow(2., 2., 0., colors::BEVEL)])
        .outer(vec![shadow(4., 5., 0., colors::DROP_SHADOW)])
        .padded(13., 14.);
    text(panel, Type::TOAST)
        .occlude()
        .row()
        .gap(px(10.))
        .text_color(look.text)
        .child(current_icon(look.glyph, 17.))
        .child(nudged(paragraph(message.to_owned())).fill_width())
        .children(action)
        .child(dismiss)
        .into_any_element()
}
