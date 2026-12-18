//! The window: sidebar, current page, the landscape behind them, notices and dialogs.

mod controller;
mod focus;
mod input;
mod landscape;
mod layout;
mod library;
mod loadshare;
mod modal;
mod pagescroll;
mod sidebar;
mod steamy;
mod testpanel;
mod toasts;
mod widgets;

use crate::{
    assets,
    model::{
        state::{AppState, Page},
        views::StatusIcon,
    },
    paths,
    theme::*,
};
use controller::{now_ms, Background};
use gpui::{
    actions, div, prelude::*, px, size, App, Bounds, Context, FocusHandle, Global, KeyBinding, Task, TextRenderingMode, Window,
    WindowBounds, WindowOptions,
};
use rbx_core::{
    addons::fast_send::FastSendService,
    app::{AppService, LocalSteam, PreferencesStore},
    timings, update,
};
use std::{sync::Arc, time::Duration};

pub const WINDOW_TITLE: &str = "RBX Tools";
/// The window's default and minimum content sizes, as the Tauri build had.
const WINDOW_SIZE: (f32, f32) = (1130., 860.);
const MIN_SIZE: (f32, f32) = (740., 680.);
/// Width the web UI always reserves for the page scrollbar (`scrollbar-gutter: stable`).
pub const SCROLLBAR_GUTTER: f32 = 15.;
/// GPUI snaps layout edges to pixels rounding midpoints toward zero; Chromium
/// rounds them up. Shifting all content by this much makes every x.5 edge
/// round up while whole-pixel edges stay put.
const MIDPOINT_BIAS: f32 = 1. / 32.;
/// Steps of the restart spin; the spinner's steps are twice as long.
const ANIMATION_STEP_MS: u64 = 150;

actions!(rbx_tools, [Dismiss, ToggleTestView, FocusNext, FocusPrevious]);

/// The backend services, shared by every view.
pub struct Services {
    pub steam: Arc<AppService>,
    pub fast_send: Arc<FastSendService>,
}

impl Global for Services {}

/// Starts the app. `test_view` opens the UI test view, in the simulated
/// `scenes` (see [`crate::model::testview::apply`]).
/// With `screenshot`, the window opens off-screen, renders once to that PNG
/// file and quits (needs the `screenshot` feature).
pub fn run(test_view: bool, scenes: Vec<(String, String)>, screenshot: Option<std::path::PathBuf>) {
    // `--scene keys=...`: keystrokes a screenshot types first, space-separated (`shift-a`, `backspace`).
    // Screenshots hide the test panel, as the web captures do, unless `--scene panel=shown`.
    let show_panel = screenshot.is_none() || scenes.iter().any(|(name, value)| name == "panel" && value == "shown");
    let keys: Vec<String> = scenes.iter().filter(|(name, _)| name == "keys").flat_map(|(_, value)| value.split(' ').map(str::to_owned)).collect();
    // `--scene size=WxH`: the screenshot's window size, for the narrow layouts.
    let window_size = scenes
        .iter()
        .find(|(name, _)| name == "size")
        .and_then(|(_, value)| value.split_once('x'))
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .unwrap_or(WINDOW_SIZE);
    gpui_platform::application().run(move |cx: &mut App| {
        timings::mark("app.setup.start");
        if let Some(folder) = paths::log_dir() {
            timings::init(folder);
        }
        let config = paths::config_dir().expect("APPDATA is not set");
        let preferences = PreferencesStore::open(&config).expect("Could not open the preferences folder");
        cx.set_global(Services {
            steam: Arc::new(AppService::new(LocalSteam::new(), preferences)),
            fast_send: Arc::new(FastSendService::new(Some(config))),
        });
        assets::load_fonts(cx);
        // Grayscale keeps the pixel fonts' edges whole at their native sizes.
        cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
        cx.bind_keys([
            KeyBinding::new("escape", Dismiss, None),
            KeyBinding::new("ctrl-shift-t", ToggleTestView, None),
            KeyBinding::new("tab", FocusNext, None),
            KeyBinding::new("shift-tab", FocusPrevious, None),
        ]);
        input::bind_keys(cx);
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

        let mut bounds = Bounds::centered(None, size(px(WINDOW_SIZE.0), px(WINDOW_SIZE.1)), cx);
        if screenshot.is_some() {
            // Shown but out of sight: a hidden window renders nothing.
            bounds.origin = gpui::point(px(-10000.), px(-10000.));
        }
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            focus: screenshot.is_none(),
            window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
            titlebar: Some(gpui::TitlebarOptions { title: Some(WINDOW_TITLE.into()), ..Default::default() }),
            ..Default::default()
        };
        cx.spawn(async move |cx| {
            let window = cx.update(move |cx| {
                cx.open_window(options, move |window, cx| {
                    let mut state = AppState::initial(test_view);
                    for (name, value) in scenes.iter().filter(|(name, _)| test_view && !name.starts_with("loadshare") && name != "keys" && name != "panel" && name != "size") {
                        if let Err(error) = crate::model::testview::apply(&mut state, name, value) {
                            eprintln!("{error}");
                        }
                    }
                    let hwnd = window_handle(window);
                    cx.new(|cx| {
                        let focus = cx.focus_handle();
                        window.focus(&focus, cx);
                        cx.observe_window_activation(window, |app: &mut RbxApp, window, cx| {
                            if window.is_window_active() {
                                app.window_shown(cx);
                            }
                        })
                        .detach();
                        let loadshare = loadshare::LoadShare::new(!test_view, window, cx);
                        let mut app = RbxApp {
                            loadshare,
                            page_scroll: pagescroll::PageScroll::default(),
                            test_panel: testpanel::TestPanel::new(show_panel),
                            dialog_focus: focus::DialogFocus::default(),
                            state,
                            hovered: None,
                            background: Background::default(),
                            hwnd,
                            focus,
                            redraw: None,
                            sidebar_icon: None,
                        };
                        for (name, value) in scenes.iter().filter(|(name, _)| test_view && name.starts_with("loadshare")) {
                            if let Err(error) = app.apply_loadshare_scene(name, value) {
                                eprintln!("{error}");
                            }
                        }
                        app.start(cx);
                        app
                    })
                })
            })
            .await
            .expect("Unable to open the RBX Tools window");
            if let Some(path) = screenshot {
                save_screenshot(window, path, keys, window_size, cx).await;
                return;
            }
            timings::mark("app.ready");
            cx.background_executor().spawn(async { update::complete_startup() }).await;
        })
        .detach();
    });
}

/// Waits for the window to settle, then writes its frame to `path` and quits.
#[cfg(feature = "screenshot")]
async fn save_screenshot(window: gpui::WindowHandle<RbxApp>, path: std::path::PathBuf, keys: Vec<String>, (width, height): (f32, f32), cx: &mut gpui::AsyncApp) {
    // Windows gives a window placed off every display a default size and place,
    // so size it, then move it out of sight, where the pointer can't hover it.
    let _ = window.update(cx, |app, window, _| {
        window.resize(size(px(width), px(height)));
        use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER};
        // SAFETY: moves this process's own window; a stale handle only fails the call.
        unsafe { SetWindowPos(app.hwnd as _, std::ptr::null_mut(), -10000, -10000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    });
    cx.background_executor().timer(Duration::from_millis(500)).await;
    for key in keys {
        // `click:x,y` presses and releases the left button there.
        if let Some((x, y)) = key.strip_prefix("click:").and_then(|at| at.split_once(',')) {
            let position = gpui::point(px(x.parse().unwrap_or(0.)), px(y.parse().unwrap_or(0.)));
            let modifiers = gpui::Modifiers::default();
            let events = [
                gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent { position, pressed_button: None, modifiers }),
                gpui::PlatformInput::MouseDown(gpui::MouseDownEvent { button: gpui::MouseButton::Left, position, modifiers, click_count: 1, first_mouse: false }),
                gpui::PlatformInput::MouseUp(gpui::MouseUpEvent { button: gpui::MouseButton::Left, position, modifiers, click_count: 1 }),
            ];
            for event in events {
                let _ = cx.update_window(window.into(), |_, window, cx| window.dispatch_event(event, cx));
                cx.background_executor().timer(Duration::from_millis(30)).await;
            }
            continue;
        }
        let source: &'static str = Box::leak(key.into_boxed_str());
        match gpui::Keystroke::parse(source) {
            Ok(keystroke) => {
                // The untyped handle doesn't hold the root view, which the keystroke's handlers update.
                let _ = cx.update_window(window.into(), |_, window, cx| window.dispatch_keystroke(keystroke, cx));
            }
            Err(error) => eprintln!("Bad key {source}: {error}"),
        }
        cx.background_executor().timer(Duration::from_millis(20)).await;
    }
    cx.background_executor().timer(Duration::from_millis(1000)).await;
    let image = window.update(cx, |_, window, _| window.render_to_image());
    match image {
        Ok(Ok(image)) => image.save(&path).unwrap_or_else(|error| eprintln!("Could not save {}: {error}", path.display())),
        Ok(Err(error)) | Err(error) => eprintln!("Could not render the window: {error}"),
    }
    cx.update(|cx| cx.quit());
}

#[cfg(not(feature = "screenshot"))]
async fn save_screenshot(_: gpui::WindowHandle<RbxApp>, _: std::path::PathBuf, _: Vec<String>, _: (f32, f32), cx: &mut gpui::AsyncApp) {
    eprintln!("This build cannot take screenshots; build it with --features screenshot.");
    cx.update(|cx| cx.quit());
}

/// The window's Win32 handle, for its file dialog and minimized check.
fn window_handle(window: &Window) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
        _ => 0,
    }
}

/// The window is minimized: the web UI's hidden page, which stops polling.
pub fn window_is_minimized(hwnd: isize) -> bool {
    // SAFETY: IsIconic only reads the window's state; an invalid handle reads as not minimized.
    hwnd != 0 && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd as _) != 0 }
}

pub struct RbxApp {
    pub(crate) state: AppState,
    loadshare: loadshare::LoadShare,
    page_scroll: pagescroll::PageScroll,
    test_panel: testpanel::TestPanel,
    dialog_focus: focus::DialogFocus,
    /// The hovered control's id; boxes painted by `Panel` change colour on hover.
    pub(crate) hovered: Option<&'static str>,
    background: Background,
    hwnd: isize,
    focus: FocusHandle,
    /// A pending redraw for stepped animations.
    redraw: Option<(u64, Task<()>)>,
    /// The sidebar's status icon and when it appeared, for its fade.
    sidebar_icon: Option<(StatusIcon, u64)>,
}

impl RbxApp {
    /// Redraws at `due` (ms on [`now_ms`]'s clock), unless an earlier redraw is pending.
    fn redraw_at(&mut self, due: u64, cx: &mut Context<Self>) {
        if self.redraw.as_ref().is_some_and(|(pending, _)| *pending <= due) {
            return;
        }
        let wait = Duration::from_millis(due.saturating_sub(now_ms()));
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |app, cx| {
                app.redraw = None;
                cx.notify();
            });
        });
        self.redraw = Some((due, task));
    }

    /// The sidebar icon's opacity: running and connected fade out over the
    /// fifth second after they appear (`status-icon-expire`).
    fn sidebar_icon_opacity(&mut self, icon: Option<StatusIcon>, cx: &mut Context<Self>) -> f32 {
        let now = now_ms();
        let expires = |icon: StatusIcon| matches!(icon, StatusIcon::Running | StatusIcon::Connected);
        self.sidebar_icon = match (icon, self.sidebar_icon) {
            // The animation runs on, unrestarted, when the icon swaps between the two.
            (Some(icon), Some((previous, since))) if expires(icon) && expires(previous) => Some((icon, since)),
            (Some(icon), _) => Some((icon, now)),
            (None, _) => None,
        };
        let Some((_, since)) = self.sidebar_icon.filter(|(icon, _)| expires(*icon)) else {
            return 1.;
        };
        let age = now - since;
        match age {
            0..4000 => {
                self.redraw_at(since + 4000, cx);
                1.
            }
            4000..5000 => {
                // A continuous fade: redraw every frame until it ends.
                self.redraw_at(now + 16, cx);
                1. - (age - 4000) as f32 / 1000.
            }
            _ => 0.,
        }
    }
}

impl Render for RbxApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let viewport_width = f32::from(viewport.width);
        let layout = layout::Layout { width: viewport_width, height: f32::from(viewport.height) };
        let tool_icon = self.state.tool_icon();
        let animated = [tool_icon, self.state.restart_icon(), self.state.network_icon()].into_iter().flatten().any(StatusIcon::is_animated);
        // Every stepped animation on screen asks for its next step here.
        let now = now_ms();
        let next = |step: u64| now - now % step + step;
        let loadshare = (self.state.page == Page::LoadShare).then(|| self.loadshare.next_frame(next)).flatten();
        if let Some(due) = animated.then(|| next(ANIMATION_STEP_MS)).into_iter().chain(loadshare).min() {
            self.redraw_at(due, cx);
        }
        let sidebar_opacity = self.sidebar_icon_opacity(tool_icon, cx);
        focus::begin_frame(cx);
        focus::enter(focus::Region::Page, cx);
        let hovered = self.hovered;
        let page = match self.state.page {
            Page::Library => library::page(&self.state, layout, hovered, cx).into_any_element(),
            Page::Steamy => steamy::page(&self.state, layout, hovered, cx).into_any_element(),
            Page::LoadShare => loadshare::page(self, layout, cx),
        };
        self.sync_loadshare_fields(window, cx);
        focus::enter(focus::Region::Dialog, cx);
        let modal = match (&self.loadshare.state.confirm, self.state.modal) {
            (Some(confirm), _) => Some(modal::confirm_layer(self, &confirm.clone(), viewport_width, cx).into_any_element()),
            (None, Some(modal)) => Some(modal::layer(self, modal, viewport_width, cx).into_any_element()),
            (None, None) => None,
        };
        focus::enter(focus::Region::Toasts, cx);
        let toasts = toasts::stack(self, viewport_width, cx);
        focus::enter(focus::Region::Panel, cx);
        let test_panel = testpanel::panel(self, viewport_width, cx);
        focus::enter(focus::Region::Sidebar, cx);
        let sidebar = sidebar::sidebar(&self.state, layout, tool_icon.map(|icon| (icon, sidebar_opacity)), hovered, cx);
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
            .child(self.page_scroll.scrollbar())
            .child(sidebar)
            .children(toasts)
            .children(modal)
            // `z-index: 60`: the panel stays above dialogs.
            .children(test_panel);
        div()
            .id("app")
            .track_focus(&self.focus)
            .on_action(cx.listener(|app, _: &Dismiss, _, cx| app.dismiss_modal(cx)))
            .on_action(cx.listener(|app, _: &ToggleTestView, _, cx| app.toggle_test_view(cx)))
            .on_action(cx.listener(|_, _: &FocusNext, window, cx| focus::step(true, window, cx)))
            .on_action(cx.listener(|_, _: &FocusPrevious, window, cx| focus::step(false, window, cx)))
            .size_full()
            .relative()
            .bg(color(colors::PAGE))
            .text_color(color(colors::TEXT))
            .child(content)
    }
}
