//! LoadShare: share files with a group (`FastSendPage.tsx`, `fast-send.css`).

mod controller;
mod forms;
mod group;
mod items;

use crate::{
    app::RbxApp,
    design::{icons, layout::Layout, theme::*},
    model::loadshare::{self as model, explain, item_views, Form, LoadShareState},
    paint::{icon, paragraph, Glyph},
    ui::{
        tools::LOADSHARE,
        widgets::{
            text_field::{InputEvent, TextInput},
            tool_heading, Backdrop, CHASE_STEP_MS,
        },
    },
};
use gpui::{div, prelude::*, px, AnyElement, Context, Div, Entity, ScrollHandle, Task, Window};
use items::{GLINT_STEP_MS, ITEM_PADDING};
use rbx_core::addons::loadshare::{DownloadPhase, GroupPhase, GroupStatus};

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
    pub focus_next: Option<Field>,
    pub items: ScrollHandle,
    /// A test view scroll, applied once the list can scroll that far.
    pub scroll_to: Option<f32>,
    pub poll: Option<Task<()>>,
    pub copied: Option<Task<()>>,
    /// This frame's breakpoints.
    pub fit: Fit,
}

/// fast-send.css's breakpoints, beside the app-wide ones in [`Layout`].
#[derive(Clone, Copy, Default)]
pub struct Fit {
    /// `max-width: 1050px`: cards pad 18 and space their rows 12 apart.
    pub tight: bool,
    /// `max-height: 780px` or `max-width: 1050px`: the group bar, share card and save row close up.
    pub short: bool,
    /// `max-width: 800px`: the group bar's leave button drops below its name.
    pub stacked_bar: bool,
    /// `@container (max-width: 520px)` on an item's content: its state goes under its name.
    pub narrow_items: bool,
}

impl Fit {
    pub fn of(layout: Layout) -> Fit {
        let tight = layout.width <= 1050.;
        Fit {
            tight,
            short: tight || layout.height <= 780.,
            stacked_bar: layout.width <= 800.,
            // An item spans the content width (the list's margins and padding cancel); 42 is its border and padding.
            narrow_items: layout.content_width() - 2. * (3. + ITEM_PADDING.1) <= 520.,
        }
    }

    /// A card's padding and row gap.
    pub fn card(self) -> (f32, f32) {
        if self.tight { (18., 12.) } else { (22., 16.) }
    }
}

impl LoadShare {
    /// When the page's next animation step is due, given `next(step)`: the
    /// connecting and busy chases, and the glint on moving meters.
    pub fn next_frame(&self, next: impl Fn(u64) -> u64) -> Option<u64> {
        let state = &self.state;
        let group = state.status.group.as_ref();
        let chase = state.busy() || group.is_some_and(|g| g.phase == GroupPhase::Connecting);
        let glint = group.is_some() && state.status.downloads.iter().any(|d| d.phase == DownloadPhase::Transferring);
        chase.then(|| next(CHASE_STEP_MS)).into_iter().chain(glint.then(|| next(GLINT_STEP_MS))).min()
    }

    /// Builds the fields and routes their events to the app.
    pub fn new(live: bool, window: &mut Window, cx: &mut Context<RbxApp>) -> Self {
        let group_name = cx.new(|cx| TextInput::new(32, window, cx));
        let code = cx.new(|cx| TextInput::new(200, window, cx));
        let name = cx.new(|cx| TextInput::new(32, window, cx));
        cx.subscribe(&group_name, |app, _, event, cx| match event {
            InputEvent::Changed(text) => app.loadshare_edit(|s| s.set_group_name(text.clone()), cx),
            InputEvent::Submit => app.loadshare_do(LoadShareState::create_group, cx),
            InputEvent::Blur => {}
        })
        .detach();
        cx.subscribe(&code, |app, _, event, cx| match event {
            InputEvent::Changed(text) => app.loadshare_edit(|s| s.set_code_input(text.clone()), cx),
            InputEvent::Submit => app.loadshare_do(LoadShareState::join, cx),
            InputEvent::Blur => {}
        })
        .detach();
        cx.subscribe_in(&name, window, |app, _, event, window, cx| match event {
            InputEvent::Changed(text) => app.loadshare_edit(|s| s.set_name(text.clone()), cx),
            // Enter leaves the field, which saves it.
            InputEvent::Submit => window.focus(&app.focus, cx),
            InputEvent::Blur => app.loadshare_do(LoadShareState::save_name, cx),
        })
        .detach();
        Self {
            state: LoadShareState::new(live),
            group_name,
            code,
            name,
            focus_next: None,
            items: ScrollHandle::new(),
            scroll_to: None,
            poll: None,
            copied: None,
            fit: Fit::default(),
        }
    }

    /// Starts over, for entering or leaving the UI test view.
    pub fn reset(&mut self, live: bool) {
        self.state = LoadShareState::new(live);
        self.copied = None;
    }
}

fn card(fit: Fit, backdrop: &Backdrop) -> Div {
    let (padding, gap) = fit.card();
    backdrop.card(colors::CARD_BORDER).padded(padding, padding).column().gap(px(gap))
}

/// An `h2`: 26px artwork and a card title, 12px apart.
fn heading(glyph: Glyph, title: &'static str) -> Div {
    text(div(), Type::CARD_TITLE)
        .row()
        .gap(px(12.))
        .child(icon(glyph, 26., colors::SEND_INK))
        .child(paragraph(title))
}

/// `.fast-send-page p { max-width: 72ch }`: 72 of the 7px digit advance.
const P_MAX: f32 = 72. * 7.;

fn summary(words: &'static str) -> Div {
    div().max_w(px(P_MAX)).text_color(colors::DESCRIPTION).child(paragraph(words))
}

pub fn page(app: &mut RbxApp, layout: Layout, cx: &mut Context<RbxApp>) -> AnyElement {
    app.loadshare.fit = Fit::of(layout);
    let app = &*app;
    let state = &app.loadshare.state;
    let connected = state.in_group();
    let head = tool_heading(&LOADSHARE, layout, cx);
    let mut body = div().column();
    if !state.live {
        body = body.child(callout(paragraph(model::NOT_LIVE)).max_w(px(P_MAX)));
    }
    let body = match &state.status.group {
        Some(group) => group_screen(app, group, cx, body),
        None => {
            let form = match state.form {
                Form::Groups => forms::saved_groups(app, cx),
                Form::Create => forms::create_form(app, cx),
                Form::Join => forms::join_form(app, cx),
            };
            body.child(form).children(app.loadshare.state.error.clone().map(action_error))
        }
    };
    let page = text(div(), Type::BODY).column().child(head);
    if connected {
        // The controls keep their height; the shared items take the rest and scroll.
        page.h(px(layout.content_height())).child(body.flex_1().min_h(px(0.))).into_any_element()
    } else {
        page.child(body).into_any_element()
    }
}

fn group_screen(app: &RbxApp, group: &GroupStatus, cx: &mut Context<RbxApp>, body: Div) -> Div {
    let connected = group.phase == GroupPhase::Connected;
    let views = item_views(&group.items, &app.loadshare.state.status.downloads, !connected);
    let mut body = body.child(group::group_bar(app, group, cx));
    if connected {
        body = body.child(group::share_panel(app, group, cx).mt(px(16.)));
    }
    body = body.children(app.loadshare.state.error.clone().map(action_error));
    if connected || !views.is_empty() {
        body = body.child(items::items(app, &views, connected, cx));
    }
    body
}

/// `.fast-send-note` and `.fast-send-error`: a peach bar at the left.
fn callout(content: impl IntoElement) -> Div {
    div()
        .relative()
        .p(px(16.))
        .pl(px(20.))
        .text_color(colors::NOTE_TEXT)
        .bg(colors::INSET)
        .child(div().absolute().top_0().bottom_0().left_0().w(px(4.)).bg(colors::SEND_FILL))
        .child(content)
}

fn action_error(message: String) -> Div {
    callout(div().flex().gap(px(12.)).child(icon(icons::ALERT, 20., colors::NOTE_TEXT)).child(explanation(message, false))).mt(px(16.))
}

/// A backend error, with any "What to do:" advice set apart below the reason.
/// Under a failed group (`.fast-send-lost`) the advice is a ruled block as wide as its text.
fn explanation(message: String, lost: bool) -> Div {
    let (reason, advice) = explain(&message);
    let advice = advice.map(|advice| {
        let content = div()
            .column()
            .gap(px(10.))
            .child(div().text_color(colors::SEND_FILL).child(paragraph("What to do")))
            .child(div().max_w(px(P_EXPLAIN)).child(paragraph(advice.to_owned())));
        // `.fast-send-advice` is a callout, ruled off instead inside a lost group's bar.
        if lost { content.pt(px(12.)).border_t(px(2.)).border_color(colors::BORDER) } else { callout(content) }.mt(px(12.))
    });
    let column = div().min_w(px(0.)).column().child(div().max_w(px(P_EXPLAIN)).child(paragraph(reason.to_owned()))).children(advice);
    if lost { column } else { column.flex_1() }
}

/// `.fast-send-explanation p { max-width: 76ch }`.
const P_EXPLAIN: f32 = 76. * 7.;

fn empty_note(words: &'static str) -> Div {
    div().p(px(16.)).bg(color(0x3f212d)).text_color(colors::CARD_TEXT).border(px(2.)).border_dashed().border_color(colors::BORDER).child(paragraph(words))
}
