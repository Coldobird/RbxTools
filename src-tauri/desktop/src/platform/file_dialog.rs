//! Windows file dialogs: "Locate steam.exe" and LoadShare's file and folder pickers.
//!
//! GPUI's own path prompt has no title or file-type filter, so this asks
//! Windows directly, as the Tauri build's dialogs did.

use std::path::PathBuf;
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::HWND,
        System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED},
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FileOpenDialog, IFileOpenDialog, IShellItem, FILEOPENDIALOGOPTIONS, FOS_ALLOWMULTISELECT,
            FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
        },
    },
};

/// Asks for steam.exe, owned by the window `owner`; `None` when cancelled.
pub fn locate_steam(owner: isize) -> Option<PathBuf> {
    pick(owner, "Locate steam.exe", FOS_FILEMUSTEXIST, true).into_iter().next()
}

/// Files to share; empty when cancelled.
pub fn choose_files(owner: isize) -> Vec<PathBuf> {
    pick(owner, "Choose files to share", FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT, false)
}

pub fn choose_folder(owner: isize, title: &'static str) -> Option<PathBuf> {
    pick(owner, title, FOS_PICKFOLDERS, false).into_iter().next()
}

/// Blocks until the dialog closes, on a thread of its own so the window keeps
/// drawing while it is open.
fn pick(owner: isize, title: &'static str, options: FILEOPENDIALOGOPTIONS, exe_only: bool) -> Vec<PathBuf> {
    std::thread::spawn(move || {
        // SAFETY: the thread owns its COM apartment for the dialog's lifetime.
        unsafe {
            if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
                return Vec::new();
            }
            let paths = show(HWND(owner as _), title, options, exe_only).unwrap_or_default();
            CoUninitialize();
            paths
        }
    })
    .join()
    .unwrap_or_default()
}

unsafe fn show(owner: HWND, title: &str, options: FILEOPENDIALOGOPTIONS, exe_only: bool) -> Option<Vec<PathBuf>> {
    let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
    if exe_only {
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Windows application"), pszSpec: w!("*.exe") }]).ok()?;
    }
    dialog.SetTitle(&HSTRING::from(title)).ok()?;
    dialog.SetOptions(options | FOS_FORCEFILESYSTEM).ok()?;
    // Cancelling returns an error, which is the same "no path".
    dialog.Show(Some(owner)).ok()?;
    let items = dialog.GetResults().ok()?;
    let paths = (0..items.GetCount().ok()?).filter_map(|i| path(&items.GetItemAt(i).ok()?)).collect();
    Some(paths)
}

unsafe fn path(item: &IShellItem) -> Option<PathBuf> {
    let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let text = name.to_string().ok();
    CoTaskMemFree(Some(name.0 as _));
    text.map(PathBuf::from)
}
