//! Registers each add-on's service with Tauri.

pub mod fast_send {
    pub mod commands;
}

use rbx_core::addons::fast_send::FastSendService;
use tauri::{Manager, Runtime};

/// Puts every add-on's state under the app's management.
pub fn manage<R: Runtime>(app: &tauri::App<R>) {
    app.manage(FastSendService::new(app.path().app_config_dir().ok()));
}

/// Stops add-on work before the app exits.
pub fn shutdown<R: Runtime>(app: &tauri::AppHandle<R>) {
    if let Some(service) = app.try_state::<FastSendService>() {
        service.disconnect();
    }
}
