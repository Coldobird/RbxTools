//! The "Locate steam.exe" file dialog.
//!
//! GPUI's own path prompt has no title or file-type filter, so this asks
//! Windows directly, as the Tauri build's dialog did.

use std::path::PathBuf;
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::HWND,
        System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED},
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
            SIGDN_FILESYSPATH,
        },
    },
};

/// Asks for steam.exe, owned by the window `owner`; `None` when cancelled.
/// Blocks until the dialog closes, on a thread of its own so the window keeps
/// drawing while it is open.
pub fn locate_steam(owner: isize) -> Option<PathBuf> {
    std::thread::spawn(move || {
        // SAFETY: the thread owns its COM apartment for the dialog's lifetime.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
            let path = show(HWND(owner as _));
            CoUninitialize();
            path
        }
    })
    .join()
    .ok()
    .flatten()
}

unsafe fn show(owner: HWND) -> Option<PathBuf> {
    let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
    let filters = [COMDLG_FILTERSPEC { pszName: w!("Windows application"), pszSpec: w!("*.exe") }];
    dialog.SetFileTypes(&filters).ok()?;
    dialog.SetTitle(&HSTRING::from("Locate steam.exe")).ok()?;
    dialog.SetOptions(FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM).ok()?;
    // Cancelling returns an error, which is the same "no path".
    dialog.Show(Some(owner)).ok()?;
    let path = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let text = path.to_string().ok();
    windows::Win32::System::Com::CoTaskMemFree(Some(path.0 as _));
    text.map(PathBuf::from)
}
