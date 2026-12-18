//! LoadShare: share files with a group (`FastSendPage.tsx`, `fast-send.css`).

use super::{
    controller::now_ms,
    input::{InputEvent, TextInput},
    layout::Layout,
    widgets::{chase, clickable, fade_when_disabled, icon_button, nudged, track_hover, Backdrop, PRIMARY, SMALL},
    RbxApp, Services, ANIMATION_STEP_MS,
};
use crate::{
    dialog, icons,
    model::{
        fixtures,
        loadshare::{self as model, explain, group_subtitle, item_views, items_note, leave_label, Activity, Command, Form, ItemAction, ItemView, LoadShareState},
        state::Page,
    },
    paint::{current_icon, label_icon, Glyph, icon, shadow, Fill, Panel, Shadow},
    paragraph::{label, paragraph, path},
    theme::*,
};
use gpui::{
    canvas, div, fill, point, prelude::*, px, size, AnyElement, Bounds, ClickEvent, ClipboardItem, Context, ElementId, Entity,
    ScrollHandle, SharedString, Stateful, Task, Window,
};
use rbx_core::addons::fast_send::{GroupPhase, GroupStatus};
use gpui::Focusable;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(500);
const COPIED: Duration = Duration::from_secs(2);

/// Which field takes focus at the next frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Field {
    GroupName,
    Code,
}

/// LoadShare's part of the window: its state, its three fields and its timers.
pub struct LoadShare {
    pub state: LoadShareState,
    pub group_name: Entity<TextInput>,
    pub code: Entity<TextInput>,
    pub name: Entity<TextInput>,
    /// The hovered row control, for the boxes painted by `Panel`.
    hovered: Option<SharedString>,
    focus_next: Option<Field>,
    items: ScrollHandle,
    /// A test view scroll, applied once the list can scroll that far.
    scroll_to: Option<f32>,
    poll: Option<Task<()>>,
    copied: Option<Task<()>>,
    /// This frame's breakpoints.
    fit: Fit,
}

/// fast-send.css's breakpoints, beside the app-wide ones in [`Layout`].
#[derive(Clone, Copy, Default)]
struct Fit {
    /// `max-width: 1050px`: cards pad 18 and space their rows 12 apart.
    tight: bool,
    /// `max-height: 780px` or `max-width: 1050px`: the group bar, share card and save row close up.
    short: bool,
    /// `max-width: 800px`: the group bar's leave button drops below its name.
    stacked_bar: bool,
    /// `@container (max-width: 520px)` on an item's content: its state goes under its name.
    narrow_items: bool,
}

impl Fit {
    fn of(layout: Layout) -> Fit {
        let tight = layout.width <= 1050.;
        Fit {
            tight,
            short: tight || layout.height <= 780.,
            stacked_bar: layout.width <= 800.,
            // An item spans the content width (the list's margins and padding cancel); 42 is its border and padding.
            narrow_items: layout.content_width() - 42. <= 520.,
        }
    }

    /// A card's padding and row gap.
    fn card(self) -> (f32, f32) {
        if self.tight { (18., 12.) } else { (22., 16.) }
    }
}

impl LoadShare {
    /// Builds the fields and routes their events to the app.
    pub fn new(live: bool, window: &mut Window, cx: &mut Context<RbxApp>) -> Self {
        let group_name = cx.new(|cx| TextInput::new(32, window, cx));
        let code = cx.new(|cx| TextInput::new(200, window, cx));
        let name = cx.new(|cx| TextInput::new(32, window, cx));
        cx.subscribe(&group_name, |app, _, event, cx| match event {
            InputEvent::Changed(text) => app.loadshare_edit(|s| s.set_group_name(text.clone()), cx),
            InputEvent::Submit => app.create_group(cx),
            InputEvent::Blur => {}
        })
        .detach();
        cx.subscribe(&code, |app, _, event, cx| match event {
            InputEvent::Changed(text) => app.loadshare_edit(|s| s.set_code_input(text.clone()), cx),
            InputEvent::Submit => app.join_group(cx),
            InputEvent::Blur => {}
        })
        .detach();
        cx.subscribe_in(&name, window, |app, _, event, window, cx| match event {
            InputEvent::Changed(text) => app.loadshare_edit(|s| s.set_name(text.clone()), cx),
            // Enter leaves the field, which saves it.
            InputEvent::Submit => window.focus(&app.focus, cx),
            InputEvent::Blur => app.save_name(cx),
        })
        .detach();
        Self {
            state: LoadShareState::new(live),
            group_name,
            code,
            name,
            hovered: None,
            focus_next: None,
            items: ScrollHandle::new(),
            scroll_to: None,
            poll: None,
            copied: None,
            fit: Fit::default(),
        }
    }
}

impl LoadShare {
    /// Starts over, for entering or leaving the UI test view.
    pub fn reset(&mut self, live: bool) {
        self.state = LoadShareState::new(live);
        self.hovered = None;
        self.copied = None;
    }
}

// ── Controller ───────────────────────────────────────────────────────────

impl RbxApp {
    /// Sets a test view scene; `loadshare=<fixture>` opens the page on it.
    pub fn apply_loadshare_scene(&mut self, name: &str, value: &str) -> Result<(), String> {
        let state = &mut self.loadshare.state;
        match name {
            "loadshare" => {
                state.status = fixtures::loadshare(value).ok_or_else(|| format!("Unknown LoadShare scene {value}"))?;
                state.live = true;
                self.state.page = Page::LoadShare;
            }
            "loadshare-form" => {
                let (form, field) = if value == "join" { (Form::Join, Field::Code) } else { (Form::Create, Field::GroupName) };
                state.form = form;
                self.loadshare.focus_next = Some(field);
            }
            "loadshare-code" => state.set_code_input(value.to_owned()),
            "loadshare-scroll" => {
                let y: f32 = value.parse().map_err(|_| format!("Bad scroll {value}"))?;
                self.loadshare.scroll_to = Some(y);
            }
            "loadshare-confirm" => {
                let _ = state.disconnect();
            }
            _ => return Err(format!("Unknown scene {name}")),
        }
        Ok(())
    }

    /// Mirrors the state's text into the fields that aren't being typed in.
    pub fn sync_loadshare_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = &self.loadshare.state;
        let fields = [
            (&self.loadshare.group_name, state.group_name.clone(), state.hints.group_name.is_some()),
            (&self.loadshare.code, state.code_input.clone(), state.hints.code.is_some()),
            (&self.loadshare.name, state.name_text().to_owned(), state.hints.name.is_some()),
        ];
        for (field, text, invalid) in fields {
            field.update(cx, |input, cx| {
                if !input.is_focused(window) {
                    input.set_text(&text, cx);
                }
                input.set_invalid(invalid, cx);
            });
        }
        if let Some(y) = self.loadshare.scroll_to {
            self.loadshare.items.set_offset(point(px(0.), px(-y)));
            if f32::from(self.loadshare.items.max_offset().y) >= y {
                self.loadshare.scroll_to = None;
            }
            cx.notify();
        }
        if let Some(next) = self.loadshare.focus_next.take() {
            let field = if next == Field::GroupName { &self.loadshare.group_name } else { &self.loadshare.code };
            window.focus(&field.focus_handle(cx), cx);
        }
    }

    fn loadshare_edit(&mut self, change: impl FnOnce(&mut LoadShareState), cx: &mut Context<Self>) {
        change(&mut self.loadshare.state);
        cx.notify();
    }

    /// Polls the backend while the page is open.
    pub fn loadshare_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.loadshare.poll = (shown && !self.state.test_view).then(|| {
            cx.spawn(async move |this, cx| loop {
                let Ok(version) = this.update(cx, |app, _| app.loadshare.state.version()) else { return };
                let service = cx.update(|cx| cx.global::<Services>().fast_send.clone());
                let status = cx.background_executor().spawn(async move { service.status() }).await;
                if this.update(cx, |app, cx| {
                    app.loadshare.state.polled(version, status);
                    cx.notify();
                })
                .is_err()
                {
                    return;
                }
                cx.background_executor().timer(POLL).await;
            })
        });
    }

    /// Reads the status once, for Settings shown while the page is closed.
    pub fn load_loadshare(&mut self, cx: &mut Context<Self>) {
        if self.state.test_view || self.loadshare.poll.is_some() {
            return;
        }
        let version = self.loadshare.state.version();
        cx.spawn(async move |this, cx| {
            let service = cx.update(|cx| cx.global::<Services>().fast_send.clone());
            let status = cx.background_executor().spawn(async move { service.status() }).await;
            let _ = this.update(cx, |app, cx| {
                app.loadshare.state.polled(version, status);
                cx.notify();
            });
        })
        .detach();
    }

    /// Sends `command` to the backend and shows its answer or its error.
    fn send(&mut self, command: Command, cx: &mut Context<Self>) {
        self.loadshare.state.begin(&command);
        cx.notify();
        if self.state.test_view {
            self.loadshare.state.finish(&command, Err(model::NOT_LIVE.into()));
            return;
        }
        cx.spawn(async move |this, cx| {
            let service = cx.update(|cx| cx.global::<Services>().fast_send.clone());
            let sent = command.clone();
            let result = cx.background_executor().spawn(async move { sent.run(&service).map_err(|e| e.message().to_owned()) }).await;
            let _ = this.update(cx, |app, cx| {
                app.loadshare.state.finish(&command, result);
                cx.notify();
            });
        })
        .detach();
    }

    fn send_some(&mut self, command: Option<Command>, cx: &mut Context<Self>) {
        match command {
            Some(command) => self.send(command, cx),
            None => cx.notify(),
        }
    }

    pub fn show_loadshare_form(&mut self, form: Form, cx: &mut Context<Self>) {
        self.loadshare.state.show_form(form);
        self.loadshare.focus_next = match form {
            Form::Create => Some(Field::GroupName),
            Form::Join => Some(Field::Code),
            Form::Groups => None,
        };
        cx.notify();
    }

    fn create_group(&mut self, cx: &mut Context<Self>) {
        let command = self.loadshare.state.create_group();
        self.send_some(command, cx);
    }

    fn join_group(&mut self, cx: &mut Context<Self>) {
        let command = self.loadshare.state.join();
        self.send_some(command, cx);
    }

    fn save_name(&mut self, cx: &mut Context<Self>) {
        let command = self.loadshare.state.save_name();
        self.send_some(command, cx);
    }

    fn leave_group(&mut self, cx: &mut Context<Self>) {
        let command = self.loadshare.state.disconnect();
        self.send_some(command, cx);
    }

    pub fn answer_loadshare(&mut self, yes: bool, cx: &mut Context<Self>) {
        let command = self.loadshare.state.answer(yes);
        self.send_some(command, cx);
    }

    fn copy_code(&mut self, cx: &mut Context<Self>) {
        let Some(group) = &self.loadshare.state.status.group else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(group.code.clone()));
        self.loadshare.state.copied = true;
        self.loadshare.state.error = None;
        self.loadshare.copied = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED).await;
            let _ = this.update(cx, |app, cx| {
                app.loadshare.state.copied = false;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Asks Windows for paths, then shares them or saves to them.
    fn pick(&mut self, picker: fn(isize) -> Vec<String>, to_command: fn(Vec<String>) -> Command, cx: &mut Context<Self>) {
        if self.state.test_view {
            self.loadshare.state.error = Some(model::NOT_LIVE.into());
            return cx.notify();
        }
        let owner = self.hwnd;
        cx.spawn(async move |this, cx| {
            let paths = cx.background_executor().spawn(async move { picker(owner) }).await;
            if !paths.is_empty() {
                let _ = this.update(cx, |app, cx| app.send(to_command(paths), cx));
            }
        })
        .detach();
    }

    /// Opens a folder in Explorer; only its errors show.
    fn open_folder(&mut self, item: Option<String>, cx: &mut Context<Self>) {
        if self.state.test_view {
            self.loadshare.state.error = Some(model::NOT_LIVE.into());
            return cx.notify();
        }
        cx.spawn(async move |this, cx| {
            let service = cx.update(|cx| cx.global::<Services>().fast_send.clone());
            let result = cx
                .background_executor()
                .spawn(async move { if let Some(item) = item { service.show_download(&item) } else { service.open_save_folder() } })
                .await;
            if let Err(error) = result {
                let _ = this.update(cx, |app, cx| {
                    app.loadshare.state.error = Some(error.message().to_owned());
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn item_action(&mut self, action: ItemAction, id: String, cx: &mut Context<Self>) {
        match action {
            ItemAction::Download | ItemAction::Resume => self.send(Command::Download(id), cx),
            ItemAction::Pause => self.send(Command::Pause(id), cx),
            ItemAction::Pausing => {}
            ItemAction::Show => self.open_folder(Some(id), cx),
            ItemAction::StopSharing => {
                let command = self.loadshare.state.unshare(&id);
                self.send_some(command, cx);
            }
        }
    }
}

fn path_strings(paths: Vec<std::path::PathBuf>) -> Vec<String> {
    paths.into_iter().map(|p| p.display().to_string()).collect()
}

fn pick_files(owner: isize) -> Vec<String> {
    path_strings(dialog::choose_files(owner))
}

fn pick_share_folder(owner: isize) -> Vec<String> {
    path_strings(dialog::choose_folder(owner, "Choose a folder to share").into_iter().collect())
}

fn pick_save_folder(owner: isize) -> Vec<String> {
    path_strings(dialog::choose_folder(owner, "Choose where to save downloads").into_iter().collect())
}

// ── Page ─────────────────────────────────────────────────────────────────

/// `.control-card` as LoadShare sizes it: 22px padding and 16px gaps.
fn card_panel(border_color: u32, backdrop: &Backdrop) -> Panel {
    Panel {
        background: Some(backdrop.fill),
        border: 3.,
        border_color: Some(color(border_color)),
        inset: vec![shadow(0., 0., 3., color(0x994d57)), shadow(0., 0., 6., color(0x763945))],
        outer: vec![shadow(0., 0., 3., color(0x24131c)), shadow(5., 6., 0., color(0x190e15))],
        record: Some(backdrop.area.clone()),
        ..Default::default()
    }
}

fn card_fill() -> Fill {
    Fill::Gradient(120., color(0x88424d), color(0x65303d))
}

fn card(fit: Fit, backdrop: &Backdrop) -> gpui::Div {
    let (padding, gap) = fit.card();
    card_panel(0xce6971, backdrop).div().flex().flex_col().gap(px(gap)).p(px(3. + padding))
}

/// An `h2`: 26px artwork and a card title, 12px apart.
fn heading(glyph: AnyElement, title: &'static str) -> gpui::Div {
    text(div(), Type::CARD_TITLE)
        .flex()
        .items_center()
        .gap(px(12.))
        .child(div().text_color(color(0xffd0b5)).child(glyph))
        .child(paragraph(title))
}

/// `.fast-send-page p { max-width: 72ch }`: 72 of the 7px digit advance.
const P_MAX: f32 = 72. * 7.;

fn summary(words: &'static str) -> gpui::Div {
    div().max_w(px(P_MAX)).text_color(color(0xf5d0c1)).child(paragraph(words))
}

/// `.text-button`: optional artwork and a nudged label.
fn text_button(id: &'static str, glyph: Option<Glyph>, words: &'static str, enabled: bool, backdrop: &Backdrop, cx: &mut Context<RbxApp>, on_click: impl Fn(&mut RbxApp, &mut Context<RbxApp>) + 'static) -> Stateful<gpui::Div> {
    let element = div()
        .id(ElementId::Name(id.into()))
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_color(color(0xf3b4ab))
        .children(glyph.map(|g| current_icon(g, 16.)))
        .child(nudged(label(words)));
    let element = fade_when_disabled(element, enabled, backdrop, vec![]);
    clickable(track_hover(element, id, cx), enabled, cx, on_click)
}

pub fn page(app: &mut RbxApp, layout: Layout, cx: &mut Context<RbxApp>) -> AnyElement {
    app.loadshare.fit = Fit::of(layout);
    let hovered = app.hovered;
    let state = &app.loadshare.state;
    let connected = state.in_group();
    let head = div()
        .pt(px(2.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(20.))
                .mt(px(6.))
                .mb(px(28.))
                .child(super::steamy::back_button(cx))
                .child(crate::paint::shadowed_icon(icons::LOADSHARE, 60., color(colors::LOADSHARE_MARK), Some((3., 3., color(0x29151c)))))
                .child(super::library::shadowed_text("LoadShare", layout.page_title(), color(colors::TEXT), color(colors::TITLE_SHADOW)).relative().top(px(2.))),
        );
    let mut body = div().flex().flex_col();
    if !state.live {
        body = body.child(callout(paragraph(model::NOT_LIVE)).max_w(px(P_MAX)));
    }
    let body = match state.status.group.clone() {
        Some(group) => group_screen(app, group, hovered, cx, body),
        None => {
            let form = match state.form {
                Form::Groups => saved_groups(app, hovered, cx),
                Form::Create => create_form(app, hovered, cx),
                Form::Join => join_form(app, hovered, cx),
            };
            body.child(form).children(app.loadshare.state.error.clone().map(action_error))
        }
    };
    let page = text(div(), Type::BODY).flex().flex_col().child(head);
    if connected {
        // The controls keep their height; the shared items take the rest and scroll.
        page.h(px(layout.content_height())).child(body.flex_1().min_h(px(0.))).into_any_element()
    } else {
        page.child(body).into_any_element()
    }
}

/// `.fast-send-note` and `.fast-send-error`: a peach bar at the left.
fn callout(content: impl IntoElement) -> gpui::Div {
    div()
        .relative()
        .p(px(16.))
        .pl(px(20.))
        .text_color(color(0xffdac8))
        .bg(color(0x512733))
        .child(div().absolute().top_0().bottom_0().left_0().w(px(4.)).bg(color(0xffb19c)))
        .child(content)
}

fn action_error(message: String) -> gpui::Div {
    callout(div().flex().gap(px(12.)).child(icon(icons::ALERT, 20., color(0xffdac8))).child(explanation(message, false))).mt(px(16.))
}

/// A backend error, with any "What to do:" advice set apart below the reason.
/// Under a failed group (`.fast-send-lost`) the advice is a ruled block as wide as its text.
fn explanation(message: String, lost: bool) -> gpui::Div {
    let (reason, advice) = explain(&message);
    let advice = advice.map(|advice| {
        let block = div().relative().mt(px(12.)).flex().flex_col().gap(px(10.));
        let block = if lost {
            block.pt(px(12.)).border_t(px(2.)).border_color(color(0xa8535c))
        } else {
            block.p(px(16.)).pl(px(20.)).bg(color(0x512733)).child(div().absolute().top_0().bottom_0().left_0().w(px(4.)).bg(color(0xffb19c)))
        };
        block
            .child(div().text_color(color(0xffb19c)).child(paragraph("What to do")))
            .child(div().max_w(px(P_EXPLAIN)).child(paragraph(advice.to_owned())))
    });
    let column = div().min_w(px(0.)).flex().flex_col().child(div().max_w(px(P_EXPLAIN)).child(paragraph(reason.to_owned()))).children(advice);
    if lost { column } else { column.flex_1() }
}

/// `.fast-send-explanation p { max-width: 76ch }`.
const P_EXPLAIN: f32 = 76. * 7.;

fn saved_groups(app: &RbxApp, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> AnyElement {
    let state = &app.loadshare.state;
    let backdrop = Backdrop::new(card_fill());
    let groups = &state.status.groups;
    let (title, words) = if groups.is_empty() {
        ("Share groups", "Start a group or join one with a code. Everyone chooses what to download.")
    } else {
        ("Saved groups", "Choose a group to connect. You can be in one group at a time.")
    };
    let list: AnyElement = if groups.is_empty() {
        empty_note("No saved groups yet. Groups you create or join show up here.").into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(groups.iter().map(|saved| group_row(app, saved.id.clone(), saved.name.clone(), cx)))
            .into_any_element()
    };
    let enabled = state.live && !state.busy();
    card(app.loadshare.fit, &backdrop)
        .child(heading(icon(icons::WIFI, 26., color(0xffd0b5)).into_any_element(), title))
        .child(summary(words))
        .child(list)
        .child(
            div()
                .flex()
                .gap(px(14.))
                .child(icon_button("ls-create", &PRIMARY, Some(icon(icons::PLUS, 18., color(0xffe1ca)).into_any_element()), "Create group", enabled, hovered, &backdrop, cx, |app, cx| app.show_loadshare_form(Form::Create, cx)).flex_1().min_w(px(0.)))
                .child(icon_button("ls-join", &PRIMARY, Some(icon(icons::WIFI, 13., color(0xffe1ca)).into_any_element()), "Join group", enabled, hovered, &backdrop, cx, |app, cx| app.show_loadshare_form(Form::Join, cx)).flex_1().min_w(px(0.))),
        )
        .into_any_element()
}

/// One saved group: the row connects; the X, shown on hover, forgets it.
fn group_row(app: &RbxApp, id: String, name: String, cx: &mut Context<RbxApp>) -> AnyElement {
    let state = &app.loadshare.state;
    let enabled = !state.busy() && state.live;
    let key: SharedString = format!("group:{id}").into();
    let hover = enabled && app.loadshare.hovered.as_ref() == Some(&key);
    let forget_key: SharedString = format!("forget:{id}").into();
    let forget_hover = app.loadshare.hovered.as_ref() == Some(&forget_key);
    let ink = if hover { 0xfff0dc } else { 0xffe1ca };
    let row = div()
        .id(ElementId::Name(key.clone()))
        .relative()
        .h(px(52.))
        .flex()
        .items_center()
        .gap(px(12.))
        .pl(px(14.))
        .pr(px(62.))
        .bg(color(if hover { 0x713640 } else { 0x512733 }))
        .text_color(color(ink))
        .children(hover.then(|| div().absolute().top_0().left_0().size_full().border(px(2.)).border_color(color(0xa8535c))))
        .child(icon(icons::LOADSHARE, 20., color(0xffd0b5)))
        .child(div().flex_1().min_w(px(0.)).truncate().child(name.clone()));
    let row = hovered_by(row, key.clone(), cx);
    let row = if enabled { super::focus::focusable(row, cx) } else { row };
    let row = if enabled {
        let pick = id.clone();
        row.cursor_pointer()
            .active(|style| style.bg(color(0x88434c)))
            .on_click(cx.listener(move |app, _: &ClickEvent, _, cx| app.send(Command::Connect(pick.clone()), cx)))
    } else {
        row.cursor(gpui::CursorStyle::OperationNotAllowed)
    };
    // `li:not(:hover)` hides the X; the X itself counts as the row's hover.
    let show_forget = hover || forget_hover || app.loadshare.hovered.as_ref() == Some(&key);
    let forget_enabled = !state.busy();
    let forget = div()
        .id(ElementId::Name(forget_key.clone()))
        .absolute()
        .right(px(10.))
        .top(px(7.))
        .w(px(42.))
        .h(px(38.))
        .flex()
        .items_center()
        .justify_center()
        .border(px(2.))
        .border_color(color(0xd97b82))
        .bg(color(if forget_hover && forget_enabled { 0x563038 } else { 0xa14856 }))
        .text_color(color(0xffe1cc))
        .when(!show_forget, |d| d.invisible())
        .child(current_icon(icons::CLOSE, 16.));
    let forget = hovered_by(forget, forget_key, cx);
    let forget = if forget_enabled { super::focus::focusable(forget, cx).focus_visible(|d| d.visible()) } else { forget };
    let forget = if forget_enabled {
        let forget_id = id.clone();
        forget.cursor_pointer().on_click(cx.listener(move |app, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            app.loadshare.state.forget_group(&forget_id);
            cx.notify();
        }))
    } else {
        forget
    };
    div().relative().child(row).child(forget).into_any_element()
}

/// Records which dynamic control the pointer is over.
fn hovered_by(element: Stateful<gpui::Div>, key: SharedString, cx: &mut Context<RbxApp>) -> Stateful<gpui::Div> {
    element.on_hover(cx.listener(move |app, hovered: &bool, _, cx| {
        let current = &mut app.loadshare.hovered;
        if *hovered {
            *current = Some(key.clone());
        } else if current.as_ref() == Some(&key) {
            *current = None;
        }
        cx.notify();
    }))
}

fn empty_note(words: &'static str) -> gpui::Div {
    div().p(px(16.)).bg(color(0x3f212d)).text_color(color(0xf0c7bb)).border(px(2.)).border_dashed().border_color(color(0xa8535c)).child(paragraph(words))
}

/// A form's title, with an X that goes back to the saved groups.
fn form_heading(glyph: AnyElement, title: &'static str, cx: &mut Context<RbxApp>) -> gpui::Div {
    let close = div()
        .id("ls-form-close")
        .size(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .text_color(color(0xffcfbc))
        .hover(|style| style.text_color(color(0xfff1d4)))
        .child(current_icon(icons::CLOSE, 20.));
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .child(heading(glyph, title).flex_1().min_w(px(0.)))
        .child(clickable(close, true, cx, |app, cx| app.show_loadshare_form(Form::Groups, cx)))
}

fn field(caption: &'static str, input: &Entity<TextInput>, hint: Option<String>, help: Option<&'static str>) -> gpui::Div {
    let note = hint.as_ref().map(|h| (h.clone(), 0xffb5a1)).or(help.map(|h| (h.to_owned(), 0xf0c7bb)));
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(text(div(), Type::FIELD_LABEL).text_color(color(0xffdac8)).child(paragraph(caption)))
        .child(input.clone())
        .children(note.map(|(words, ink)| div().text_color(color(ink)).child(paragraph(words))))
}

/// Records a text field in tab order where it is placed.
fn registered(element: gpui::Div, input: &Entity<TextInput>, cx: &mut Context<RbxApp>) -> gpui::Div {
    let handle = input.read(cx).focus_handle(cx);
    super::focus::register(&handle, cx);
    element
}

fn submit(id: &'static str, words: &'static str, busy_words: &'static str, busy: bool, hovered: Option<&'static str>, backdrop: &Backdrop, cx: &mut Context<RbxApp>, on_click: impl Fn(&mut RbxApp, &mut Context<RbxApp>) + 'static) -> Stateful<gpui::Div> {
    let spinner = busy.then(|| chase(18., color(0xffe1ca)));
    icon_button(id, &PRIMARY, spinner, if busy { busy_words } else { words }, !busy, hovered, backdrop, cx, on_click)
}

fn create_form(app: &RbxApp, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> AnyElement {
    let state = &app.loadshare.state;
    let backdrop = Backdrop::new(card_fill());
    card(app.loadshare.fit, &backdrop)
        .child(form_heading(icon(icons::PLUS, 26., color(0xffd0b5)).into_any_element(), "Create group", cx))
        .child(summary("Send its code to invite people. Anyone in the group can invite others, and it goes on while you're away."))
        .child(registered(field("Group name", &app.loadshare.group_name, state.hints.group_name.clone(), None), &app.loadshare.group_name, cx))
        .child(submit("ls-create-submit", "Create group", "Creating", state.busy(), hovered, &backdrop, cx, |app, cx| app.create_group(cx)))
        .into_any_element()
}

fn join_form(app: &RbxApp, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> AnyElement {
    let state = &app.loadshare.state;
    let backdrop = Backdrop::new(card_fill());
    card(app.loadshare.fit, &backdrop)
        .child(form_heading(icon(icons::WIFI, 26., color(0xffd0b5)).into_any_element(), "Join group", cx))
        .child(summary("Paste the code someone in the group sent you. There's no password: the code is the key."))
        .child(registered(field("Group code", &app.loadshare.code, state.hints.code.clone(), Some("Group codes start with rbx3-.")), &app.loadshare.code, cx))
        .child(submit("ls-join-submit", "Join group", "Joining", state.busy(), hovered, &backdrop, cx, |app, cx| app.join_group(cx)))
        .into_any_element()
}

fn group_screen(app: &mut RbxApp, group: GroupStatus, hovered: Option<&'static str>, cx: &mut Context<RbxApp>, body: gpui::Div) -> gpui::Div {
    let state = &app.loadshare.state;
    let connected = group.phase == GroupPhase::Connected;
    let downloads = state.status.downloads.clone();
    let views = item_views(&group.items, &downloads, !connected);
    let mut body = body.child(group_bar(app, &group, hovered, cx));
    if connected {
        body = body.child(share_panel(app, &group, hovered, cx).mt(px(16.)));
    }
    body = body.children(app.loadshare.state.error.clone().map(action_error));
    if connected || !views.is_empty() {
        body = body.child(items(app, &views, connected, cx));
    }
    if group.phase == GroupPhase::Connecting {
        app.redraw_at(now_ms() - now_ms() % ANIMATION_STEP_MS + ANIMATION_STEP_MS, cx);
    }
    body
}

/// The group you're in, how it's going, and the ways out.
fn group_bar(app: &RbxApp, group: &GroupStatus, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> gpui::Div {
    let state = &app.loadshare.state;
    let backdrop = Backdrop::new(card_fill());
    let border = match group.phase {
        GroupPhase::Connected => 0x9fbd7f,
        GroupPhase::Connecting => 0xd6a99f,
        _ => 0xff9485,
    };
    let mark: AnyElement = match group.phase {
        GroupPhase::Connected => badge().into_any_element(),
        phase => div()
            .size(px(38.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .bg(color(0x351d28))
            .child(if phase == GroupPhase::Connecting { chase(24., color(0xffd0bc)) } else { icon(icons::WIFI_OFF, 26., color(0xffd294)).into_any_element() })
            .into_any_element(),
    };
    let fit = app.loadshare.fit;
    let copy = (group.phase == GroupPhase::Connected).then(|| copy_button(state.copied, hovered, &backdrop, cx));
    let leave = text_button("ls-leave", Some(icons::CLOSE), leave_label(group.phase), true, &backdrop, cx, |app, cx| app.leave_group(cx));
    let bar = div()
        .flex()
        .items_center()
        .gap(px(14.))
        .child(mark)
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .child(div().truncate().text_color(color(0xfff0dc)).child(group.name.clone()))
                .child(div().text_color(color(if group.phase == GroupPhase::Connected { 0xd9efb6 } else { 0xf0c7bb })).child(group_subtitle(group, &state.status.name))),
        )
        .child(div().flex_none().children(copy));
    // A grid in the web UI: at 800px the button takes a second row, right of the mark's column.
    let bar = if fit.stacked_bar {
        div().flex().flex_col().gap(px(14.)).child(bar).child(div().flex().justify_end().pl(px(38. + 14.)).child(leave))
    } else {
        bar.child(leave)
    };
    let (padding_y, padding_x) = match (fit.tight, fit.short) {
        // The card padding (18) wins over the bar's own, then its rows close to 10.
        (true, _) => (10., (18., 18.)),
        (false, true) => (10., (14., 16.)),
        (false, false) => (12., (14., 16.)),
    };
    let (_, gap) = fit.card();
    let lost = (group.phase == GroupPhase::Failed || group.phase == GroupPhase::Closed)
        .then_some(())
        .and(group.error.clone())
        .map(|error| div().flex().flex_col().items_start().mt(px(gap)).pt(px(12.)).border_t(px(2.)).border_color(color(0xa8535c)).text_color(color(0xffdac8)).child(explanation(error, true)));
    card_panel(border, &backdrop).div().pt(px(3. + padding_y)).pr(px(3. + padding_x.0)).pb(px(3. + padding_y)).pl(px(3. + padding_x.1)).child(bar).children(lost)
}

/// The connected badge: four colour layers of one 19-grid drawing at 2x.
fn badge() -> gpui::Div {
    div()
        .relative()
        .size(px(38.))
        .flex_none()
        .children(icons::CONNECTED_BADGE.map(|(glyph, ink)| div().absolute().top_0().left_0().child(icon(glyph, 38., color(ink)))))
}

/// "Share code" and "Copied" share one cell, so the button keeps its width.
fn copy_button(copied: bool, hovered: Option<&'static str>, backdrop: &Backdrop, cx: &mut Context<RbxApp>) -> Stateful<gpui::Div> {
    let face = |glyph, size_px, words: &'static str, shown: bool| {
        div()
            .col_start(1)
            .row_start(1)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .when(!shown, |d| d.invisible())
            .child(current_icon(glyph, size_px))
            .child(paragraph(words))
    };
    let hover = hovered == Some("ls-copy");
    let panel = Panel {
        background: Some(Fill::Solid(color(if hover { SMALL.hover_background } else { SMALL.background }))),
        border: 2.,
        border_color: Some(color(SMALL.border_color)),
        ..Default::default()
    };
    let element = panel
        .div()
        .id("ls-copy")
        .grid()
        .py(px(9. + 2.))
        .px(px(11. + 2.))
        .text_color(color(SMALL.text))
        .child(face(icons::SHARE, 13., "Share code", !copied))
        .child(face(icons::CHECK, 13., "Copied", copied));
    let _ = backdrop;
    clickable(track_hover(element, "ls-copy", cx), true, cx, |app, cx| app.copy_code(cx))
}

fn share_panel(app: &RbxApp, group: &GroupStatus, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> gpui::Div {
    let state = &app.loadshare.state;
    let backdrop = Backdrop::new(card_fill());
    let members = div()
        .flex()
        .flex_wrap()
        .gap_x(px(16.))
        .gap_y(px(4.))
        .text_color(color(0xf0c7bb))
        .child(status_tag(icons::WIFI, format!("{} online", group.members.len()), 0xd9efb6))
        .children(group.members.iter().map(|m| {
            let words = if m.you { format!("{} (you)", m.name) } else { m.name.clone() };
            div().text_color(color(if m.you { 0xfff0dc } else { 0xf0c7bb })).child(paragraph(words))
        }));
    let offline = (!group.offline.is_empty()).then(|| {
        div()
            .flex()
            .flex_wrap()
            .gap_x(px(16.))
            .gap_y(px(4.))
            .text_color(color(0xd6a99f))
            .child(status_tag(icons::WIFI_OFF, format!("{} offline", group.offline.len()), 0xf0c7bb))
            .children(group.offline.iter().map(|name| paragraph(name.clone())))
    });
    let enabled = !state.busy();
    let folder = state.status.save_folder.clone();
    let folder_hover = hovered == Some("ls-folder");
    let folder_button = div()
        .id("ls-folder")
        .flex_1()
        .min_w(px(240.))
        .flex()
        .items_center()
        .gap(px(8.))
        .py(px(4.))
        .px(px(8.))
        .bg(color(0x351d28))
        .border(px(2.))
        .border_color(color(if folder_hover { 0xc56673 } else { 0xa8535c }))
        .text_color(color(if folder_hover { 0xfff0dc } else { 0xffe1ca }))
        .child(current_icon(icons::FOLDER, 16.))
        .child(path(folder).flex_1().min_w(px(0.)));
    let folder_button = clickable(track_hover(folder_button, "ls-folder", cx), true, cx, |app, cx| app.open_folder(None, cx));
    let fit = app.loadshare.fit;
    card(fit, &backdrop)
        .when(fit.short, |card| card.py(px(3. + 14.)).gap(px(12.)))
        .child(heading(icon(icons::UPLOAD, 26., color(0xffd0b5)).into_any_element(), "Share with everyone"))
        .child(members)
        .children(offline)
        .child(
            div()
                .flex()
                .gap(px(14.))
                .child(icon_button("ls-share-files", &PRIMARY, Some(icon(icons::PLUS, 18., color(0xffe1ca)).into_any_element()), "Share files", enabled, hovered, &backdrop, cx, |app, cx| app.pick(pick_files, Command::Share, cx)).flex_1().min_w(px(0.)))
                .child(icon_button("ls-share-folder", &PRIMARY, Some(icon(icons::FOLDER, 18., color(0xffe1ca)).into_any_element()), "Share folder", enabled, hovered, &backdrop, cx, |app, cx| app.pick(pick_share_folder, Command::Share, cx)).flex_1().min_w(px(0.))),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(12.))
                .gap_y(px(if fit.short { 6. } else { 12. }))
                .pt(px(if fit.short { 10. } else { 14. }))
                .border_t(px(2.))
                .border_color(color(0xa8535c))
                .text_color(color(0xf0c7bb))
                .child(icon(icons::DOWNLOAD, 20., color(0xf0c7bb)))
                .child(div().flex_none().child(paragraph("Downloads go to")))
                .child(folder_button)
                .child(text_button("ls-change-folder", None, "Change", enabled, &backdrop, cx, |app, cx| app.pick(pick_save_folder, |mut paths| Command::SetSaveFolder(paths.remove(0)), cx))),
        )
}

fn status_tag(glyph: Glyph, words: String, ink: u32) -> gpui::Div {
    div().flex().items_center().gap(px(8.)).text_color(color(ink)).child(icon(glyph, 13., color(ink))).child(paragraph(words))
}

/// The shared items: a heading, then a card per item, in a list that scrolls.
fn items(app: &RbxApp, views: &[ItemView], connected: bool, cx: &mut Context<RbxApp>) -> gpui::Div {
    let heading = div()
        .flex()
        .justify_between()
        .gap(px(12.))
        .text_color(color(0xf0c7bb))
        .child(paragraph(if connected { "Shared items" } else { "Your downloads" }))
        .child(paragraph(items_note(views)));
    let rows: Vec<AnyElement> = if views.is_empty() {
        vec![empty_note("Nothing shared yet. Share files or a folder to make them available to everyone here.").into_any_element()]
    } else {
        views.iter().map(|view| item_row(app, view, cx)).collect()
    };
    let handle = app.loadshare.items.clone();
    let list = div()
        .id("ls-items")
        .track_scroll(&handle)
        .overflow_y_scroll()
        .flex_1()
        .min_h(px(0.))
        .pt(px(4.))
        .pr(px(7. + SCROLLBAR))
        .pb(px(8.))
        .pl(px(4.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(heading)
        .children(rows);
    // Extends into the page margins for the card shadows and the scrollbar.
    div()
        .relative()
        .flex_1()
        .min_h(px(0.))
        .flex()
        .flex_col()
        .mt(px(12.))
        .mr(px(-19.))
        .ml(px(-4.))
        .child(list)
        .child(scrollbar(handle))
}

const SCROLLBAR: f32 = 12.;

/// `.fast-send-items::-webkit-scrollbar`: a dark track and a bevelled thumb.
fn scrollbar(handle: ScrollHandle) -> impl IntoElement {
    canvas(|_, _, _| {}, move |bounds, _, window, _| {
        let max = f32::from(handle.max_offset().y);
        if max <= 0. {
            return;
        }
        let track = Bounds::new(point(bounds.right() - px(SCROLLBAR), bounds.top()), size(px(SCROLLBAR), bounds.size.height));
        window.paint_quad(fill(track, color(0x351d28)));
        let height = f32::from(bounds.size.height);
        let thumb_height = (height * height / (height + max)).max(18.);
        let scrolled = -f32::from(handle.offset().y) / max;
        let top = track.top() + px((height - thumb_height) * scrolled);
        let thumb = Bounds::new(point(track.left() + px(2.), top + px(2.)), size(px(SCROLLBAR - 4.), px(thumb_height - 4.)));
        let w = thumb.size.width;
        let h = thumb.size.height;
        window.paint_quad(fill(thumb, color(0xce6971)));
        // inset 2px 2px #ed9090, then inset -2px -2px #994d57 above it.
        window.paint_quad(fill(Bounds::new(thumb.origin, size(w, px(2.))), color(0xed9090)));
        window.paint_quad(fill(Bounds::new(thumb.origin, size(px(2.), h)), color(0xed9090)));
        window.paint_quad(fill(Bounds::new(point(thumb.left(), thumb.bottom() - px(2.)), size(w, px(2.))), color(0x994d57)));
        window.paint_quad(fill(Bounds::new(point(thumb.right() - px(2.), thumb.top()), size(px(2.), h)), color(0x994d57)));
    })
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// An item's colours: green for what you download, peach for your own.
struct Ink {
    ink: u32,
    fill: u32,
    shade: u32,
}

fn ink_of(view: &ItemView) -> Ink {
    if view.mine() { Ink { ink: 0xffd0b5, fill: 0xffb19c, shade: 0xce6971 } } else { Ink { ink: 0xd9efb6, fill: 0xbed79e, shade: 0x9fbd7f } }
}

fn item_row(app: &RbxApp, view: &ItemView, cx: &mut Context<RbxApp>) -> AnyElement {
    let phase = view.row_phase();
    let colours = ink_of(view);
    let backdrop = Backdrop::new(card_fill());
    let border = if phase == "failed" { 0xff9485 } else { 0xce6971 };
    let name = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .min_w(px(0.))
        .text_color(color(0xfff0dc))
        .children(view.item.is_some_and(|i| i.folder).then(|| label_icon(icons::FOLDER, 16.)))
        .child(div().min_w(px(0.)).truncate().child(view.name().to_owned()));
    let state_ink = match phase {
        "paused" => 0xf0c7bb,
        "failed" => 0xffb5a1,
        _ => colours.ink,
    };
    let state = view.state().map(|words| {
        let glyph = match phase {
            "done" => Some(icons::CHECK),
            "failed" => Some(icons::ALERT),
            _ => None,
        };
        div().flex().items_center().gap(px(8.)).text_color(color(state_ink)).children(glyph.map(|g| current_icon(g, 18.))).child(paragraph(words))
    });
    let narrow = app.loadshare.fit.narrow_items;
    let text_block = div().flex_1().min_w(px(0.)).child(name).child(div().text_color(color(0xf0c7bb)).child(paragraph(view.summary())));
    let action = div().flex_none().children(item_button(app, view, cx));
    let head = if narrow {
        // The web UI's grid: the state takes a second row under the name, the button spans both.
        // An empty second row still keeps its 12px gap.
        let first = div().flex().items_center().gap(px(12.)).min_w(px(0.)).child(direction(view, &colours)).child(text_block);
        let left = div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(12.)).child(first).child(div().pl(px(34. + 12.)).children(state));
        div().flex().items_center().gap(px(12.)).min_w(px(0.)).child(left).child(action)
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .min_w(px(0.))
            .child(direction(view, &colours))
            .child(text_block)
            .child(div().flex_none().children(state))
            .child(action)
    };
    let meter = view.shows_meter().then(|| meter(view, &colours, phase));
    let stats = match (view.error(), view.progress().filter(|_| view.shows_meter())) {
        (Some(error), _) => Some(div().text_color(color(0xf0c7bb)).child(explanation(error, false))),
        (None, Some(progress)) => Some(
            div()
                .flex()
                .items_center()
                .gap(px(16.))
                .text_color(color(0xf0c7bb))
                .child(div().flex_1().child(paragraph(progress)))
                .children(view.speed().map(|speed| {
                    div()
                        .flex()
                        .justify_end()
                        .when(!narrow, |rate| rate.gap(px(24.)))
                        .when(narrow, |rate| rate.flex_wrap().gap_x(px(12.)).gap_y(px(2.)))
                        .child(div().text_color(color(0xffe1ca)).child(paragraph(speed)))
                        .child(paragraph(view.time_left().unwrap_or_default()))
                })),
        ),
        (None, None) => None,
    };
    if view.download.is_some_and(|d| d.phase == "transferring") {
        let now = now_ms();
        app_redraw(app, now - now % 250 + 250, cx);
    }
    card_panel(border, &backdrop)
        .div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(10.))
        .py(px(3. + 14.))
        .px(px(3. + 18.))
        .child(head)
        .children(meter)
        .children(stats)
        .into_any_element()
}

/// Stepped animations ask for a redraw; rendering borrows the app immutably, so it is deferred.
fn app_redraw(_app: &RbxApp, due: u64, cx: &mut Context<RbxApp>) {
    let entity = cx.entity();
    cx.defer(move |cx| entity.update(cx, |app, cx| app.redraw_at(due, cx)));
}

/// The row's arrow: its colours say what is happening to the item.
fn direction(view: &ItemView, c: &Ink) -> impl IntoElement {
    let phase = view.row_phase();
    let activity = view.activity();
    let ring = shadow(0., 0., 2., color(0x351d28));
    let inset = |dy: f32, spread: f32, ink: u32| Shadow { dx: 0., dy, spread, color: color(ink) };
    let (ink, background, insets): (u32, u32, Vec<Shadow>) = match (phase, activity) {
        (_, Activity::Idle) if view.mine() => (c.ink, 0x59303a, vec![inset(0., 2., c.shade)]),
        ("pausing" | "paused", _) => (0xffd294, 0x384031, vec![inset(-4., 0., 0xf3c08b)]),
        ("done", _) => (0xe2efc7, 0x384031, vec![inset(0., 3., c.fill)]),
        ("failed", _) => (0xff9485, 0x384031, vec![inset(0., 3., 0xff9485)]),
        ("offered", _) => (c.shade, 0x351d28, vec![]),
        (_, Activity::Checking) => (0x384031, 0xffd294, vec![inset(0., 2., c.shade)]),
        _ => (0x351d28, c.fill, vec![inset(3., 0., c.ink), inset(-3., 0., c.shade)]),
    };
    let glyph = if view.mine() { icons::UPLOAD } else { icons::DOWNLOAD };
    Panel { background: Some(Fill::Solid(color(background))), inset: insets, outer: vec![ring], ..Default::default() }
        .div()
        .flex_none()
        .size(px(34.))
        .flex()
        .items_center()
        .justify_center()
        .child(icon(glyph, 24., color(ink)))
}

/// The progress meter: striped segments over the item's colour, a glint while it moves.
fn meter(view: &ItemView, c: &Ink, phase: &str) -> impl IntoElement {
    let (fill_ink, shade, glint) = if phase == "paused" || phase == "failed" { (0xd6a99f, 0xbf898a, 0xf0c7bb) } else { (c.fill, c.shade, c.ink) };
    let percent = view.percent() as f32;
    let moving = phase == "transferring";
    let bar = canvas(|_, _, _| {}, move |bounds, _, window, _| {
        let width = bounds.size.width * (percent / 100.);
        if width <= px(0.) {
            return;
        }
        let span = Bounds::new(bounds.origin, size(width, bounds.size.height));
        window.with_content_mask(Some(gpui::ContentMask { bounds: span }), |window| {
            window.paint_quad(fill(span, color(fill_ink)));
            if moving {
                // `fast-send-flow`: a 10px glint every 96px, stepping 12px each quarter second.
                let step = (now_ms() % 2000 / 250) as f32 * 12.;
                let mut x = step - 96.;
                while px(x) < width {
                    window.paint_quad(fill(Bounds::new(point(span.left() + px(x), span.top() + px(2.)), size(px(10.), px(4.))), color(glint)));
                    x += 96.;
                }
            }
            let mut x = 10.;
            while px(x) < width {
                window.paint_quad(fill(Bounds::new(point(span.left() + px(x), span.top()), size(px(2.), span.size.height)), color(0x351d28)));
                x += 12.;
            }
            window.paint_quad(fill(Bounds::new(point(span.left(), span.bottom() - px(3.)), size(width, px(3.))), color(shade)));
        });
    })
    .size_full();
    Panel {
        background: Some(Fill::Solid(color(0x351d28))),
        border: 2.,
        border_color: Some(color(0xc56673)),
        outer: vec![shadow(0., 0., 2., color(0x24121c))],
        ..Default::default()
    }
    .div()
    .h(px(20.))
    .child(bar)
}

/// Download is a small button; every other row action is an icon key.
fn item_button(app: &RbxApp, view: &ItemView, cx: &mut Context<RbxApp>) -> Option<AnyElement> {
    let action = view.action()?;
    let id = view.id().to_owned();
    let key: SharedString = format!("item:{id}").into();
    let hover = app.loadshare.hovered.as_ref() == Some(&key);
    let enabled = action != ItemAction::Pausing;
    if action == ItemAction::Download {
        let panel = Panel {
            background: Some(Fill::Solid(color(if hover { SMALL.hover_background } else { SMALL.background }))),
            border: 2.,
            border_color: Some(color(SMALL.border_color)),
            ..Default::default()
        };
        let element = panel.div().id(ElementId::Name(key.clone())).py(px(9. + 2.)).px(px(11. + 2.)).text_color(color(SMALL.text)).child(label("Download"));
        let element = super::focus::focusable(hovered_by(element, key, cx), cx).cursor_pointer().active(|s| s.top(px(1.)));
        return Some(element.on_click(cx.listener(move |app, _: &ClickEvent, _, cx| app.item_action(action, id.clone(), cx))).into_any_element());
    }
    let (face, light, edge) = match action {
        ItemAction::Pause | ItemAction::Pausing => (0xffb19c, 0xffd0b5, 0xce6971),
        ItemAction::Resume => (0xbed79e, 0xd9efb6, 0x9fbd7f),
        ItemAction::Show => (0xd6a99f, 0xf0c7bb, 0xbf898a),
        _ => (0xed7b80, 0xed9090, 0xa8535c),
    };
    let glyph = match action {
        ItemAction::Pause | ItemAction::Pausing => icons::PAUSE,
        ItemAction::Resume => icons::PLAY,
        ItemAction::Show => icons::FOLDER,
        _ => icons::CLOSE,
    };
    let lit = hover && enabled;
    let panel = Panel {
        background: Some(Fill::Solid(color(if lit { light } else { face }))),
        border: 2.,
        border_color: Some(color(if lit { 0xfff0dc } else { 0x24121c })),
        inset: vec![shadow(0., 3., 0., color(light)), shadow(0., -4., 0., color(edge))],
        outer: vec![shadow(0., 2., 0., color(0x24121c))],
        ..Default::default()
    };
    let element = panel
        .div()
        .id(ElementId::Name(key.clone()))
        .size(px(42.))
        .flex()
        .items_center()
        .justify_center()
        .child(icon(glyph, if action == ItemAction::Resume { 16. } else { 24. }, color(0x351d28)));
    let element = hovered_by(element, key, cx);
    let element = if enabled {
        super::focus::focusable(element, cx).cursor_pointer().on_click(cx.listener(move |app, _: &ClickEvent, _, cx| app.item_action(action, id.clone(), cx)))
    } else {
        fade_when_disabled(element, false, &Backdrop::new(card_fill()), vec![]).cursor(gpui::CursorStyle::OperationNotAllowed)
    };
    Some(element.into_any_element())
}

