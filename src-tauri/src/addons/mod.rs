//! Registers each add-on's service with Tauri.

pub mod loadshare {
    pub mod commands;
}

use rbx_core::addons::loadshare::LoadShareService;
use tauri::{Manager, Runtime};

/// Puts every add-on's state under the app's management.
pub fn manage<R: Runtime>(app: &tauri::App<R>) {
    app.manage(LoadShareService::new(app.path().app_config_dir().ok()));
}

/// Stops add-on work before the app exits.
pub fn shutdown<R: Runtime>(app: &tauri::AppHandle<R>) {
    if let Some(service) = app.try_state::<LoadShareService>() {
        service.disconnect();
    }
}
