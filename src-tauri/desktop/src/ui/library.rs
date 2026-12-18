//! The Tool Library: a card per tool and a slot for the next one
//! (`ToolLibraryPage.tsx`, `ToolCard.tsx`).

use super::{
    layout::{half_column, Layout},
    widgets::{clickable, nudged, track_hover, IconPlace},
    RbxApp,
};
use crate::model::state::{AppState, Page};
use crate::{
    assets, icons,
    paint::{bitmap, icon, raster, shadow, shadowed_icon, Fill, Panel},
    paragraph::paragraph,
    theme::*,
};
use gpui::{div, prelude::*, px, AnyElement, BoxShadow, Context, ElementId, Hsla};

const GRID_GAP: f32 = 22.;
const CARD_HEIGHT: f32 = 290.;

pub fn page(state: &AppState, layout: Layout, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> impl IntoElement {
    // Two columns rounded down to even widths, then one at 1000px.
    let columns = if layout.narrow() { 1 } else { 2 };
    let column = if layout.narrow() { layout.content_width() } else { half_column(layout.content_width(), GRID_GAP) };
    let stacked = layout.compact();
    let steamy = tool_card(
        "card-steamy",
        hovered,
        cx,
        Page::Steamy,
        column,
        stacked,
        bitmap(assets::steamy_friends_mark(), 60., 60., Some(color(colors::STEAM_MARK)), Some((3., 3., color(0x29151c)))).into_any_element(),
        "Steamy Friends",
        "Restart Steam or briefly pause its network connection.",
        [(icons::RESTART, "Restart Steam"), (icons::WIFI, "Network control")],
        Some(art_status(state)),
    );
    let loadshare = tool_card(
        "card-loadshare",
        hovered,
        cx,
        Page::LoadShare,
        column,
        stacked,
        shadowed_icon(icons::LOADSHARE, 60., color(colors::LOADSHARE_MARK), Some((4., 5., color(0x271418)))).into_any_element(),
        "LoadShare",
        "Share huge files with a group straight over IPv6. Everyone picks what to download.",
        [(icons::WIFI, "Share groups"), (icons::RESTART, "Resumable")],
        None,
    );
    div()
        .pt(px(8.))
        .child(
            div()
                .flex()
                .items_center()
                .min_h(px(56.))
                .mb(px(28.))
                .child(shadowed_text("Tool Library", layout.page_title(), color(colors::TEXT), color(colors::TITLE_SHADOW))),
        )
        .child(
            // `grid-auto-rows: 1fr`: every row as tall as the tallest card.
            div()
                .grid()
                // Exactly the even-width tracks: GPUI's tracks are `1fr`, which would share the odd pixel.
                .w(px(columns as f32 * column + (columns - 1) as f32 * GRID_GAP))
                .grid_cols(columns)
                .grid_rows(3_u16.div_ceil(columns))
                .gap(px(GRID_GAP))
                .child(steamy)
                .child(loadshare)
                .child(empty_slot(column, layout.narrow())),
        )
}

/// The Steam card's live status line, at the art panel's bottom left.
fn art_status(state: &AppState) -> AnyElement {
    text(div(), Type::BODY)
        .absolute()
        .left(px(16.))
        .bottom(px(15.))
        .flex()
        .items_center()
        .gap(px(7.))
        .text_color(color(0xe9a0a5))
        .children(state.tool_icon().map(|icon| icon.element(IconPlace::Status)))
        .child(nudged(state.tool_label()).whitespace_nowrap())
        .into_any_element()
}

/// Text over a hard `text-shadow: dx dy 0` copy of itself.
pub fn shadowed_text(label: &'static str, role: Type, ink: Hsla, shade: Hsla) -> gpui::Div {
    text(div(), role)
        .relative()
        .text_color(ink)
        .whitespace_nowrap()
        .child(text(div(), role).absolute().top(px(3.)).left(px(3.)).text_color(shade).child(label))
        .child(div().relative().child(label))
}

#[allow(clippy::too_many_arguments)]
fn tool_card(
    id: &'static str,
    hovered: Option<&'static str>,
    cx: &mut Context<RbxApp>,
    target: Page,
    width: f32,
    // At 760px the art sits above the copy (`.tool-card` in one column).
    stacked: bool,
    mark: AnyElement,
    name: &'static str,
    summary: &'static str,
    tags: [(crate::paint::Glyph, &'static str); 2],
    status: Option<AnyElement>,
) -> impl IntoElement {
    let background = if hovered == Some(id) {
        Fill::Solid(color(0x87414b))
    } else {
        Fill::Gradient(120., color(0x88424d), color(0x65303d))
    };
    let ink = color(colors::CARD_TEXT);
    let orbit = if stacked { 96. } else { 116. };
    let card = Panel {
        background: Some(background),
        border: 3.,
        border_color: Some(color(0xce6971)),
        inset: vec![shadow(0., 0., 3., color(0x994d57)), shadow(0., 0., 6., color(0x763945))],
        outer: vec![shadow(0., 0., 3., color(0x24131c)), shadow(5., 6., 0., color(0x190e15))],
        ..Default::default()
    }
    .div()
    .id(ElementId::Name(id.into()))
    .w(px(width))
    .min_h(px(CARD_HEIGHT))
    .flex()
    .when(stacked, |card| card.flex_col());
    let card = clickable(track_hover(card, id, cx), true, cx, move |app, cx| app.show_page(target, cx));
    card.child(
        // `.tool-art`: 42% of the card, its faint grid, and the mark in two orbits.
        div()
            .relative()
            .when(!stacked, |art| art.w(gpui::relative(0.42)).flex_shrink_0().border_r(px(1.)))
            // Grid rows share the card's spare height equally.
            .when(stacked, |art| art.flex_grow(1.).min_h(px(185.)).border_b(px(1.)))
            .bg(color(0x512733))
            .border_color(color(0xc56673))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .child(raster("art-grid", art_grid).absolute().top_0().left_0().size_full())
            .child(
                div()
                    .relative()
                    .size(px(orbit))
                    .flex_shrink_0()
                    .rounded_full()
                    .border_1()
                    .border_color(color_alpha(0xff66703d))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .absolute()
                            .top(px(-17.))
                            .left(px(-17.))
                            // `inset: -17px` around the orbit's padding box, inside its 1px border.
                            .size(px(orbit - 2. + 2. * 17.))
                            .rounded_full()
                            .border_1()
                            .border_dashed()
                            .border_color(color_alpha(0xff66702e)),
                    )
                    .child(mark),
            )
            .children(status),
    )
    .child(
        text(div(), Type::BODY)
            .when(!stacked, |copy| copy.flex_1())
            .when(stacked, |copy| copy.flex_grow(1.))
            // A grid track: it keeps its share of the card, so long text wraps.
            .min_w(px(0.))
            .flex()
            .flex_col()
            .justify_center()
            .py(px(30.))
            .px(px(28.))
            .child(text(div(), Type::CARD_TITLE).child(paragraph(name)))
            .child(div().mt(px(10.)).max_w(px(238.)).text_color(ink).child(paragraph(summary)))
            .child(
                div()
                    .mt(px(23.))
                    .pt(px(16.))
                    .border_t(px(1.))
                    .border_color(color(0x503038))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .text_color(ink)
                    .children(tags.map(|(glyph, label)| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(icon(glyph, 13., ink))
                            // Long tags wrap beside their icon in narrow cards.
                            .child(div().relative().top(px(1.)).min_w(px(0.)).child(paragraph(label)))
                    })),
            ),
    )
}

/// `.art-grid`: 1px lines every 20px in `#ff66700a`, both ways, under
/// `mask-image: radial-gradient(#000 8%, transparent 76%)` (an ellipse
/// through the corners).
fn art_grid(w: u32, h: u32, x: u32, y: u32) -> [u8; 4] {
    let line = 10. / 255.;
    let layers = [x % 20 == 0, y % 20 == 0].iter().filter(|on| **on).count() as i32;
    if layers == 0 {
        return [0; 4];
    }
    let coverage = 1. - (1. - line as f32).powi(layers);
    let (cx, cy) = (w as f32 / 2., h as f32 / 2.);
    let (rx, ry) = (cx * std::f32::consts::SQRT_2, cy * std::f32::consts::SQRT_2);
    let r = (((x as f32 + 0.5 - cx) / rx).powi(2) + ((y as f32 + 0.5 - cy) / ry).powi(2)).sqrt();
    let mask = ((0.76 - r) / (0.76 - 0.08)).clamp(0., 1.);
    [255, 102, 112, (coverage * mask * 255.).round() as u8]
}

/// The dashed "Room for more." slot.
fn empty_slot(width: f32, narrow: bool) -> impl IntoElement {
    let ink = color(colors::EMPTY_TEXT);
    text(div(), Type::BODY)
        .w(px(width))
        .min_h(px(if narrow { 180. } else { CARD_HEIGHT }))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .p(px(36.))
        .bg(color_alpha(0x362029cc))
        .border_1()
        .border_dashed()
        .border_color(color(0xa06368))
        // CSS blurs with a standard deviation of half the blur radius; GPUI takes the deviation.
        .shadow(vec![BoxShadow::new(px(0.), px(14.), color_alpha(0x0709092e)).blur_radius(px(38. / 2.))])
        .text_center()
        .text_color(ink)
        .child(
            div()
                .size(px(42.))
                .border_1()
                .border_dashed()
                .border_color(color(0x566156))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(icons::PLUS, 24., ink)),
        )
        .child(text(div(), Type::CARD_TITLE).mt(px(18.)).child(paragraph("Room for more.")))
        .child(div().mt(px(8.)).max_w(px(168.)).child(paragraph("The next useful little tool belongs here.")))
}
