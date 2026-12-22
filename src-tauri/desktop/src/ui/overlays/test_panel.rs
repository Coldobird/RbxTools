//! The UI test view's control panel (`TestViewPanel.tsx`, `ui-test-view.css`):
//! puts the real interface into simulated states.

use crate::{
    app::RbxApp,
    design::{icons, theme::*},
    model::testview::{self, Setting, SETTINGS},
    paint::{icon, label, paragraph, rotated_icon, shadow, Panel},
    ui::{
        focus,
        widgets::{button, nudged, SMALL},
    },
};
use gpui::{deferred, div, prelude::*, px, AnyElement, ClickEvent, Context, Div, ElementId, Stateful};

/// The panel's own settings.
pub struct TestPanel {
    /// Hidden entirely for off-screen screenshots, as the web captures hide it.
    pub shown: bool,
    open: bool,
    /// The dropdown showing its options.
    menu: Option<&'static str>,
}

impl TestPanel {
    pub fn new(shown: bool) -> Self {
        Self { shown, open: true, menu: None }
    }
}

impl RbxApp {
    fn choose(&mut self, setting: &Setting, value: &str, cx: &mut Context<Self>) {
        self.test_panel.menu = None;
        if let Err(error) = testview::apply(&mut self.state, setting.name, value) {
            eprintln!("{error}");
        }
        // Showing a page also starts or stops its own work.
        self.show_page(self.state.page, cx);
    }
}

pub fn panel(app: &RbxApp, viewport_width: f32, cx: &mut Context<RbxApp>) -> Option<AnyElement> {
    let panel = &app.test_panel;
    if !app.state.test_view || !panel.shown {
        return None;
    }
    let toggle = button("tp-toggle", &SMALL, if panel.open { "Hide controls" } else { "Show controls" }).on_click(cx, |app, cx| {
        app.test_panel.open = !app.test_panel.open;
        app.test_panel.menu = None;
        cx.notify();
    });
    let heading = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .child(icon(icons::PREVIEW, 17., colors::TEXT))
        .child(nudged(paragraph("UI test view")).flex_1())
        .child(toggle);
    let body = panel.open.then(|| {
        // CSS collapses the paragraph's 10px and the rows' 9px margins; GPUI doesn't, so the gaps are set here.
        div()
            .child(div().mt(px(10.)).text_color(colors::DIALOG_TEXT).child(paragraph("Simulated actions only. Ctrl+Shift+T exits.")))
            .child(div().mt(px(10.)).column().gap(px(9.)).children(SETTINGS.iter().map(|setting| choice(app, setting, cx))))
            .child(div().mt(px(9.)).flex().child(button("tp-exit", &SMALL, "Exit test view").on_click(cx, |app, cx| app.toggle_test_view(cx))))
    });
    let element = Panel::new(colors::INSET)
        .border(2., colors::FIELD_BORDER)
        .outer(vec![shadow(4., 5., 0., colors::DROP_SHADOW)])
        .padded(14., 14.);
    let element = text(element, Type::BODY)
        .id("ui-test-panel")
        .occlude()
        .absolute()
        .top(px(12.))
        .right(px(12.))
        .when(panel.open, |panel| panel.w(px((viewport_width - 24.).min(340.))))
        .text_color(colors::TEXT)
        .child(heading)
        .children(body);
    Some(element.into_any_element())
}

/// A label beside a dropdown, standing in for the web panel's native `<select>`.
fn choice(app: &RbxApp, setting: &'static Setting, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let Setting { name, caption, options, current, .. } = setting;
    let value = current(&app.state);
    let words = options.iter().find(|(option, _)| *option == value).map_or(value, |(_, words)| words);
    let field = select(format!("tp-{name}"))
        .relative()
        .fill_width()
        .row()
        // A native select is 28px: its 12px line sits 7px down. The 20px line box starts 4px higher.
        .h(px(28.))
        .pt(px(3.))
        .pb(px(1.))
        .px(px(6.))
        .cursor_pointer()
        .child(div().fill_width().truncate().child(words))
        .child(rotated_icon(icons::BACK, 12., colors::SMALL_TEXT, -90.))
        .on_click(cx.listener(move |app, _: &ClickEvent, _, cx| {
            let menu = &mut app.test_panel.menu;
            *menu = if *menu == Some(name) { None } else { Some(name) };
            cx.notify();
        }))
        .children((app.test_panel.menu == Some(name)).then(|| {
            // A deferred layer paints outside the panel, so it sets its own type.
            let list = text(select(format!("tp-{name}-menu")), Type::BODY)
                .occlude()
                .absolute()
                .top_full()
                .left(px(-2.))
                .right(px(-2.))
                .on_mouse_down_out(cx.listener(|app, _, _, cx| {
                    app.test_panel.menu = None;
                    cx.notify();
                }))
                .children(options.iter().map(|&(option, words)| {
                    let id = ElementId::from(format!("tp-{name}-{option}"));
                    div()
                        .track_focus(&focus::handle(&id, cx))
                        .id(id)
                        .px(px(6.))
                        .py(px(4.))
                        .when(option == value, |row| row.bg(colors::NAV_HOVER))
                        .hover(|style| style.bg(colors::NAV_ACTIVE))
                        .cursor_pointer()
                        .child(label(words))
                        .on_click(cx.listener(move |app, _: &ClickEvent, _, cx| app.choose(setting, option, cx)))
                }));
            deferred(list).with_priority(2)
        }));
    // `select:focus-visible { outline: 2px solid #ffd0bc; outline-offset: 2px }`; the shared ring is close enough for a dev panel.
    let field = focus::focusable(field, cx);
    div().row().gap(px(8.)).child(div().w(px(85.)).flex_none().child(paragraph(*caption))).child(field)
}

/// The dropdown's box, and its list's.
fn select(id: String) -> Stateful<Div> {
    div().id(ElementId::from(id)).border(px(2.)).border_color(colors::SMALL_BORDER).bg(color(0x352128)).text_color(colors::SMALL_TEXT)
}
