//! The UI test view's control panel (`TestViewPanel.tsx`, `ui-test-view.css`):
//! puts the real interface into simulated states.

use super::{
    widgets::{button, nudged, Backdrop, SMALL},
    RbxApp,
};
use crate::{
    icons,
    model::testview,
    paint::{icon, rotated_icon, Fill},
    paragraph::{label, paragraph},
    theme::*,
};
use gpui::{deferred, div, prelude::*, px, AnyElement, ClickEvent, Context, ElementId, SharedString};

type Options = &'static [(&'static str, &'static str)];

const PAGES: Options = &[("library", "Tool Library"), ("steamy", "Steamy Friends")];
const STEAM: Options = &[
    ("online", "online"),
    ("offline", "offline"),
    ("online-last-confirmed", "online (last confirmed)"),
    ("offline-last-confirmed", "offline (last confirmed)"),
    ("connecting", "connecting"),
    ("paused", "paused"),
    ("stopped", "stopped"),
    ("missing", "missing"),
];
const TOASTS: Options = &[
    ("none", "None"),
    ("success", "Success"),
    ("error", "Error"),
    ("restart-error", "Error with Restart Steam"),
    ("update", "Update with button"),
    ("stacked", "Error + update stack"),
];
const MODALS: Options = &[("none", "None"), ("settings", "Settings"), ("update", "Startup update"), ("force", "Force restart confirmation")];
const BUSY: Options = &[
    ("none", "Idle"),
    ("status", "Initial Steam check"),
    ("restart", "Restarting Steam"),
    ("confirm-startup", "Loading UI"),
    ("loaded", "Loaded"),
    ("network", "Changing network"),
    ("check-update", "Checking updates"),
    ("install-update", "Downloading update"),
];
const UPDATES: Options = &[("available", "Update available"), ("current", "Up to date"), ("error", "Update error")];

/// The panel's own settings and the choices it last made.
pub struct TestPanel {
    /// Hidden entirely for off-screen screenshots, as the web captures hide it.
    pub shown: bool,
    pub open: bool,
    /// The dropdown showing its options.
    menu: Option<&'static str>,
    steam: &'static str,
    toast: &'static str,
    modal: &'static str,
    busy: &'static str,
    update: &'static str,
}

impl TestPanel {
    pub fn new(shown: bool) -> Self {
        Self { shown, open: true, menu: None, steam: "online", toast: "none", modal: "none", busy: "none", update: "available" }
    }
}

impl RbxApp {
    fn choose(&mut self, name: &'static str, value: &'static str, cx: &mut Context<Self>) {
        self.test_panel.menu = None;
        let panel = &mut self.test_panel;
        match name {
            "page" => {
                let page = if value == "steamy" { crate::model::state::Page::Steamy } else { crate::model::state::Page::Library };
                return self.show_page(page, cx);
            }
            "steam" => panel.steam = value,
            "toast" => panel.toast = value,
            "modal" => panel.modal = value,
            "busy" => panel.busy = value,
            _ => panel.update = value,
        }
        if let Err(error) = testview::apply(&mut self.state, name, value) {
            eprintln!("{error}");
        }
        cx.notify();
    }
}

pub fn panel(app: &RbxApp, viewport_width: f32, cx: &mut Context<RbxApp>) -> Option<AnyElement> {
    let panel = &app.test_panel;
    if !app.state.test_view || !panel.shown {
        return None;
    }
    let backdrop = Backdrop::new(Fill::Solid(color(0x512733)));
    let toggle = button("tp-toggle", &SMALL, if panel.open { "Hide controls" } else { "Show controls" }, true, app.hovered, &backdrop, cx, |app, cx| {
        app.test_panel.open = !app.test_panel.open;
        app.test_panel.menu = None;
        cx.notify();
    });
    let heading = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .child(icon(icons::PREVIEW, 17., color(colors::TEXT)))
        .child(nudged(paragraph("UI test view")).flex_1())
        .child(toggle);
    let page = match app.state.page {
        crate::model::state::Page::Steamy => "steamy",
        _ => "library",
    };
    let body = panel.open.then(|| {
        // CSS collapses the paragraph's 10px and the rows' 9px margins; GPUI doesn't, so the gaps are set here.
        div()
            .child(div().mt(px(10.)).text_color(color(0xe2b6aa)).child(paragraph("Simulated actions only. Ctrl+Shift+T exits.")))
            .child(
                div()
                    .mt(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(9.))
                    .child(choice(app, "page", "Page", PAGES, page, cx))
                    .child(choice(app, "steam", "Steam state", STEAM, panel.steam, cx))
                    .child(choice(app, "toast", "Toast", TOASTS, panel.toast, cx))
                    .child(choice(app, "modal", "Modal", MODALS, panel.modal, cx))
                    .child(choice(app, "busy", "Busy state", BUSY, panel.busy, cx))
                    .child(choice(app, "update", "Update state", UPDATES, panel.update, cx)),
            )
            .child(div().mt(px(9.)).flex().child(button("tp-exit", &SMALL, "Exit test view", true, app.hovered, &backdrop, cx, |app, cx| app.toggle_test_view(cx))))
    });
    let width = (viewport_width - 24.).min(340.);
    let element = text(div(), Type::BODY)
        .id("ui-test-panel")
        .occlude()
        .absolute()
        .top(px(12.))
        .right(px(12.))
        .when(panel.open, |d| d.w(px(width)))
        .p(px(14.))
        .border(px(2.))
        .border_color(color(0xc56673))
        .bg(color(0x512733))
        .text_color(color(colors::TEXT))
        .shadow(vec![gpui::BoxShadow { color: color(0x190e15), offset: gpui::point(px(4.), px(5.)), blur_radius: px(0.), spread_radius: px(0.), inset: false }])
        .child(heading)
        .children(body);
    Some(element.into_any_element())
}

/// A label beside a dropdown, standing in for the web panel's native `<select>`.
fn choice(app: &RbxApp, name: &'static str, caption: &'static str, options: Options, value: &str, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let current = options.iter().find(|(key, _)| *key == value).map_or(value.to_owned(), |(_, words)| (*words).to_owned());
    let open = app.test_panel.menu == Some(name);
    let field = div()
        .id(ElementId::Name(format!("tp-{name}").into()))
        .relative()
        .flex_1()
        .min_w(px(0.))
        .flex()
        .items_center()
        // A native select is 28px: its 12px line sits 7px down. The 20px line box starts 4px higher.
        .h(px(28.))
        .pt(px(3.))
        .pb(px(1.))
        .px(px(6.))
        .border(px(2.))
        .border_color(color(0xd97b82))
        .bg(color(0x352128))
        .text_color(color(0xffe1cc))
        .cursor_pointer()
        .focus_visible(|style| style.border_color(color(0xd97b82)))
        .child(div().flex_1().min_w(px(0.)).truncate().child(SharedString::from(current)))
        .child(rotated_icon(icons::BACK, 12., color(0xffe1cc), -90.))
        .on_click(cx.listener(move |app, _: &ClickEvent, _, cx| {
            app.test_panel.menu = if app.test_panel.menu == Some(name) { None } else { Some(name) };
            cx.notify();
        }))
        .children(open.then(|| {
            // A deferred layer paints outside the panel, so it sets its own type.
            let list = text(div(), Type::BODY)
                .id(ElementId::Name(format!("tp-{name}-menu").into()))
                .text_color(color(0xffe1cc))
                .occlude()
                .absolute()
                .top_full()
                .left(px(-2.))
                .right(px(-2.))
                .border(px(2.))
                .border_color(color(0xd97b82))
                .bg(color(0x352128))
                .on_mouse_down_out(cx.listener(|app, _, _, cx| {
                    app.test_panel.menu = None;
                    cx.notify();
                }))
                .children(options.iter().map(|&(key, words)| {
                    div()
                        .id(ElementId::Name(format!("tp-{name}-{key}").into()))
                        .px(px(6.))
                        .py(px(4.))
                        .when(key == value, |d| d.bg(color(0x713640)))
                        .hover(|style| style.bg(color(0x88434c)))
                        .cursor_pointer()
                        .child(label(words))
                        .track_focus(&super::focus::handle(&ElementId::Name(format!("tp-{name}-{key}").into()), cx))
                        .on_click(cx.listener(move |app, _: &ClickEvent, _, cx| app.choose(name, key, cx)))
                }));
            deferred(list).with_priority(2)
        }));
    // `select:focus-visible { outline: 2px solid #ffd0bc; outline-offset: 2px }`; the shared ring is close enough for a dev panel.
    let field = super::focus::focusable(field, cx);
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(div().w(px(85.)).flex_none().child(paragraph(caption)))
        .child(field)
}
