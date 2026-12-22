//! `--screenshot`: renders the window off-screen to a PNG, after typing any `keys`.

use super::RbxApp;
#[cfg(feature = "screenshot")]
use {
    gpui::{prelude::*, px, size},
    std::time::Duration,
};

/// Waits for the window to settle, then writes its frame to `path` and quits.
#[cfg(feature = "screenshot")]
pub async fn save_screenshot(window: gpui::WindowHandle<RbxApp>, path: std::path::PathBuf, keys: Vec<String>, (width, height): (f32, f32), cx: &mut gpui::AsyncApp) {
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
        // `hover:x,y` rests the pointer there.
        if let Some((x, y)) = key.strip_prefix("hover:").and_then(|at| at.split_once(',')) {
            let position = gpui::point(px(x.parse().unwrap_or(0.)), px(y.parse().unwrap_or(0.)));
            let event = gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent { position, pressed_button: None, modifiers: gpui::Modifiers::default() });
            let _ = cx.update_window(window.into(), |_, window, cx| window.dispatch_event(event, cx));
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
pub async fn save_screenshot(_: gpui::WindowHandle<RbxApp>, _: std::path::PathBuf, _: Vec<String>, _: (f32, f32), cx: &mut gpui::AsyncApp) {
    eprintln!("This build cannot take screenshots; build it with --features screenshot.");
    cx.update(|cx| cx.quit());
}
