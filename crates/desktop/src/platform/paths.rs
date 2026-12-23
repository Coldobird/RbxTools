//! The app's per-user folders. They match the earlier
//! Tauri versions' (`dev.rbxtools.desktop`), so preferences and LoadShare groups carry over.

use std::{env, path::PathBuf};

const IDENTIFIER: &str = "dev.rbxtools.desktop";

/// Preferences and add-on settings: `%APPDATA%\dev.rbxtools.desktop`.
pub fn config_dir() -> Option<PathBuf> {
    env::var_os("APPDATA").map(|root| PathBuf::from(root).join(IDENTIFIER))
}

/// The timing log: `%LOCALAPPDATA%\dev.rbxtools.desktop\logs`.
pub fn log_dir() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA").map(|root| PathBuf::from(root).join(IDENTIFIER).join("logs"))
}
