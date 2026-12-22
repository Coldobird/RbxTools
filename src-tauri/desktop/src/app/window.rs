//! Opening the window: services, fonts, key bindings and the first view.

use super::{screenshot, Dismiss, FocusNext, FocusPrevious, RbxApp, Services, ToggleTestView, WINDOW_TITLE};
use crate::{
    design::assets,
    platform::paths,
    ui::{scroll, widgets::text_field},
};
use gpui::{prelude::*, px, size, App, Bounds, KeyBinding, TextRenderingMode, WindowBounds, WindowOptions};
use rbx_core::{
    addons::loadshare::LoadShareService,
    app::{AppService, LocalSteam, PreferencesStore},
    timings, update,
};
use std::{path::PathBuf, sync::Arc};

/// The window's default and minimum content sizes, as the Tauri build had.
const WINDOW_SIZE: (f32, f32) = (1130., 860.);

const MIN_SIZE: (f32, f32) = (740., 680.);

/// Work for a window that opens out of sight and quits when done (needs the `screenshot` feature).
pub enum Offscreen {
    /// Renders the window once to this PNG file.
    Screenshot(PathBuf),
    /// Checks that icons and text look centred; the exit code says whether they do.
    CheckAlignment,
}

/// Starts the app. `test_view` opens the UI test view, in the simulated
/// `scenes` (see [`crate::model::testview::apply`]).
pub fn run(test_view: bool, scenes: Vec<(String, String)>, offscreen: Option<Offscreen>) {
    // `--scene keys=...`: keystrokes a screenshot types first, space-separated (`shift-a`, `backspace`).
    // Screenshots hide the test panel, as the web captures do, unless `--scene panel=shown`.
    let show_panel = offscreen.is_none() || scenes.iter().any(|(name, value)| name == "panel" && value == "shown");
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
            fast_send: Arc::new(LoadShareService::new(Some(config))),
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
        scroll::bind_keys(cx);
        text_field::bind_keys(cx);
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
        if offscreen.is_some() {
            // Shown but out of sight: a hidden window renders nothing.
            bounds.origin = gpui::point(px(-10000.), px(-10000.));
        }
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            focus: offscreen.is_none(),
            window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
            titlebar: Some(gpui::TitlebarOptions { title: Some(WINDOW_TITLE.into()), ..Default::default() }),
            ..Default::default()
        };
        cx.spawn(async move |cx| {
            let window = cx.update(move |cx| {
                cx.open_window(options, move |window, cx| {
                    let app = cx.new(|cx| RbxApp::new(test_view, show_panel, window, cx));
                    if test_view {
                        app.update(cx, |app, _| {
                            for (name, value) in &scenes {
                                if let Err(error) = app.apply_scene(name, value) {
                                    eprintln!("{error}");
                                }
                            }
                        });
                    }
                    app
                })
            })
            .await
            .expect("Unable to open the RBX Tools window");
            match offscreen {
                Some(Offscreen::Screenshot(path)) => return screenshot::save_screenshot(window, path, keys, window_size, cx).await,
                Some(Offscreen::CheckAlignment) => return screenshot::check_alignment(window, cx).await,
                None => {}
            }
            timings::mark("app.ready");
            cx.background_executor().spawn(async { update::complete_startup() }).await;
        })
        .detach();
    });
}
