//! One RBX Tools at a time: a second launch brings the running window forward
//! and exits, as the Tauri single-instance plugin did.

/// Holds the instance mutex for the life of the app.
pub struct Instance(#[cfg(windows)] #[allow(dead_code)] windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
pub fn acquire() -> Option<Instance> {
    use windows_sys::Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE},
    };
    let name = wide("Local\\RBXTools.Desktop.Instance");
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if mutex.is_null() || unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        // Without a mutex there is no way to tell; run rather than refuse to start.
        return Some(Instance(mutex));
    }
    let title = wide(crate::ui::WINDOW_TITLE);
    let window = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if !window.is_null() {
        unsafe {
            if IsIconic(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            }
            SetForegroundWindow(window);
        }
    }
    None
}

#[cfg(not(windows))]
pub fn acquire() -> Option<Instance> {
    Some(Instance())
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
