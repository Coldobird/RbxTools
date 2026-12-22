//! Outside a group: the saved groups, and the forms that create or join one.

use super::{card, empty_note, heading, hovered_by, summary};
use crate::{
    app::RbxApp,
    design::{icons, theme::*},
    model::loadshare::{Command, Form, LoadShareState},
    paint::{current_icon, icon, paragraph},
    ui::{
        focus,
        widgets::{card_fill, chase, clickable, icon_button, text_field::TextInput, Backdrop, PRIMARY},
    },
};
use gpui::{div, prelude::*, px, AnyElement, ClickEvent, Context, ElementId, Entity, Focusable, SharedString, Stateful};

pub fn saved_groups(app: &RbxApp, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> AnyElement {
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
pub fn group_row(app: &RbxApp, id: String, name: String, cx: &mut Context<RbxApp>) -> AnyElement {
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
    let row = if enabled { focus::focusable(row, cx) } else { row };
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
    let forget = if forget_enabled { focus::focusable(forget, cx).focus_visible(|d| d.visible()) } else { forget };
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

/// A form's title, with an X that goes back to the saved groups.
pub fn form_heading(glyph: AnyElement, title: &'static str, cx: &mut Context<RbxApp>) -> gpui::Div {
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

pub fn field(caption: &'static str, input: &Entity<TextInput>, hint: Option<String>, help: Option<&'static str>) -> gpui::Div {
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
pub fn registered(element: gpui::Div, input: &Entity<TextInput>, cx: &mut Context<RbxApp>) -> gpui::Div {
    let handle = input.read(cx).focus_handle(cx);
    focus::register(&handle, cx);
    element
}

pub fn submit(id: &'static str, words: &'static str, busy_words: &'static str, app: &RbxApp, backdrop: &Backdrop, cx: &mut Context<RbxApp>, on_click: impl Fn(&mut RbxApp, &mut Context<RbxApp>) + 'static) -> Stateful<gpui::Div> {
    let (busy, hovered) = (app.loadshare.state.busy(), app.hovered);
    let spinner = busy.then(|| chase(18., color(0xffe1ca)));
    icon_button(id, &PRIMARY, spinner, if busy { busy_words } else { words }, !busy, hovered, backdrop, cx, on_click)
}

pub fn create_form(app: &RbxApp, cx: &mut Context<RbxApp>) -> AnyElement {
    let state = &app.loadshare.state;
    let backdrop = Backdrop::new(card_fill());
    card(app.loadshare.fit, &backdrop)
        .child(form_heading(icon(icons::PLUS, 26., color(0xffd0b5)).into_any_element(), "Create group", cx))
        .child(summary("Send its code to invite people. Anyone in the group can invite others, and it goes on while you're away."))
        .child(registered(field("Group name", &app.loadshare.group_name, state.hints.group_name.clone(), None), &app.loadshare.group_name, cx))
        .child(submit("ls-create-submit", "Create group", "Creating", app, &backdrop, cx, |app, cx| app.loadshare_do(LoadShareState::create_group, cx)))
        .into_any_element()
}

pub fn join_form(app: &RbxApp, cx: &mut Context<RbxApp>) -> AnyElement {
    let state = &app.loadshare.state;
    let backdrop = Backdrop::new(card_fill());
    card(app.loadshare.fit, &backdrop)
        .child(form_heading(icon(icons::WIFI, 26., color(0xffd0b5)).into_any_element(), "Join group", cx))
        .child(summary("Paste the code someone in the group sent you. There's no password: the code is the key."))
        .child(registered(field("Group code", &app.loadshare.code, state.hints.code.clone(), Some("Group codes start with rbx3-.")), &app.loadshare.code, cx))
        .child(submit("ls-join-submit", "Join group", "Joining", app, &backdrop, cx, |app, cx| app.loadshare_do(LoadShareState::join, cx)))
        .into_any_element()
}
