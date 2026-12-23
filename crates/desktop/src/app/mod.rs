//! The app: its state, services and window, and how one frame is put together.

mod actions;
#[cfg(feature = "screenshot")]
mod alignment;
mod animation;
mod live;
mod navigation;
mod screenshot;
mod window;

use crate::{
    design::{layout::Layout, theme::*},
    model::{
        state::{AppState, Page},
        testview,
        views::StatusIcon,
    },
    platform::window::window_handle,
    ui::{
        focus::{self, DialogFocus},
        hover, motion,
        overlays::{
            modal,
            test_panel::{self, TestPanel},
            toasts,
        },
        pages::{
            library,
            loadshare::{self, LoadShare},
            steamy,
        },
        scroll::{self, Scroll, Scroller},
        shell::{landscape, page_scroll::PAGE_LOOK, sidebar},
    },
};
use gpui::{actions, div, prelude::*, px, Context, FocusHandle, Global, Task, Window};
use live::Background;
use rbx_core::{addons::loadshare::LoadShareService, app::AppService};
use std::{
    sync::{Arc, OnceLock},
    time::Instant,
};
pub use window::{run, Offscreen};

pub const WINDOW_TITLE: &str = "RBX Tools";
/// GPUI snaps layout edges to pixels rounding midpoints toward zero; the
/// design rounds them up, as browsers do. Shifting all content by this much makes every x.5 edge
/// round up while whole-pixel edges stay put.
const MIDPOINT_BIAS: f32 = 1. / 32.;

actions!(rbx_tools, [Dismiss, ToggleTestView, FocusNext, FocusPrevious]);

/// The backend services, shared by every view.
pub struct Services {
    pub steam: Arc<AppService>,
    pub loadshare: Arc<LoadShareService>,
}

impl Global for Services {}

/// Milliseconds on a monotonic clock, for the connection grace period.
pub fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub struct RbxApp {
    pub state: AppState,
    pub loadshare: LoadShare,
    pub page_scroll: Scroller,
    pub test_panel: TestPanel,
    pub dialog_focus: DialogFocus,
    pub background: Background,
    pub hwnd: isize,
    pub focus: FocusHandle,
    /// A pending redraw for stepped animations.
    pub redraw: Option<(u64, Task<()>)>,
    /// The sidebar's status icon and when it appeared, for its fade.
    pub sidebar_icon: Option<(StatusIcon, u64)>,
}

impl RbxApp {
    fn new(test_view: bool, show_panel: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.observe_window_activation(window, |app, window, cx| {
            if window.is_window_active() {
                app.window_shown(cx);
            }
        })
        .detach();
        // When the focused control goes away, the app takes its keys again.
        cx.on_focus_lost(window, |app, window, cx| window.focus(&app.focus, cx)).detach();
        let mut app = Self {
            state: AppState::initial(test_view),
            loadshare: LoadShare::new(!test_view, window, cx),
            page_scroll: Scroller::default(),
            test_panel: TestPanel::new(show_panel),
            dialog_focus: DialogFocus::default(),
            background: Background::default(),
            hwnd: window_handle(window),
            focus,
            redraw: None,
            sidebar_icon: None,
        };
        app.start(cx);
        app
    }

    /// Puts the test view in a simulated state (`--scene name=value`).
    fn apply_scene(&mut self, name: &str, value: &str) -> Result<(), String> {
        match name {
            // The screenshot's own settings.
            "keys" | "panel" | "size" => Ok(()),
            _ if name.starts_with("loadshare") => self.apply_loadshare_scene(name, value),
            _ => testview::apply(&mut self.state, name, value),
        }
    }
}

impl Render for RbxApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let viewport_width = f32::from(viewport.width);
        let layout = Layout { width: viewport_width, height: f32::from(viewport.height) };
        let tool_icon = self.state.tool_icon();
        // Every stepped animation on screen asks for its next step here.
        let icons = [tool_icon, self.state.restart_icon(), self.state.network_icon()].into_iter().flatten().filter_map(StatusIcon::step_ms);
        let loadshare = (self.state.page == Page::LoadShare).then(|| self.loadshare.steps()).into_iter().flatten();
        if let Some(due) = icons.chain(loadshare).filter_map(motion::next_step).min() {
            self.redraw_at(due, cx);
        }
        let sidebar_opacity = self.sidebar_icon_opacity(tool_icon, cx);
        focus::begin_frame(cx);
        hover::begin_frame(cx);
        focus::enter(focus::Region::Page, cx);
        focus::scrolls_with(Some(&self.page_scroll), cx);
        let page = match self.state.page {
            Page::Library => library::page(&self.state, layout, cx).into_any_element(),
            Page::Steamy => steamy::page(&self.state, layout, cx).into_any_element(),
            Page::LoadShare => loadshare::page(self, layout, cx),
        };
        focus::scrolls_with(None, cx);
        self.sync_loadshare_fields(window, cx);
        focus::enter(focus::Region::Dialog, cx);
        let modal = match (&self.loadshare.state.confirm, self.state.modal) {
            (Some(confirm), _) => Some(modal::confirm_layer(&confirm.clone(), viewport_width, cx).into_any_element()),
            (None, Some(modal)) => Some(modal::layer(self, modal, viewport_width, cx).into_any_element()),
            (None, None) => None,
        };
        focus::enter(focus::Region::Toasts, cx);
        let toasts = toasts::stack(self, viewport_width, cx);
        focus::enter(focus::Region::Panel, cx);
        let test_panel = test_panel::panel(self, viewport_width, cx);
        focus::enter(focus::Region::Sidebar, cx);
        let sidebar = sidebar::sidebar(&self.state, layout, tool_icon.map(|icon| (icon, sidebar_opacity)), cx);
        let modal_open = modal.is_some();
        self.dialog_focus.update(modal_open, "modal-close", window, cx);
        let (padding_top, padding_x, padding_bottom) = layout.main_padding();
        let content = div()
            .absolute()
            // A fraction of the window, because GPUI pre-rounds absolute lengths.
            .left(gpui::relative(MIDPOINT_BIAS / viewport_width))
            .top(gpui::relative(MIDPOINT_BIAS / f32::from(viewport.height)))
            .size_full()
            .child(
                // `.pocket-landscape` is fixed: it stays put while the page scrolls.
                div().absolute().top_0().bottom_0().left(px(layout.sidebar_width())).w(px(layout.workspace_width())).child(landscape::layer(layout.height)),
            )
            .child(
                // The whole window scrolls the page, as the document does, sidebar and gutter included.
                div()
                    .id("page-scroll")
                    .absolute()
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.page_scroll.handle)
                    .child(
                        div().ml(px(layout.sidebar_width())).w(px(layout.workspace_width())).overflow_hidden().child(
                            div()
                                .relative()
                                .w_full()
                                .max_w(px(1180.))
                                .mx_auto()
                                .pt(px(padding_top))
                                .px(px(padding_x))
                                .pb(px(padding_bottom))
                                .child(page),
                        ),
                    ),
            )
            .child(self.page_scroll.bar(&PAGE_LOOK).absolute().top_0().right_0().bottom_0().w(px(PAGE_LOOK.width)))
            .child(sidebar)
            .children(modal)
            // `z-index`: toasts 40 over dialogs 30, and the panel 60 over both.
            .children(toasts)
            .children(test_panel);
        div()
            .id("app")
            .track_focus(&self.focus)
            .on_action(cx.listener(|app, _: &Dismiss, _, cx| app.dismiss_modal(cx)))
            .on_action(cx.listener(|app, _: &ToggleTestView, _, cx| app.toggle_test_view(cx)))
            .on_action(cx.listener(move |app, by: &Scroll, window, cx| {
                // An open dialog holds the page still.
                if !modal_open {
                    let list = (app.state.page == Page::LoadShare).then_some(&app.loadshare.items);
                    let areas: Vec<&Scroller> = std::iter::once(&app.page_scroll).chain(list).collect();
                    scroll::on_key(by, &areas, window, cx);
                }
            }))
            .on_action(cx.listener(|_, _: &FocusNext, window, cx| focus::step(true, window, cx)))
            .on_action(cx.listener(|_, _: &FocusPrevious, window, cx| focus::step(false, window, cx)))
            .size_full()
            .relative()
            .bg(colors::PAGE)
            .text_color(colors::TEXT)
            .child(content)
    }
}
