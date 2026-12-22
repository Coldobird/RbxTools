//! The shared items: a card per item, with its download's progress and button.

use super::{empty_note, explanation};
use crate::{
    app::RbxApp,
    design::{icons, theme::*},
    model::loadshare::{items_note, Activity, ItemAction, ItemView},
    paint::{current_icon, icon, label_icon, painted, paragraph, shadow, Panel},
    ui::{
        focus,
        hover::{is_hovered, track_hover},
        motion::step,
        scroll::Look,
        widgets::{button, clickable, fade, tip, Backdrop, CARD_FILL, SMALL},
    },
};
use gpui::{div, fill, point, prelude::*, px, size, AnyElement, Bounds, Context, Div, ElementId, Pixels, Rgba, Window};
use rbx_core::addons::loadshare::DownloadPhase;

/// An item card's padding (`.fast-send-item`), its arrow's size and its head's gap.
pub const ITEM_PADDING: (f32, f32) = (14., 18.);

const DIRECTION: f32 = 34.;

const ITEM_GAP: f32 = 12.;

/// The meter glint's step (`fast-send-flow`).
pub const GLINT_STEP_MS: u64 = 250;

/// The shared items: a heading, then a card per item, in a list that scrolls.
pub fn items(app: &RbxApp, views: &[ItemView], connected: bool, cx: &mut Context<RbxApp>) -> Div {
    let heading = div()
        .flex()
        .justify_between()
        .gap(px(12.))
        .text_color(colors::CARD_TEXT)
        .child(paragraph(if connected { "Shared items" } else { "Your downloads" }))
        .child(paragraph(items_note(views)));
    let list = &app.loadshare.items;
    focus::scrolls_with(Some(list), cx);
    let rows: Vec<AnyElement> = if views.is_empty() {
        vec![empty_note("Nothing shared yet. Share files or a folder to make them available to everyone here.").into_any_element()]
    } else {
        views.iter().enumerate().map(|(index, view)| item_row(app, index, view, cx)).collect()
    };
    focus::scrolls_with(Some(&app.page_scroll), cx);
    let scrolling = div()
        .id("ls-items")
        .track_scroll(&list.handle)
        .overflow_y_scroll()
        .flex_1()
        .min_h(px(0.))
        .pt(px(4.))
        .pr(px(7. + LIST_LOOK.width))
        .pb(px(8.))
        .pl(px(4.))
        .column()
        .gap(px(12.))
        .child(heading)
        .children(rows);
    // Extends into the page margins for the card shadows and the scrollbar.
    div()
        .relative()
        .flex_1()
        .min_h(px(0.))
        .column()
        .mt(px(12.))
        .mr(px(-19.))
        .ml(px(-4.))
        .child(scrolling)
        .child(list.bar(&LIST_LOOK).absolute().top_0().right_0().bottom_0().w(px(LIST_LOOK.width)))
}

/// `.fast-send-items::-webkit-scrollbar`: a dark track and a bevelled thumb.
const LIST_LOOK: Look = Look { width: 12., button: 0., min_thumb: 18., paint: paint_scrollbar };

fn paint_scrollbar(track: Bounds<Pixels>, (top, length): (f32, f32), hot: bool, window: &mut Window) {
    window.paint_quad(fill(track, colors::SUNKEN));
    let edge = px(2.);
    let thumb = Bounds::new(point(track.left() + edge, track.top() + px(top) + edge), size(track.size.width - edge * 2., px(length) - edge * 2.));
    window.paint_quad(fill(thumb, if hot { colors::BUTTON_LIGHT } else { colors::CARD_BORDER }));
    // inset 2px 2px #ed9090, then inset -2px -2px #994d57 above it.
    let across = size(thumb.size.width, edge);
    let down = size(edge, thumb.size.height);
    let shade = color(0x994d57);
    window.paint_quad(fill(Bounds::new(thumb.origin, across), colors::BUTTON_LIGHT));
    window.paint_quad(fill(Bounds::new(thumb.origin, down), colors::BUTTON_LIGHT));
    window.paint_quad(fill(Bounds::new(point(thumb.left(), thumb.bottom() - edge), across), shade));
    window.paint_quad(fill(Bounds::new(point(thumb.right() - edge, thumb.top()), down), shade));
}

/// An item's colours: green for what you download, peach for your own.
struct Ink {
    ink: Rgba,
    fill: Rgba,
    shade: Rgba,
}

const SENDING: Ink = Ink { ink: colors::SEND_INK, fill: colors::SEND_FILL, shade: colors::SEND_SHADE };
const RECEIVING: Ink = Ink { ink: colors::RECEIVE_INK, fill: colors::RECEIVE_FILL, shade: colors::RECEIVE_SHADE };
/// A paused or stopped download's meter.
const STILL: Ink = Ink { ink: colors::CARD_TEXT, fill: colors::MUTED, shade: colors::VERSION };

fn item_row(app: &RbxApp, index: usize, view: &ItemView, cx: &mut Context<RbxApp>) -> AnyElement {
    let phase = view.row_phase();
    let colours = if view.mine() { SENDING } else { RECEIVING };
    let backdrop = Backdrop::new(CARD_FILL);
    let border = if phase == Some(DownloadPhase::Failed) { colors::INVALID } else { colors::CARD_BORDER };
    let name = div()
        .row()
        .gap(px(8.))
        .min_w(px(0.))
        .text_color(colors::HIGHLIGHT)
        .children(view.item.is_some_and(|i| i.folder).then(|| label_icon(icons::FOLDER, 16.)))
        .child(tip(div().id(("item-name", index)).min_w(px(0.)).truncate().child(view.name().to_owned()), view.name().to_owned()));
    let state_ink = match phase {
        Some(DownloadPhase::Paused) => colors::CARD_TEXT,
        Some(DownloadPhase::Failed) => colors::ERROR_HINT,
        _ => colours.ink,
    };
    let state = view.state().map(|words| {
        let glyph = match phase {
            Some(DownloadPhase::Done) => Some(icons::CHECK),
            Some(DownloadPhase::Failed) => Some(icons::ALERT),
            _ => None,
        };
        div().row().gap(px(8.)).text_color(state_ink).children(glyph.map(|g| current_icon(g, 18.))).child(paragraph(words))
    });
    let narrow = app.loadshare.fit.narrow_items;
    let text_block = div().fill_width().child(name).child(div().text_color(colors::CARD_TEXT).child(paragraph(view.summary())));
    let action = div().flex_none().children(item_button(view, &backdrop, cx));
    let head = if narrow {
        // The web UI's grid: the state takes a second row under the name, the button spans both.
        // An empty second row still keeps its 12px gap.
        let first = div().row().gap(px(ITEM_GAP)).min_w(px(0.)).child(direction(index, view, &colours)).child(text_block);
        let left = div().fill_width().column().gap(px(ITEM_GAP)).child(first).child(div().pl(px(DIRECTION + ITEM_GAP)).children(state));
        div().row().gap(px(ITEM_GAP)).min_w(px(0.)).child(left).child(action)
    } else {
        div()
            .row()
            .gap(px(ITEM_GAP))
            .min_w(px(0.))
            .child(direction(index, view, &colours))
            .child(text_block)
            .child(div().flex_none().children(state))
            .child(action)
    };
    let meter = view.shows_meter().then(|| meter(view, colours));
    let stats = match (view.error(), view.progress().filter(|_| view.shows_meter())) {
        (Some(error), _) => Some(div().text_color(colors::CARD_TEXT).child(explanation(error, false))),
        (None, Some(progress)) => Some(
            div()
                .row()
                .gap(px(16.))
                .text_color(colors::CARD_TEXT)
                .child(div().flex_1().child(paragraph(progress)))
                .children(view.speed().map(|speed| {
                    div()
                        .flex()
                        .justify_end()
                        .when(!narrow, |rate| rate.gap(px(24.)))
                        .when(narrow, |rate| rate.flex_wrap().gap_x(px(12.)).gap_y(px(2.)))
                        .child(div().text_color(colors::BUTTON_TEXT).child(paragraph(speed)))
                        .child(paragraph(view.time_left().unwrap_or_default()))
                })),
        ),
        (None, None) => None,
    };
    backdrop
        .card(border)
        .padded(ITEM_PADDING.0, ITEM_PADDING.1)
        .flex_none()
        .column()
        .gap(px(10.))
        .child(head)
        .children(meter)
        .children(stats)
        .into_any_element()
}

/// The row's arrow: its colours say what is happening to the item.
fn direction(index: usize, view: &ItemView, c: &Ink) -> impl IntoElement {
    let rise = |dy, spread, ink| vec![shadow(0., dy, spread, ink)];
    let (ink, background, inset) = match (view.row_phase(), view.activity()) {
        (_, Activity::Idle) if view.mine() => (c.ink, colors::DIALOG, rise(0., 2., c.shade)),
        (Some(DownloadPhase::Pausing | DownloadPhase::Paused), _) => (colors::AMBER, colors::SUCCESS, rise(-4., 0., color(0xf3c08b))),
        (Some(DownloadPhase::Done), _) => (colors::SUCCESS_TEXT, colors::SUCCESS, rise(0., 3., c.fill)),
        (Some(DownloadPhase::Failed), _) => (colors::INVALID, colors::SUCCESS, rise(0., 3., colors::INVALID)),
        (None, _) if !view.mine() => (c.shade, colors::SUNKEN, vec![]),
        (_, Activity::Checking) => (colors::SUCCESS, colors::AMBER, rise(0., 2., c.shade)),
        _ => (colors::SUNKEN, c.fill, vec![shadow(0., 3., 0., c.ink), shadow(0., -3., 0., c.shade)]),
    };
    let glyph = if view.mine() { icons::UPLOAD } else { icons::DOWNLOAD };
    let arrow = Panel::new(background).inset(inset).outer(vec![shadow(0., 0., 2., colors::SUNKEN)]).div().square(DIRECTION).centered().child(icon(glyph, 24., ink));
    tip(arrow.id(("item-arrow", index)), view.activity_label())
}

/// The progress meter: striped segments over the item's colour, a glint while it moves.
fn meter(view: &ItemView, colours: Ink) -> impl IntoElement {
    let phase = view.row_phase();
    let colours = if matches!(phase, Some(DownloadPhase::Paused | DownloadPhase::Failed)) { STILL } else { colours };
    let percent = view.percent() as f32;
    let moving = phase == Some(DownloadPhase::Transferring);
    let bar = painted(move |bounds, window| {
        let width = bounds.size.width * (percent / 100.);
        if width <= px(0.) {
            return;
        }
        let span = Bounds::new(bounds.origin, size(width, bounds.size.height));
        window.with_content_mask(Some(gpui::ContentMask { bounds: span }), |window| {
            window.paint_quad(fill(span, colours.fill));
            // `fast-send-flow`: a 10px glint every 96px, stepping 12px each quarter second.
            if let Some(at) = step(GLINT_STEP_MS, 8).filter(|_| moving) {
                let mut x = at as f32 * 12. - 96.;
                while px(x) < width {
                    window.paint_quad(fill(Bounds::new(point(span.left() + px(x), span.top() + px(2.)), size(px(10.), px(4.))), colours.ink));
                    x += 96.;
                }
            }
            let mut x = 10.;
            while px(x) < width {
                window.paint_quad(fill(Bounds::new(point(span.left() + px(x), span.top()), size(px(2.), span.size.height)), colors::SUNKEN));
                x += 12.;
            }
            window.paint_quad(fill(Bounds::new(point(span.left(), span.bottom() - px(3.)), size(width, px(3.))), colours.shade));
        });
    })
    .size_full();
    Panel::new(colors::SUNKEN).border(2., colors::FIELD_BORDER).outer(vec![shadow(0., 0., 2., colors::FIELD_SHADOW)]).div().h(px(20.)).child(bar)
}

/// Download is a small button; every other row action is an icon key.
fn item_button(view: &ItemView, backdrop: &Backdrop, cx: &mut Context<RbxApp>) -> Option<AnyElement> {
    let action = view.action()?;
    let id = view.id().to_owned();
    let key = ElementId::from(format!("item:{id}"));
    let act = move |app: &mut RbxApp, cx: &mut Context<RbxApp>| app.item_action(action, id.clone(), cx);
    let (glyph, side, face, light, edge) = match action {
        ItemAction::Download => return Some(button(key, &SMALL, action.label()).on_click(cx, act).into_any_element()),
        ItemAction::Pause | ItemAction::Pausing => (icons::PAUSE, 24., colors::SEND_FILL, colors::SEND_INK, colors::SEND_SHADE),
        ItemAction::Resume => (icons::PLAY, 16., colors::RECEIVE_FILL, colors::RECEIVE_INK, colors::RECEIVE_SHADE),
        ItemAction::Show => (icons::FOLDER, 24., colors::MUTED, colors::CARD_TEXT, colors::VERSION),
        ItemAction::StopSharing => (icons::CLOSE, 24., colors::ACCENT, colors::BUTTON_LIGHT, colors::BORDER),
    };
    let enabled = action != ItemAction::Pausing;
    let lit = enabled && is_hovered(&key, cx);
    let element = Panel::new(if lit { light } else { face })
        .border(2., if lit { colors::HIGHLIGHT } else { colors::FIELD_SHADOW })
        .inset(vec![shadow(0., 3., 0., light), shadow(0., -4., 0., edge)])
        .outer(vec![shadow(0., 2., 0., colors::FIELD_SHADOW)])
        .div()
        .id(key)
        .size(px(42.))
        .centered()
        .child(icon(glyph, side, colors::SUNKEN));
    let element = track_hover(element, cx);
    let element = if enabled { element } else { fade(element, backdrop, vec![]) };
    Some(tip(clickable(element, enabled, cx, act), action.label()).into_any_element())
}
