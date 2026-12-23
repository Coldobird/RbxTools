//! Outside a group: the saved groups, and the forms that create or join one.

use super::{card, empty_note, heading, summary};
use crate::{
    app::RbxApp,
    design::{icons, theme::*},
    model::loadshare::{Command, Form, LoadShareState},
    paint::{current_icon, icon, paragraph, Glyph},
    ui::{
        hover::{is_hovered, track_hover},
        widgets::{
            button, chase, clickable, fade,
            text_field::{placed, TextInput},
            tip, Backdrop, Handler, CARD_FILL, PRIMARY,
        },
    },
};
use gpui::{div, prelude::*, px, AnyElement, Context, Div, ElementId, Entity, Stateful};
use rbx_core::addons::loadshare::GroupEntry;

pub fn saved_groups(app: &RbxApp, cx: &mut Context<RbxApp>) -> AnyElement {
    let state = &app.loadshare.state;
    let backdrop = Backdrop::new(CARD_FILL);
    let groups = &state.status.groups;
    let (title, words) = if groups.is_empty() {
        ("Share groups", "Start a group or join one with a code. Everyone chooses what to download.")
    } else {
        ("Saved groups", "Choose a group to connect. You can be in one group at a time.")
    };
    let list = if groups.is_empty() {
        empty_note("No saved groups yet. Groups you create or join show up here.")
    } else {
        div().column().gap(px(8.)).children(groups.iter().map(|saved| group_row(state, saved, cx)))
    };
    let enabled = state.live && !state.busy();
    let mut open = |id, glyph, side, words, form| {
        button(id, &PRIMARY, words).icon(glyph, side).enabled(enabled, &backdrop).on_click(cx, move |app, cx| app.show_loadshare_form(form, cx)).fill_width()
    };
    let buttons = [open("ls-create", icons::PLUS, 18., "Create group", Form::Create), open("ls-join", icons::WIFI, 13., "Join group", Form::Join)];
    card(app.loadshare.fit, &backdrop)
        .child(heading(icons::WIFI, title))
        .child(summary(words))
        .child(list)
        .child(div().flex().gap(px(14.)).children(buttons))
        .into_any_element()
}

/// One saved group: the row connects; the X, shown on hover, forgets it.
fn group_row(state: &LoadShareState, saved: &GroupEntry, cx: &mut Context<RbxApp>) -> Div {
    let enabled = !state.busy() && state.live;
    let row_id = ElementId::from(format!("group:{}", saved.id));
    let forget_id = ElementId::from(format!("forget:{}", saved.id));
    let (over_row, over_forget) = (is_hovered(&row_id, cx), is_hovered(&forget_id, cx));
    let hover = enabled && over_row;
    let row = div()
        .id(row_id)
        .relative()
        .h(px(52.))
        .row()
        .gap(px(12.))
        .pl(px(14.))
        .pr(px(62.))
        .bg(if hover { colors::NAV_HOVER } else { colors::INSET })
        .text_color(if hover { colors::HIGHLIGHT } else { colors::BUTTON_TEXT })
        .children(hover.then(|| div().cover().border(px(2.)).border_color(colors::BORDER)))
        .child(icon(icons::LOADSHARE, 20., colors::SEND_INK))
        .child(div().fill_width().truncate().child(saved.name.clone()));
    let id = saved.id.clone();
    let row = clickable(track_hover(row, cx), enabled, cx, move |app, cx| app.send(Command::Connect(id.clone()), cx));
    // Only the row's colour answers a press.
    let row = row.when(enabled, |row| row.active(|style| style.bg(colors::NAV_ACTIVE)));
    // Disabled, its words fade but not the row behind them.
    let behind = Backdrop::new(colors::INSET);
    let row = if enabled { row } else { fade(row, &behind, vec![]) };

    let can_forget = !state.busy();
    let forget = div()
        .id(forget_id)
        .absolute()
        .right(px(10.))
        .top(px(7.))
        .w(px(42.))
        .h(px(38.))
        .centered()
        .border(px(2.))
        .border_color(colors::SMALL_BORDER)
        .bg(color(if over_forget && can_forget { 0x563038 } else { 0xa14856 }))
        .text_color(colors::SMALL_TEXT)
        // `li:not(:hover)` hides the X; the X itself counts as the row's hover.
        .when(!over_row && !over_forget, |x| x.invisible())
        .child(current_icon(icons::CLOSE, 16.));
    let id = saved.id.clone();
    let forget = clickable(track_hover(forget, cx), can_forget, cx, move |app, cx| {
        cx.stop_propagation();
        app.loadshare_edit(|state| state.forget_group(&id), cx);
    });
    let forget = forget.when(can_forget, |x| x.focus_visible(|style| style.visible()).active(|style| style.top(px(8.))));
    let forget = if can_forget { forget } else { fade(forget, &behind, vec![]) };
    div().relative().child(row).child(tip(forget, format!("Forget {}", saved.name)))
}

/// A form's title, with an X that goes back to the saved groups.
fn form_heading(glyph: Glyph, title: &'static str, cx: &mut Context<RbxApp>) -> Div {
    let close = div()
        .id("ls-form-close")
        .size(px(32.))
        .centered()
        .text_color(colors::CLOSE)
        .hover(|style| style.text_color(colors::CLOSE_HOVER))
        .child(current_icon(icons::CLOSE, 20.));
    div()
        .row()
        .gap(px(16.))
        .child(heading(glyph, title).fill_width())
        .child(tip(clickable(close, true, cx, |app, cx| app.show_loadshare_form(Form::Groups, cx)), "Cancel"))
}

fn field(caption: &'static str, input: &Entity<TextInput>, hint: &Option<String>, help: Option<&'static str>, cx: &mut Context<RbxApp>) -> Div {
    let note = hint.clone().map(|hint| (hint, colors::ERROR_HINT)).or(help.map(|help| (help.to_owned(), colors::CARD_TEXT)));
    div()
        .column()
        .gap(px(8.))
        .child(text(div(), Type::FIELD_LABEL).text_color(colors::NOTE_TEXT).child(paragraph(caption)))
        .child(placed(input, cx))
        .children(note.map(|(words, ink)| div().text_color(ink).child(paragraph(words))))
}

fn submit(id: &'static str, words: &'static str, busy_words: &'static str, app: &RbxApp, backdrop: &Backdrop, cx: &mut Context<RbxApp>, handler: impl Handler) -> Stateful<Div> {
    let busy = app.loadshare.state.busy();
    button(id, &PRIMARY, if busy { busy_words } else { words })
        .leading(busy.then(|| chase(18., colors::BUTTON_TEXT)))
        .enabled(!busy, backdrop)
        .on_click(cx, handler)
}

pub fn create_form(app: &RbxApp, cx: &mut Context<RbxApp>) -> AnyElement {
    let backdrop = Backdrop::new(CARD_FILL);
    let hint = &app.loadshare.state.hints.group_name;
    card(app.loadshare.fit, &backdrop)
        .child(form_heading(icons::PLUS, "Create group", cx))
        .child(summary("Send its code to invite people. Anyone in the group can invite others, and it goes on while you're away."))
        .child(field("Group name", &app.loadshare.group_name, hint, None, cx))
        .child(submit("ls-create-submit", "Create group", "Creating", app, &backdrop, cx, |app, cx| app.loadshare_do(LoadShareState::create_group, cx)))
        .into_any_element()
}

pub fn join_form(app: &RbxApp, cx: &mut Context<RbxApp>) -> AnyElement {
    let backdrop = Backdrop::new(CARD_FILL);
    let hint = &app.loadshare.state.hints.code;
    card(app.loadshare.fit, &backdrop)
        .child(form_heading(icons::WIFI, "Join group", cx))
        .child(summary("Paste the code someone in the group sent you. There's no password: the code is the key."))
        .child(field("Group code", &app.loadshare.code, hint, Some("Group codes start with rbx3-."), cx))
        .child(submit("ls-join-submit", "Join group", "Joining", app, &backdrop, cx, |app, cx| app.loadshare_do(LoadShareState::join, cx)))
        .into_any_element()
}
