//! Off-screen work: `--screenshot` renders the window to a PNG, after typing any
//! `keys`, and `--check-alignment` measures it.

use super::RbxApp;
#[cfg(feature = "screenshot")]
use {
    gpui::{prelude::*, px, size},
    std::time::Duration,
};

/// Windows gives a window placed off every display a default place, so move it
/// out of sight, where the pointer can't hover it.
#[cfg(feature = "screenshot")]
fn move_out_of_sight(window: gpui::WindowHandle<RbxApp>, cx: &mut gpui::AsyncApp) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER};
    let _ = window.update(cx, |app, _, _| {
        // SAFETY: moves this process's own window; a stale handle only fails the call.
        unsafe { SetWindowPos(app.hwnd as _, std::ptr::null_mut(), -10000, -10000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) }
    });
}

/// Ends the process with code 1 if anything is out of line.
#[cfg(feature = "screenshot")]
pub async fn check_alignment(window: gpui::WindowHandle<RbxApp>, cx: &mut gpui::AsyncApp) {
    move_out_of_sight(window, cx);
    let passed = super::alignment::check(window, cx).await;
    std::process::exit(if passed { 0 } else { 1 });
}

/// Waits for the window to settle, then writes its frame to `path` and quits.
#[cfg(feature = "screenshot")]
pub async fn save_screenshot(window: gpui::WindowHandle<RbxApp>, path: std::path::PathBuf, keys: Vec<String>, (width, height): (f32, f32), cx: &mut gpui::AsyncApp) {
    let _ = window.update(cx, |_, window, _| window.resize(size(px(width), px(height))));
    move_out_of_sight(window, cx);
    cx.background_executor().timer(Duration::from_millis(500)).await;
    for key in keys {
        // `hover:x,y` rests the pointer there; `click:x,y` also presses and releases the left button.
        let at = key.split_once(':').and_then(|(kind, at)| Some((kind, at.split_once(',')?)));
        if let Some((kind @ ("hover" | "click"), (x, y))) = at {
            let position = gpui::point(px(x.parse().unwrap_or(0.)), px(y.parse().unwrap_or(0.)));
            let modifiers = gpui::Modifiers::default();
            let mut events = vec![gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent { position, pressed_button: None, modifiers })];
            if kind == "click" {
                let button = gpui::MouseButton::Left;
                events.push(gpui::PlatformInput::MouseDown(gpui::MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false }));
                events.push(gpui::PlatformInput::MouseUp(gpui::MouseUpEvent { button, position, modifiers, click_count: 1 }));
            }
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
pub async fn save_screenshot(_: gpui::WindowHandle<RbxApp>, _: std::path::PathBuf, _: Vec<String>, _: (f32, f32), _: &mut gpui::AsyncApp) {
    unavailable();
}

#[cfg(not(feature = "screenshot"))]
pub async fn check_alignment(_: gpui::WindowHandle<RbxApp>, _: &mut gpui::AsyncApp) {
    unavailable();
}

#[cfg(not(feature = "screenshot"))]
fn unavailable() {
    eprintln!("This build cannot draw off-screen; build it with --features screenshot.");
    std::process::exit(2);
}
