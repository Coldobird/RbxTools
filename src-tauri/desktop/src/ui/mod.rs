//! The window: sidebar, current page and the landscape behind them.

mod landscape;
mod library;
mod sidebar;

use crate::{assets, paths, theme::*};
use gpui::{
    div, prelude::*, px, size, App, Bounds, Context, Global, TextRenderingMode, Window, WindowBounds,
    WindowOptions,
};
use rbx_core::{
    addons::fast_send::FastSendService,
    app::{AppService, LocalSteam, PreferencesStore},
    timings, update,
};

pub const WINDOW_TITLE: &str = "RBX Tools";
/// The window's default and minimum content sizes, as the Tauri build had.
const WINDOW_SIZE: (f32, f32) = (1130., 860.);
const MIN_SIZE: (f32, f32) = (740., 680.);
/// Width the web UI always reserves for the page scrollbar (`scrollbar-gutter: stable`).
pub const SCROLLBAR_GUTTER: f32 = 15.;

/// The backend services, shared by every view.
pub struct Services {
    pub steam: AppService,
    pub fast_send: FastSendService,
}

impl Global for Services {}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Library,
    Steamy,
    LoadShare,
}

pub fn run() {
    gpui_platform::application().run(|cx: &mut App| {
        timings::mark("app.setup.start");
        if let Some(folder) = paths::log_dir() {
            timings::init(folder);
        }
        let config = paths::config_dir().expect("APPDATA is not set");
        let preferences = PreferencesStore::open(&config).expect("Could not open the preferences folder");
        cx.set_global(Services {
            steam: AppService::new(LocalSteam::new(), preferences),
            fast_send: FastSendService::new(Some(config)),
        });
        assets::load_fonts(cx);
        // Grayscale keeps the pixel fonts' edges whole at their native sizes.
        cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
        timings::mark("app.setup.end");

        cx.on_app_quit(|cx| {
            timings::mark("app.exit");
            let services = cx.global::<Services>();
            services.steam.resume_network_on_exit();
            services.fast_send.disconnect();
            async {}
        })
        .detach();
        cx.on_window_closed(|cx, _| cx.quit()).detach();

        let bounds = Bounds::centered(None, size(px(WINDOW_SIZE.0), px(WINDOW_SIZE.1)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
            titlebar: Some(gpui::TitlebarOptions { title: Some(WINDOW_TITLE.into()), ..Default::default() }),
            ..Default::default()
        };
        cx.spawn(async move |cx| {
            cx.update(|cx| cx.open_window(options, |_, cx| cx.new(|_| RbxApp { page: Page::Library, hovered: None })))
                .await
                .expect("Unable to open the RBX Tools window");
            timings::mark("app.ready");
            cx.background_executor().spawn(async { update::complete_startup() }).await;
        })
        .detach();
    });
}

pub struct RbxApp {
    page: Page,
    /// The hovered control's id; boxes painted by `Panel` change colour on hover.
    hovered: Option<&'static str>,
}

impl RbxApp {
    fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
    }
}

impl Render for RbxApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let workspace_width = f32::from(viewport.width) - sidebar::WIDTH - SCROLLBAR_GUTTER;
        let page = match self.page {
            Page::Library => library::page(workspace_width, self.hovered, cx).into_any_element(),
            // shortcut: the tool pages arrive in the next port phase; until then they say so.
            Page::Steamy | Page::LoadShare => text(div(), Type::BODY)
                .text_color(color(colors::TEXT))
                .child("This page is not ported yet.")
                .into_any_element(),
        };
        div()
            .size_full()
            .relative()
            .bg(color(colors::PAGE))
            .text_color(color(colors::TEXT))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(sidebar::WIDTH))
                    .w(px(workspace_width))
                    .overflow_hidden()
                    .child(landscape::layer(f32::from(viewport.height)))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .max_w(px(1180.))
                            .mx_auto()
                            .pt(px(36.))
                            .px(px(38.))
                            .pb(px(64.))
                            .child(page),
                    ),
            )
            .child(sidebar::sidebar(self.page, self.hovered, cx))
    }
}
