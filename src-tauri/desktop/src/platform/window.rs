//! The Win32 window behind the GPUI one.

use gpui::Window;
use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};

/// The window's Win32 handle, for its file dialog and minimized check.
pub fn window_handle(window: &Window) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
        _ => 0,
    }
}

/// The window is minimized: the web UI's hidden page, which stops polling.
pub fn is_minimized(hwnd: isize) -> bool {
    // SAFETY: IsIconic only reads the window's state; an invalid handle reads as not minimized.
    hwnd != 0 && unsafe { IsIconic(hwnd as _) != 0 }
}

/// Set once the alignment checks compare frames, which must differ only in what they hide.
#[cfg(feature = "screenshot")]
static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(feature = "screenshot")]
pub fn hold_animations() {
    HELD.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Windows' "Animation effects" setting.
pub fn animations_enabled() -> bool {
    #[cfg(feature = "screenshot")]
    if HELD.load(std::sync::atomic::Ordering::Relaxed) {
        return false;
    }
    let mut enabled = 1i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0) };
    enabled != 0
}
