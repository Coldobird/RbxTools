//! Brand, page navigation, Settings and the version (`Sidebar.tsx`).

use super::{Page, RbxApp};
use crate::{
    assets, icons,
    paint::{bitmap, icon, shadow, Fill, Panel},
    theme::*,
};
use gpui::{canvas, div, fill, point, prelude::*, px, size, AnyElement, Bounds, Context, ElementId, Hsla};

pub const WIDTH: f32 = 260.;
const BORDER: f32 = 3.;

pub fn sidebar(page: Page, hovered: Option<&'static str>, cx: &mut Context<RbxApp>) -> impl IntoElement {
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
    .w(px(WIDTH))
    .flex()
    .flex_col()
    .pt(px(BORDER + 110.))
    .px(px(BORDER + 18.))
    .pb(px(BORDER + 20.))
    .child(brand())
    .child(
        div()
            .mx(px(-18.))
            .pt(px(16.))
            .px(px(18.))
            .border_t(px(3.))
            .border_color(color(0xa14d5a))
            .child(nav_item("nav-library", page == Page::Library, hovered, cx, Page::Library, |c| icon(icons::LIBRARY, 19., c).into_any_element(), "Tool Library", Some(nav_count(2))))
            .child(nav_item(
                "nav-steamy",
                page == Page::Steamy,
                hovered,
                cx,
                Page::Steamy,
                |_| bitmap(assets::steamy_friends_mark(), 20., 20., Some(color(colors::STEAM_MARK)), None).into_any_element(),
                "Steamy Friends",
                None,
            ))
            .child(nav_item("nav-loadshare", page == Page::LoadShare, hovered, cx, Page::LoadShare, |c| icon(icons::LOADSHARE, 20., c).into_any_element(), "LoadShare", None)),
    )
    .child(
        div()
            .mt_auto()
            .pt(px(14.))
            .border_t(px(1.))
            .border_color(color(0x713b45))
            // shortcut: Settings opens with the modals in a later port phase.
            .child(nav_item("nav-settings", false, hovered, cx, page, |c| icon(icons::SETTINGS, 19., c).into_any_element(), "Settings", None))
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
fn brand() -> impl IntoElement {
    div()
        .absolute()
        .top(px(BORDER))
        .left(px(BORDER))
        .right(px(BORDER))
        .h(px(110.))
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(24.))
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
            .size(px(58.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(bitmap(assets::app_logo(), 48., 48., None, None)),
        )
        .child(
            text(div(), Type::CARD_TITLE)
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

/// A `.nav-item` button. Its label sits 1px low, like every `.ui-label`.
#[allow(clippy::too_many_arguments)]
fn nav_item(
    id: &'static str,
    active: bool,
    hovered: Option<&'static str>,
    cx: &mut Context<RbxApp>,
    target: Page,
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
    text(panel.div(), Type::BODY)
        .id(ElementId::Name(id.into()))
        .flex()
        .items_center()
        .gap(px(10.))
        .min_h(px(52.))
        .my(px(3.))
        .py(px(12.))
        .px(px(14.))
        .text_color(ink)
        .cursor_pointer()
        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
            this.hovered = if *hovered { Some(id) } else { this.hovered.filter(|h| *h != id) };
            cx.notify();
        }))
        .on_click(cx.listener(move |this, _, _, cx| this.show(target, cx)))
        .child(mark(ink))
        .child(div().relative().top(px(1.)).whitespace_nowrap().overflow_hidden().text_ellipsis().child(label))
        .children(trailing)
}
