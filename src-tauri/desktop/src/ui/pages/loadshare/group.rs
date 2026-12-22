//! Inside a group: its bar, who is in it, and sharing with everyone.

use super::{
    card,
    controller::{pick_files, pick_save_folder, pick_share_folder},
    explanation, heading,
};
use crate::{
    app::RbxApp,
    design::{icons, theme::*},
    model::loadshare::{group_subtitle, leave_label, Command, LoadShareState},
    paint::{current_icon, icon, paragraph, path, Glyph},
    ui::widgets::{card_fill, chase, clickable, icon_button, text_button, track_hover, Backdrop, PRIMARY, SMALL},
};
use gpui::{div, prelude::*, px, AnyElement, Context, Stateful};
use rbx_core::addons::loadshare::{GroupPhase, GroupStatus};

/// The group bar's mark (badge or icon well) and the gap between its columns.
pub const BAR_MARK: f32 = 38.;

pub const BAR_GAP: f32 = 14.;

/// The group you're in, how it's going, and the ways out.
pub fn group_bar(app: &RbxApp, group: &GroupStatus, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> gpui::Div {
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
            .size(px(BAR_MARK))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .bg(color(0x351d28))
            .child(if phase == GroupPhase::Connecting { chase(24., color(0xffd0bc)) } else { icon(icons::WIFI_OFF, 26., color(0xffd294)).into_any_element() })
            .into_any_element(),
    };
    let fit = app.loadshare.fit;
    let copy = (group.phase == GroupPhase::Connected).then(|| copy_button(state.copied, hovered, cx));
    let leave = text_button("ls-leave", Some((icons::CLOSE, 16.)), leave_label(group.phase), true, &backdrop, cx, |app, cx| app.loadshare_do(LoadShareState::disconnect, cx)).flex_none();
    let bar = div()
        .flex()
        .items_center()
        .gap(px(BAR_GAP))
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
        div().flex().flex_col().gap(px(BAR_GAP)).child(bar).child(div().flex().justify_end().pl(px(BAR_MARK + BAR_GAP)).child(leave))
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
    backdrop.card(border).div().pt(px(3. + padding_y)).pr(px(3. + padding_x.0)).pb(px(3. + padding_y)).pl(px(3. + padding_x.1)).child(bar).children(lost)
}

/// The connected badge: four colour layers of one 19-grid drawing at 2x.
pub fn badge() -> gpui::Div {
    div()
        .relative()
        .size(px(BAR_MARK))
        .flex_none()
        .children(icons::CONNECTED_BADGE.map(|(glyph, ink)| div().absolute().top_0().left_0().child(icon(glyph, 38., color(ink)))))
}

/// "Share code" and "Copied" share one cell, so the button keeps its width.
pub fn copy_button(copied: bool, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> Stateful<gpui::Div> {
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
    let element = SMALL
        .panel(hovered == Some("ls-copy"))
        .div()
        .id("ls-copy")
        .grid()
        .py(px(9. + 2.))
        .px(px(11. + 2.))
        .text_color(color(SMALL.text))
        .child(face(icons::SHARE, 13., "Share code", !copied))
        .child(face(icons::CHECK, 13., "Copied", copied));
    clickable(track_hover(element, "ls-copy", cx), true, cx, |app, cx| app.copy_code(cx))
}

pub fn share_panel(app: &RbxApp, group: &GroupStatus, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> gpui::Div {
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
                .child(text_button("ls-change-folder", None, "Change", enabled, &backdrop, cx, |app, cx| app.pick(pick_save_folder, |mut paths| Command::SetSaveFolder(paths.remove(0)), cx)).flex_none()),
        )
}

pub fn status_tag(glyph: Glyph, words: String, ink: u32) -> gpui::Div {
    div().flex().items_center().gap(px(8.)).text_color(color(ink)).child(icon(glyph, 13., color(ink))).child(paragraph(words))
}
