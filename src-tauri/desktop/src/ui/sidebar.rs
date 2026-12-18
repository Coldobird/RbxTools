//! Brand, page navigation, Settings and the version (`Sidebar.tsx`).

use super::{
    layout::Layout,
    widgets::{clickable, nudged, track_hover, IconPlace},
    RbxApp,
};
use crate::model::{
    state::{AppState, Modal, Page},
    views::StatusIcon,
};
use crate::{
    assets, icons,
    paint::{bitmap, icon, shadow, Fill, Panel},
    theme::*,
};
use gpui::{canvas, div, fill, point, prelude::*, px, size, AnyElement, Bounds, Context, ElementId, Hsla};

const BORDER: f32 = 3.;

/// `tool_icon` is the Steamy Friends status icon and its opacity.
pub fn sidebar(state: &AppState, layout: Layout, tool_icon: Option<(StatusIcon, f32)>, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> impl IntoElement {
    let page = state.page;
    // `padding-inline` 18, then 12 at 1000px; the nav's rule spans the full width.
    let inset = if layout.narrow() { 12. } else { 18. };
    let item = NavStyle { padding_x: if layout.narrow() { 8. } else { 12. }, gap: if layout.narrow() { 6. } else { 10. } };
    let steam_status = tool_icon.map(|(icon, opacity)| div().ml_auto().opacity(opacity).child(icon.element(IconPlace::Sidebar)).into_any_element());
    Panel {
        background: Some(Fill::Gradient(110., color(0x502a33), color(0x321d25))),
        border: BORDER,
        border_color: Some(color(0x190e14)),
        inset: vec![shadow(0., 0., 2., color(0x79404b)), shadow(0., 0., 6., color(0x3b212a))],
        ..Default::default()
    }
    .div()
    .absolute()
    .top_0()
    .bottom_0()
    .left_0()
    .w(px(layout.sidebar_width()))
    .flex()
    .flex_col()
    .pt(px(BORDER + 110.))
    .px(px(BORDER + inset))
    .pb(px(BORDER + 20.))
    .child(brand(layout))
    .child(
        div()
            .mx(px(-inset))
            .pt(px(16.))
            .px(px(inset))
            .border_t(px(3.))
            .border_color(color(0xa14d5a))
            .child(nav_item(item, "nav-library", page == Page::Library, hovered, cx, Some(Page::Library), |c| icon(icons::LIBRARY, 19., c).into_any_element(), "Tool Library", Some(nav_count(2))))
            .child(nav_item(
                item,
                "nav-steamy",
                page == Page::Steamy,
                hovered,
                cx,
                Some(Page::Steamy),
                |_| bitmap(assets::steamy_friends_mark(), 20., 20., Some(color(colors::STEAM_MARK)), None).into_any_element(),
                "Steamy Friends",
                steam_status,
            ))
            .child(nav_item(item, "nav-loadshare", page == Page::LoadShare, hovered, cx, Some(Page::LoadShare), |c| icon(icons::LOADSHARE, 20., c).into_any_element(), "LoadShare", None)),
    )
    .child(
        div()
            .mt_auto()
            .pt(px(14.))
            .border_t(px(1.))
            .border_color(color(0x713b45))
            .child(nav_item(item, "nav-settings", false, hovered, cx, None, |c| icon(icons::SETTINGS, 19., c).into_any_element(), "Settings", None))
            .child(
                text(div(), Type::VERSION)
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .gap(px(8.))
                    .pt(px(22.))
                    .px(px(12.))
                    .text_color(color(colors::VERSION))
                    .child("RBX TOOLS")
                    .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
            ),
    )
}

/// The striped brand header: emblem and the two-line name.
fn brand(layout: Layout) -> impl IntoElement {
    // `.brand` padding, `.brand-emblem` and `.brand img` sizes, and the name's type, per breakpoint.
    let (padding, emblem, logo, name) = if layout.compact() {
        (12., 42., 32., Type::BODY)
    } else if layout.narrow() {
        (18., 46., 36., Type::CARD_TITLE)
    } else {
        (24., 58., 48., Type::CARD_TITLE)
    };
    div()
        .absolute()
        .top(px(BORDER))
        .left(px(BORDER))
        .right(px(BORDER))
        .h(px(110.))
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(padding))
        // `repeating-linear-gradient(0deg, #321a25 0 4px, #3b1e2b 4px 8px)`: 4px bands from the bottom.
        .child(canvas(|_, _, _| {}, |bounds, _, window, _| {
            let mut bottom = bounds.bottom();
            let mut band = 0;
            while bottom > bounds.top() {
                let top = (bottom - px(4.)).max(bounds.top());
                let shade = if band % 2 == 0 { 0x321a25 } else { 0x3b1e2b };
                window.paint_quad(fill(Bounds { origin: point(bounds.left(), top), size: size(bounds.size.width, bottom - top) }, color(shade)));
                bottom = top;
                band += 1;
            }
        }).absolute().top_0().left_0().size_full())
        .child(
            Panel {
                background: Some(Fill::Solid(color(0x602a38))),
                border: 3.,
                border_color: Some(color(0xb8636d)),
                inset: vec![shadow(0., 0., 2., color(0x35202a))],
                ..Default::default()
            }
            .div()
            .size(px(emblem))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(bitmap(assets::app_logo(), logo, logo, None, None)),
        )
        .child(
            text(div(), name)
                .relative()
                .top(px(1.))
                .flex()
                .flex_col()
                .child("RBX")
                .child(div().text_color(color(colors::ACCENT_SOFT)).child("TOOLS")),
        )
}

fn nav_count(count: usize) -> AnyElement {
    text(div(), Type::BODY)
        .ml_auto()
        .size(px(21.))
        .w(px(22.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .line_height(px(10.))
        .bg(color(0x4c2732))
        .text_color(color(colors::ACCENT_SOFT))
        .child(count.to_string())
        .into_any_element()
}

/// A `.nav-item`'s side padding and gap, which narrow at 1000px.
#[derive(Clone, Copy)]
struct NavStyle {
    padding_x: f32,
    gap: f32,
}

/// A `.nav-item` button. Its label sits 1px low, like every `.ui-label`.
#[allow(clippy::too_many_arguments)]
fn nav_item(
    style: NavStyle,
    id: &'static str,
    active: bool,
    hovered: Option<&'static str>,
    cx: &mut Context<RbxApp>,
    // `None` opens Settings.
    target: Option<Page>,
    mark: impl FnOnce(Hsla) -> AnyElement,
    label: &'static str,
    trailing: Option<AnyElement>,
) -> impl IntoElement {
    let ink = color(if active { colors::NAV_ACTIVE_TEXT } else { colors::NAV_TEXT });
    let hovered = hovered == Some(id);
    // `.nav-item:hover` follows `.nav-item.active` in the stylesheet, so hover wins.
    let background = if hovered {
        Some(Fill::Solid(color(colors::NAV_HOVER)))
    } else if active {
        Some(Fill::Solid(color(0x88434c)))
    } else {
        None
    };
    let panel = Panel {
        background,
        border: 2.,
        border_color: active.then(|| color(0xd46b76)),
        inset: if active { vec![shadow(2., 2., 0., color(0xef9092)), shadow(-2., -2., 0., color(0x642f3d))] } else { vec![] },
        outer: if active { vec![shadow(2., 3., 0., color(0x1d1117))] } else { vec![] },
        ..Default::default()
    };
    let item = text(panel.div(), Type::BODY)
        .id(ElementId::Name(id.into()))
        .flex()
        .items_center()
        .gap(px(style.gap))
        .min_h(px(52.))
        .my(px(3.))
        .py(px(12.))
        .px(px(style.padding_x + 2.))
        .text_color(ink)
        .child(mark(ink))
        .child(nudged(label).whitespace_nowrap().overflow_hidden().text_ellipsis())
        .children(trailing);
    clickable(track_hover(item, id, cx), true, cx, move |app, cx| match target {
        Some(page) => app.show_page(page, cx),
        None => app.open_modal(Modal::Settings, cx),
    })
}
