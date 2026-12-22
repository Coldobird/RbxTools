//! Brand, page navigation, Settings and the version (`Sidebar.tsx`).

use crate::{
    app::RbxApp,
    design::{assets, icons, layout::Layout, theme::*},
    model::{
        state::{AppState, Modal, Page},
        views::StatusIcon,
    },
    paint::{bitmap, current_icon, painted, shadow, Fill, Panel},
    ui::{
        hover::{is_hovered, track_hover},
        mark::mark,
        tools::TOOLS,
        widgets::{clickable, nudged, tip, Handler, IconPlace},
    },
};
use gpui::{div, fill, point, prelude::*, px, size, AnyElement, Bounds, Context, ElementId, SharedString};

const BORDER: f32 = 3.;

/// `tool_icon` is the Steamy Friends status icon and its opacity.
pub fn sidebar(state: &AppState, layout: Layout, tool_icon: Option<(StatusIcon, f32)>, cx: &mut Context<RbxApp>) -> impl IntoElement {
    // `padding-inline` 18, then 12 at 1000px; the nav's rule spans the full width.
    let inset = if layout.narrow() { 12. } else { 18. };
    let library = NavItem {
        active: state.page == Page::Library,
        trailing: Some(nav_count(TOOLS.len())),
        ..NavItem::new("nav-library", current_icon(icons::LIBRARY, 19.), "Tool Library")
    };
    let mut nav = div()
        .mx(px(-inset))
        .pt(px(16.))
        .px(px(inset))
        .border_t(px(3.))
        .border_color(color(0xa14d5a))
        .child(library.element(layout, cx, |app, cx| app.show_page(Page::Library, cx)));
    for tool in TOOLS {
        let status = tool_icon.filter(|_| tool.page == Page::Steamy);
        let item = NavItem {
            active: state.page == tool.page,
            trailing: status.map(|(icon, opacity)| {
                let icon = div().id("nav-status").ml_auto().opacity(opacity).child(icon.element(IconPlace::Sidebar));
                tip(icon, state.tool_label()).into_any_element()
            }),
            ..NavItem::new(("nav", tool.page as usize), tool.mark.small(), tool.name)
        };
        nav = nav.child(item.element(layout, cx, |app, cx| app.show_page(tool.page, cx)));
    }
    let settings = NavItem::new("nav-settings", current_icon(icons::SETTINGS, 19.), "Settings");
    Panel::new(Fill::Gradient(110., color(0x502a33), color(0x321d25)))
        .border(BORDER, color(0x190e14))
        .inset(vec![shadow(0., 0., 2., colors::BEVEL), shadow(0., 0., 6., color(0x3b212a))])
        .div()
        .absolute()
        .top_0()
        .bottom_0()
        .left_0()
        .w(px(layout.sidebar_width()))
        .column()
        .pt(px(BORDER + 110.))
        .px(px(BORDER + inset))
        .pb(px(BORDER + 20.))
        .child(brand(layout))
        .child(nav)
        .child(
            div()
                .mt_auto()
                .pt(px(14.))
                .border_t(px(1.))
                .border_color(color(0x713b45))
                .child(settings.element(layout, cx, |app, cx| app.open_modal(Modal::Settings, cx)))
                .child(
                    text(div(), Type::VERSION)
                        .flex()
                        .flex_wrap()
                        .justify_between()
                        .gap(px(8.))
                        .pt(px(22.))
                        .px(px(12.))
                        .text_color(colors::VERSION)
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
        .row()
        .gap(px(8.))
        .px(px(padding))
        // `repeating-linear-gradient(0deg, #321a25 0 4px, #3b1e2b 4px 8px)`: 4px bands from the bottom.
        .child(painted(|bounds, window| {
            let mut bottom = bounds.bottom();
            let mut band = 0;
            while bottom > bounds.top() {
                let top = (bottom - px(4.)).max(bounds.top());
                let shade = color(if band % 2 == 0 { 0x321a25 } else { 0x3b1e2b });
                window.paint_quad(fill(Bounds { origin: point(bounds.left(), top), size: size(bounds.size.width, bottom - top) }, shade));
                bottom = top;
                band += 1;
            }
        }).cover())
        .child(
            Panel::new(color(0x602a38))
                .border(3., color(0xb8636d))
                .inset(vec![shadow(0., 0., 2., color(0x35202a))])
                .div()
                .square(emblem)
                .centered()
                .child(bitmap(assets::app_logo(), logo, logo, None, None)),
        )
        .child(
            text(div(), name)
                .relative()
                .top(px(1.))
                .column()
                .child("RBX")
                .child(div().text_color(colors::ACCENT_SOFT).child("TOOLS")),
        )
}

fn nav_count(count: usize) -> AnyElement {
    let badge = text(div(), Type::BODY)
        .ml_auto()
        .size(px(21.))
        .w(px(22.))
        .flex_shrink_0()
        .centered()
        .line_height(px(10.))
        .bg(color(0x4c2732))
        .text_color(colors::ACCENT_SOFT)
        .child(mark("nav-count-label", div().child(count.to_string())));
    mark("nav-count", badge).into_any_element()
}

/// A `.nav-item` button.
struct NavItem {
    id: ElementId,
    mark: AnyElement,
    label: SharedString,
    active: bool,
    trailing: Option<AnyElement>,
}

impl NavItem {
    fn new(id: impl Into<ElementId>, mark: impl IntoElement, label: &'static str) -> Self {
        Self { id: id.into(), mark: mark.into_any_element(), label: label.into(), active: false, trailing: None }
    }

    fn element(self, layout: Layout, cx: &mut Context<RbxApp>, handler: impl Handler) -> impl IntoElement {
        let (padding, gap) = if layout.narrow() { (8., 6.) } else { (12., 10.) };
        // `.nav-item:hover` follows `.nav-item.active` in the stylesheet, so hover wins.
        let panel = match (is_hovered(&self.id, cx), self.active) {
            (true, _) => Panel::new(colors::NAV_HOVER),
            (false, true) => Panel::new(colors::NAV_ACTIVE),
            (false, false) => Panel::default(),
        };
        let (panel, ink) = if self.active {
            let panel = panel
                .border(2., color(0xd46b76))
                .inset(vec![shadow(2., 2., 0., color(0xef9092)), shadow(-2., -2., 0., color(0x642f3d))])
                .outer(vec![shadow(2., 3., 0., color(0x1d1117))]);
            (panel.padded(10., padding), colors::NAV_ACTIVE_TEXT)
        } else {
            // The border keeps its room.
            (panel.padded(12., padding + 2.), colors::NAV_TEXT)
        };
        let icon = mark(format_args!("{}-icon", self.id), self.mark);
        let words = nudged(self.label).whitespace_nowrap().overflow_hidden().text_ellipsis();
        let words = mark(format_args!("{}-label", self.id), words);
        let name = self.id.clone();
        let item = text(panel, Type::BODY)
            .id(self.id)
            .row()
            .gap(px(gap))
            .min_h(px(52.))
            .my(px(3.))
            .text_color(ink)
            .child(icon)
            .child(words)
            .children(self.trailing);
        mark(name, clickable(track_hover(item, cx), true, cx, handler))
    }
}
