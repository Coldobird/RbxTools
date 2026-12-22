//! The shared items: a card per item, with its download's progress and button.

use super::{empty_note, explanation, hovered_by};
use crate::{
    app::{now_ms, RbxApp},
    design::{icons, theme::*},
    model::loadshare::{items_note, Activity, ItemAction, ItemView},
    paint::{current_icon, icon, label, label_icon, paragraph, shadow, Fill, Panel, Shadow},
    ui::{
        focus,
        widgets::{card_fill, clickable, fade_when_disabled, Backdrop, SMALL},
    },
};
use gpui::{canvas, div, fill, point, prelude::*, px, size, AnyElement, Bounds, ClickEvent, Context, ElementId, ScrollHandle, SharedString};
use rbx_core::addons::loadshare::DownloadPhase;

/// An item card's padding (`.fast-send-item`), its arrow's size and its head's gap.
pub const ITEM_PADDING: (f32, f32) = (14., 18.);

pub const DIRECTION: f32 = 34.;

pub const ITEM_GAP: f32 = 12.;

/// The meter glint's step (`fast-send-flow`).
pub const GLINT_STEP_MS: u64 = 250;

/// The shared items: a heading, then a card per item, in a list that scrolls.
pub fn items(app: &RbxApp, views: &[ItemView], connected: bool, cx: &mut Context<RbxApp>) -> gpui::Div {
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

pub const SCROLLBAR: f32 = 12.;

/// `.fast-send-items::-webkit-scrollbar`: a dark track and a bevelled thumb.
pub fn scrollbar(handle: ScrollHandle) -> impl IntoElement {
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
pub struct Ink {
    ink: u32,
    fill: u32,
    shade: u32,
}

pub fn ink_of(view: &ItemView) -> Ink {
    if view.mine() { Ink { ink: 0xffd0b5, fill: 0xffb19c, shade: 0xce6971 } } else { Ink { ink: 0xd9efb6, fill: 0xbed79e, shade: 0x9fbd7f } }
}

pub fn item_row(app: &RbxApp, view: &ItemView, cx: &mut Context<RbxApp>) -> AnyElement {
    let phase = view.row_phase();
    let colours = ink_of(view);
    let backdrop = Backdrop::new(card_fill());
    let border = if phase == Some(DownloadPhase::Failed) { 0xff9485 } else { 0xce6971 };
    let name = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .min_w(px(0.))
        .text_color(color(0xfff0dc))
        .children(view.item.is_some_and(|i| i.folder).then(|| label_icon(icons::FOLDER, 16.)))
        .child(div().min_w(px(0.)).truncate().child(view.name().to_owned()));
    let state_ink = match phase {
        Some(DownloadPhase::Paused) => 0xf0c7bb,
        Some(DownloadPhase::Failed) => 0xffb5a1,
        _ => colours.ink,
    };
    let state = view.state().map(|words| {
        let glyph = match phase {
            Some(DownloadPhase::Done) => Some(icons::CHECK),
            Some(DownloadPhase::Failed) => Some(icons::ALERT),
            _ => None,
        };
        div().flex().items_center().gap(px(8.)).text_color(color(state_ink)).children(glyph.map(|g| current_icon(g, 18.))).child(paragraph(words))
    });
    let narrow = app.loadshare.fit.narrow_items;
    let text_block = div().flex_1().min_w(px(0.)).child(name).child(div().text_color(color(0xf0c7bb)).child(paragraph(view.summary())));
    let action = div().flex_none().children(item_button(app, view, &backdrop, cx));
    let head = if narrow {
        // The web UI's grid: the state takes a second row under the name, the button spans both.
        // An empty second row still keeps its 12px gap.
        let first = div().flex().items_center().gap(px(ITEM_GAP)).min_w(px(0.)).child(direction(view, &colours)).child(text_block);
        let left = div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(ITEM_GAP)).child(first).child(div().pl(px(DIRECTION + ITEM_GAP)).children(state));
        div().flex().items_center().gap(px(ITEM_GAP)).min_w(px(0.)).child(left).child(action)
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(ITEM_GAP))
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
    backdrop.card(border)
        .div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(10.))
        .py(px(3. + ITEM_PADDING.0))
        .px(px(3. + ITEM_PADDING.1))
        .child(head)
        .children(meter)
        .children(stats)
        .into_any_element()
}

/// The row's arrow: its colours say what is happening to the item.
pub fn direction(view: &ItemView, c: &Ink) -> impl IntoElement {
    let phase = view.row_phase();
    let activity = view.activity();
    let ring = shadow(0., 0., 2., color(0x351d28));
    let inset = |dy: f32, spread: f32, ink: u32| Shadow { dx: 0., dy, spread, color: color(ink) };
    let (ink, background, insets): (u32, u32, Vec<Shadow>) = match (phase, activity) {
        (_, Activity::Idle) if view.mine() => (c.ink, 0x59303a, vec![inset(0., 2., c.shade)]),
        (Some(DownloadPhase::Pausing | DownloadPhase::Paused), _) => (0xffd294, 0x384031, vec![inset(-4., 0., 0xf3c08b)]),
        (Some(DownloadPhase::Done), _) => (0xe2efc7, 0x384031, vec![inset(0., 3., c.fill)]),
        (Some(DownloadPhase::Failed), _) => (0xff9485, 0x384031, vec![inset(0., 3., 0xff9485)]),
        (None, _) if !view.mine() => (c.shade, 0x351d28, vec![]),
        (_, Activity::Checking) => (0x384031, 0xffd294, vec![inset(0., 2., c.shade)]),
        _ => (0x351d28, c.fill, vec![inset(3., 0., c.ink), inset(-3., 0., c.shade)]),
    };
    let glyph = if view.mine() { icons::UPLOAD } else { icons::DOWNLOAD };
    Panel { background: Some(Fill::Solid(color(background))), inset: insets, outer: vec![ring], ..Default::default() }
        .div()
        .flex_none()
        .size(px(DIRECTION))
        .flex()
        .items_center()
        .justify_center()
        .child(icon(glyph, 24., color(ink)))
}

/// The progress meter: striped segments over the item's colour, a glint while it moves.
pub fn meter(view: &ItemView, c: &Ink, phase: Option<DownloadPhase>) -> impl IntoElement {
    let (fill_ink, shade, glint) = if matches!(phase, Some(DownloadPhase::Paused | DownloadPhase::Failed)) { (0xd6a99f, 0xbf898a, 0xf0c7bb) } else { (c.fill, c.shade, c.ink) };
    let percent = view.percent() as f32;
    let moving = phase == Some(DownloadPhase::Transferring);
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
                let step = (now_ms() % 2000 / GLINT_STEP_MS) as f32 * 12.;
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
pub fn item_button(app: &RbxApp, view: &ItemView, backdrop: &Backdrop, cx: &mut Context<RbxApp>) -> Option<AnyElement> {
    let action = view.action()?;
    let id = view.id().to_owned();
    let key: SharedString = format!("item:{id}").into();
    let hover = app.loadshare.hovered.as_ref() == Some(&key);
    let enabled = action != ItemAction::Pausing;
    if action == ItemAction::Download {
        let element = SMALL.panel(hover).div().id(ElementId::Name(key.clone())).py(px(9. + 2.)).px(px(11. + 2.)).text_color(color(SMALL.text)).child(label("Download"));
        return Some(clickable(hovered_by(element, key, cx), true, cx, move |app, cx| app.item_action(action, id.clone(), cx)).into_any_element());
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
        focus::focusable(element, cx).cursor_pointer().on_click(cx.listener(move |app, _: &ClickEvent, _, cx| app.item_action(action, id.clone(), cx)))
    } else {
        fade_when_disabled(element, false, backdrop, vec![]).cursor(gpui::CursorStyle::OperationNotAllowed)
    };
    Some(element.into_any_element())
}
