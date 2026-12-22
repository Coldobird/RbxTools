//! Inside a group: its bar, who is in it, and sharing with everyone.

use super::{
    card,
    controller::{pick_files, pick_save_folder, pick_share_folder, Picker},
    explanation, heading,
};
use crate::{
    app::RbxApp,
    design::{icons, theme::*},
    model::loadshare::{group_subtitle, leave_label, Command, LoadShareState},
    paint::{current_icon, icon, paragraph, path, Glyph},
    ui::{
        hover::{is_hovered, track_hover},
        widgets::{button, chase, clickable, text_button, tip, Backdrop, CARD_FILL, PRIMARY, SMALL},
    },
};
use gpui::{div, prelude::*, px, AnyElement, Context, Div, ElementId, Rgba, Stateful};
use rbx_core::addons::loadshare::{GroupPhase, GroupStatus};

/// The group bar's mark (badge or icon well) and the gap between its columns.
const BAR_MARK: f32 = 38.;

const BAR_GAP: f32 = 14.;

/// The group you're in, how it's going, and the ways out.
pub fn group_bar(app: &RbxApp, group: &GroupStatus, cx: &mut Context<RbxApp>) -> Div {
    let state = &app.loadshare.state;
    let backdrop = Backdrop::new(CARD_FILL);
    let border = match group.phase {
        GroupPhase::Connected => colors::RECEIVE_SHADE,
        GroupPhase::Connecting => colors::MUTED,
        _ => colors::INVALID,
    };
    let mark: AnyElement = match group.phase {
        GroupPhase::Connected => badge().into_any_element(),
        phase => div()
            .size(px(BAR_MARK))
            .flex_none()
            .centered()
            .bg(colors::SUNKEN)
            .child(if phase == GroupPhase::Connecting { chase(24., colors::ACCENT_SOFT) } else { icon(icons::WIFI_OFF, 26., colors::AMBER).into_any_element() })
            .into_any_element(),
    };
    let fit = app.loadshare.fit;
    let copy = (group.phase == GroupPhase::Connected).then(|| copy_button(state.copied, cx));
    let leave = text_button("ls-leave", leave_label(group.phase))
        .icon(icons::CLOSE, 16.)
        .on_click(cx, |app, cx| app.loadshare_do(LoadShareState::disconnect, cx))
        .flex_none();
    let bar = div()
        .row()
        .gap(px(BAR_GAP))
        .child(mark)
        .child(
            div()
                .fill_width()
                .child(tip(div().id("ls-group-name").truncate().text_color(colors::HIGHLIGHT).child(group.name.clone()), group.name.clone()))
                .child(div().text_color(if group.phase == GroupPhase::Connected { colors::RECEIVE_INK } else { colors::CARD_TEXT }).child(group_subtitle(group, &state.status.name))),
        )
        .child(div().flex_none().children(copy));
    // A grid in the web UI: at 800px the button takes a second row, right of the mark's column.
    let bar = if fit.stacked_bar {
        div().column().gap(px(BAR_GAP)).child(bar).child(div().flex().justify_end().pl(px(BAR_MARK + BAR_GAP)).child(leave))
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
    let lost = group.error.clone().filter(|_| matches!(group.phase, GroupPhase::Failed | GroupPhase::Closed)).map(|error| div().column().items_start().mt(px(gap)).pt(px(12.)).border_t(px(2.)).border_color(colors::BORDER).text_color(colors::NOTE_TEXT).child(explanation(error, true)));
    backdrop.card(border).div().pt(px(3. + padding_y)).pr(px(3. + padding_x.0)).pb(px(3. + padding_y)).pl(px(3. + padding_x.1)).child(bar).children(lost)
}

/// The connected badge: four colour layers of one 19-grid drawing at 2x.
fn badge() -> Div {
    div()
        .relative()
        .size(px(BAR_MARK))
        .flex_none()
        .children(icons::CONNECTED_BADGE.map(|(glyph, ink)| div().absolute().top_0().left_0().child(icon(glyph, 38., color(ink)))))
}

/// "Share code" and "Copied" share one cell, so the button keeps its width.
fn copy_button(copied: bool, cx: &mut Context<RbxApp>) -> Stateful<Div> {
    let face = |glyph, size_px, words: &'static str, shown: bool| {
        div()
            .col_start(1)
            .row_start(1)
            .centered()
            .gap(px(8.))
            .when(!shown, |d| d.invisible())
            .child(current_icon(glyph, size_px))
            .child(paragraph(words))
    };
    let id = ElementId::from("ls-copy");
    let element = SMALL
        .face(is_hovered(&id, cx))
        .id(id)
        .grid()
        .child(face(icons::SHARE, 13., "Share code", !copied))
        .child(face(icons::CHECK, 13., "Copied", copied));
    let button = clickable(track_hover(element, cx), true, cx, |app, cx| app.copy_code(cx));
    tip(button, "Copies your code for this group. Anyone with it can join.")
}

pub fn share_panel(app: &RbxApp, group: &GroupStatus, cx: &mut Context<RbxApp>) -> Div {
    let state = &app.loadshare.state;
    let backdrop = Backdrop::new(CARD_FILL);
    let members = div()
        .flex()
        .flex_wrap()
        .gap_x(px(16.))
        .gap_y(px(4.))
        .text_color(colors::CARD_TEXT)
        .child(status_tag(icons::WIFI, format!("{} online", group.members.len()), colors::RECEIVE_INK))
        .children(group.members.iter().map(|m| {
            let words = if m.you { format!("{} (you)", m.name) } else { m.name.clone() };
            div().text_color(if m.you { colors::HIGHLIGHT } else { colors::CARD_TEXT }).child(paragraph(words))
        }));
    let offline = (!group.offline.is_empty()).then(|| {
        div()
            .flex()
            .flex_wrap()
            .gap_x(px(16.))
            .gap_y(px(4.))
            .text_color(colors::MUTED)
            .child(status_tag(icons::WIFI_OFF, format!("{} offline", group.offline.len()), colors::CARD_TEXT))
            .children(group.offline.iter().map(|name| paragraph(name.clone())))
    });
    let enabled = !state.busy();
    let folder = state.status.save_folder.clone();
    let folder_id = ElementId::from("ls-folder");
    let folder_hover = is_hovered(&folder_id, cx);
    let folder_button = div()
        .id(folder_id)
        .flex_1()
        .min_w(px(240.))
        .row()
        .gap(px(8.))
        .py(px(4.))
        .px(px(8.))
        .bg(colors::SUNKEN)
        .border(px(2.))
        .border_color(if folder_hover { colors::FIELD_BORDER } else { colors::BORDER })
        .text_color(if folder_hover { colors::HIGHLIGHT } else { colors::BUTTON_TEXT })
        .child(current_icon(icons::FOLDER, 16.))
        .child(path(folder.clone()).fill_width());
    let mut share = |id, glyph, words, picker| {
        button(id, &PRIMARY, words).icon(glyph, 18.).enabled(enabled, &backdrop).on_click(cx, move |app, cx| app.pick(picker, Command::Share, cx)).fill_width()
    };
    let buttons = [
        share("ls-share-files", icons::PLUS, "Share files", pick_files as Picker),
        share("ls-share-folder", icons::FOLDER, "Share folder", pick_share_folder),
    ];
    let folder_button = clickable(track_hover(folder_button, cx), true, cx, |app, cx| app.open_folder(None, cx));
    let folder_button = tip(folder_button, format!("Open {folder}"));
    let change = text_button("ls-change-folder", "Change")
        .enabled(enabled, &backdrop)
        .on_click(cx, |app, cx| app.pick(pick_save_folder, |mut paths| Command::SetSaveFolder(paths.remove(0)), cx))
        .flex_none();
    let fit = app.loadshare.fit;
    card(fit, &backdrop)
        .when(fit.short, |card| card.py(px(3. + 14.)).gap(px(12.)))
        .child(heading(icons::UPLOAD, "Share with everyone"))
        .child(members)
        .children(offline)
        .child(div().flex().gap(px(14.)).children(buttons))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(12.))
                .gap_y(px(if fit.short { 6. } else { 12. }))
                .pt(px(if fit.short { 10. } else { 14. }))
                .border_t(px(2.))
                .border_color(colors::BORDER)
                .text_color(colors::CARD_TEXT)
                .child(icon(icons::DOWNLOAD, 20., colors::CARD_TEXT))
                .child(div().flex_none().child(paragraph("Downloads go to")))
                .child(folder_button)
                .child(change),
        )
}

fn status_tag(glyph: Glyph, words: String, ink: Rgba) -> Div {
    div().row().gap(px(8.)).text_color(ink).child(icon(glyph, 13., ink)).child(paragraph(words))
}
