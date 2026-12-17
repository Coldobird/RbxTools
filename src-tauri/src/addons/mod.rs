//! Optional tools that plug into RBX Tools. Each add-on keeps its own state
//! and commands; the app only registers them here.

pub mod fast_send;

use tauri::{Manager, Runtime};

/// Puts every add-on's state under the app's management.
pub fn manage<R: Runtime>(app: &tauri::App<R>) {
    app.manage(fast_send::FastSendService::new(app.path().app_config_dir().ok()));
}

/// Stops add-on work before the app exits.
pub fn shutdown<R: Runtime>(app: &tauri::AppHandle<R>) {
    if let Some(service) = app.try_state::<fast_send::FastSendService>() {
        service.disconnect();
    }
}
