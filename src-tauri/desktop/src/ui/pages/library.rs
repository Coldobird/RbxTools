//! The Tool Library: a card per tool and a slot for the next one
//! (`ToolLibraryPage.tsx`, `ToolCard.tsx`).

use crate::{
    app::RbxApp,
    design::{
        icons,
        layout::{half_column, Layout},
        theme::*,
    },
    model::state::{AppState, Page},
    paint::{icon, paragraph, raster},
    ui::{
        hover::{is_hovered, track_hover},
        mark::mark,
        tools::{Tool, TOOLS},
        widgets::{card_panel, clickable, nudged, page_title, IconPlace, CARD_FILL},
    },
};
use gpui::{div, prelude::*, px, AnyElement, BoxShadow, Context, ElementId};

const GRID_GAP: f32 = 22.;
const CARD_HEIGHT: f32 = 290.;

pub fn page(state: &AppState, layout: Layout, cx: &mut Context<RbxApp>) -> impl IntoElement {
    // Two columns rounded down to even widths, then one at 1000px.
    let columns = if layout.narrow() { 1 } else { 2 };
    let column = if layout.narrow() { layout.content_width() } else { half_column(layout.content_width(), GRID_GAP) };
    let cards = TOOLS.map(|tool| {
        let status = (tool.page == Page::Steamy).then(|| art_status(state));
        tool_card(tool, column, layout.compact(), status, cx)
    });
    div()
        .pt(px(8.))
        .child(
            div()
                .row()
                .min_h(px(56.))
                .mb(px(28.))
                .child(page_title("Tool Library", layout)),
        )
        .child(
            // `grid-auto-rows: 1fr`: every row as tall as the tallest card.
            div()
                .grid()
                // Exactly the even-width tracks: GPUI's tracks are `1fr`, which would share the odd pixel.
                .w(px(columns as f32 * column + (columns - 1) as f32 * GRID_GAP))
                .grid_cols(columns)
                .grid_rows((TOOLS.len() as u16 + 1).div_ceil(columns))
                .gap(px(GRID_GAP))
                .children(cards)
                .child(empty_slot(column, layout.narrow())),
        )
}

/// The Steam card's live status line, at the art panel's bottom left.
fn art_status(state: &AppState) -> AnyElement {
    text(div(), Type::BODY)
        .absolute()
        .left(px(16.))
        .bottom(px(15.))
        .row()
        .gap(px(7.))
        .text_color(color(0xe9a0a5))
        .children(state.tool_icon().map(|icon| icon.element(IconPlace::Status)))
        .child(nudged(state.tool_label()).whitespace_nowrap())
        .into_any_element()
}

/// A tool's `.tool-card`. At 760px, `stacked` sets the art above the copy.
fn tool_card(tool: &'static Tool, width: f32, stacked: bool, status: Option<AnyElement>, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let id = ElementId::from(("card", tool.page as usize));
    let background = if is_hovered(&id, cx) { color(0x87414b).into() } else { CARD_FILL };
    let ink = colors::CARD_TEXT;
    let orbit = if stacked { 96. } else { 116. };
    let card = card_panel(background, colors::CARD_BORDER).div().id(id).w(px(width)).min_h(px(CARD_HEIGHT)).flex().when(stacked, |card| card.flex_col());
    let card = clickable(track_hover(card, cx), true, cx, |app, cx| app.show_page(tool.page, cx));
    card.child(
        // `.tool-art`: 42% of the card, its faint grid, and the mark in two orbits.
        div()
            .relative()
            .when(!stacked, |art| art.w(gpui::relative(0.42)).flex_shrink_0().border_r(px(1.)))
            // Grid rows share the card's spare height equally.
            .when(stacked, |art| art.flex_grow(1.).min_h(px(185.)).border_b(px(1.)))
            .bg(colors::INSET)
            .border_color(colors::FIELD_BORDER)
            .overflow_hidden()
            .centered()
            .child(raster("art-grid", |w, h| image::RgbaImage::from_fn(w, h, |x, y| image::Rgba(art_grid(w, h, x, y)))).cover())
            .child(
                div()
                    .relative()
                    .square(orbit)
                    .rounded_full()
                    .border_1()
                    .border_color(color_alpha(0xff66703d))
                    .centered()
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
                    .child(tool.mark.large(tool.card_shadow)),
            )
            .children(status),
    )
    .child(
        text(div(), Type::BODY)
            .when(!stacked, |copy| copy.flex_1())
            .when(stacked, |copy| copy.flex_grow(1.))
            // A grid track: it keeps its share of the card, so long text wraps.
            .min_w(px(0.))
            .column()
            .py(px(30.))
            .px(px(28.))
            .child(text(div(), Type::CARD_TITLE).child(paragraph(tool.name)))
            .child(div().mt(px(10.)).max_w(px(238.)).text_color(ink).child(paragraph(tool.summary)))
            .child(
                div()
                    .mt(px(23.))
                    .pt(px(16.))
                    .border_t(px(1.))
                    .border_color(color(0x503038))
                    .column()
                    .gap(px(10.))
                    .text_color(ink)
                    .children(tool.tags.iter().map(|&(glyph, label)| {
                        div()
                            .row()
                            .gap(px(6.))
                            .child(mark(format_args!("{label}-icon"), icon(glyph, 13., ink)))
                            // Long tags wrap beside their icon in narrow cards.
                            .child(mark(format_args!("{label}-label"), nudged(paragraph(label)).min_w(px(0.))))
                    })),
            ),
    )
}

/// `.art-grid`: 1px lines every 20px in `#ff66700a`, both ways, under
/// `mask-image: radial-gradient(#000 8%, transparent 76%)` (an ellipse
/// through the corners).
fn art_grid(w: u32, h: u32, x: u32, y: u32) -> [u8; 4] {
    let line = 10. / 255.;
    let layers = x.is_multiple_of(20) as i32 + y.is_multiple_of(20) as i32;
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
    let ink = colors::EMPTY_TEXT;
    text(div(), Type::BODY)
        .w(px(width))
        .min_h(px(if narrow { 180. } else { CARD_HEIGHT }))
        .column()
        .items_center()
        .justify_center()
        .p(px(36.))
        .bg(color_alpha(0x362029cc))
        .border_1()
        .border_dashed()
        .border_color(color(0xa06368))
        // CSS blurs with a standard deviation of half the blur radius; GPUI takes the deviation.
        .shadow(vec![BoxShadow::new(px(0.), px(14.), color_alpha(0x0709092e).into()).blur_radius(px(38. / 2.))])
        .text_center()
        .text_color(ink)
        .child(mark(
            "slot",
            div()
                .size(px(42.))
                .border_1()
                .border_dashed()
                .border_color(color(0x566156))
                .centered()
                .child(mark("slot-icon", icon(icons::PLUS, 24., ink))),
        ))
        .child(text(div(), Type::CARD_TITLE).mt(px(18.)).child(paragraph("Room for more.")))
        .child(div().mt(px(8.)).max_w(px(168.)).child(paragraph("The next useful little tool belongs here.")))
}
