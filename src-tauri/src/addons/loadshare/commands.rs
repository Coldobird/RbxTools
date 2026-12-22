//! The LoadShare commands the interface can invoke.

use rbx_core::addons::loadshare::{LoadShareService, LoadShareStatus};
use rbx_core::Error;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub async fn fast_send_set_name(name: String, app: AppHandle) -> Result<LoadShareStatus, Error> {
    blocking(move || app.state::<LoadShareService>().set_name(&name)).await
}

#[tauri::command]
pub async fn fast_send_create_group(name: String, app: AppHandle) -> Result<LoadShareStatus, Error> {
    blocking(move || app.state::<LoadShareService>().create_group(&name)).await
}

#[tauri::command]
pub async fn fast_send_join(code: String, app: AppHandle) -> Result<LoadShareStatus, Error> {
    blocking(move || app.state::<LoadShareService>().join(&code)).await
}

#[tauri::command]
pub async fn fast_send_connect(id: String, app: AppHandle) -> Result<LoadShareStatus, Error> {
    blocking(move || app.state::<LoadShareService>().connect(&id)).await
}

#[tauri::command]
pub async fn fast_send_disconnect(app: AppHandle) -> Result<LoadShareStatus, Error> {
    blocking(move || Ok(app.state::<LoadShareService>().disconnect())).await
}

#[tauri::command]
pub async fn fast_send_forget_group(id: String, app: AppHandle) -> Result<LoadShareStatus, Error> {
    blocking(move || app.state::<LoadShareService>().forget_group(&id)).await
}

#[tauri::command]
pub async fn fast_send_share(paths: Vec<String>, app: AppHandle) -> Result<LoadShareStatus, Error> {
    blocking(move || app.state::<LoadShareService>().share(paths)).await
}

#[tauri::command]
pub async fn fast_send_unshare(id: String, app: AppHandle) -> Result<LoadShareStatus, Error> {
    blocking(move || Ok(app.state::<LoadShareService>().unshare(&id))).await
}

#[tauri::command]
pub async fn fast_send_download(item: String, app: AppHandle) -> Result<LoadShareStatus, Error> {
    blocking(move || app.state::<LoadShareService>().download(&item)).await
}

#[tauri::command]
pub async fn fast_send_pause(item: String, app: AppHandle) -> Result<LoadShareStatus, Error> {
    blocking(move || Ok(app.state::<LoadShareService>().pause(&item))).await
}

#[tauri::command]
pub async fn fast_send_set_save_folder(folder: String, app: AppHandle) -> Result<LoadShareStatus, Error> {
    blocking(move || app.state::<LoadShareService>().set_save_folder(folder)).await
}

#[tauri::command]
pub async fn fast_send_open_save_folder(app: AppHandle) -> Result<(), Error> {
    blocking(move || app.state::<LoadShareService>().open_save_folder()).await
}

#[tauri::command]
pub async fn fast_send_show_download(item: String, app: AppHandle) -> Result<(), Error> {
    blocking(move || app.state::<LoadShareService>().show_download(&item)).await
}

#[tauri::command]
pub async fn fast_send_status(app: AppHandle) -> Result<LoadShareStatus, Error> {
    blocking(move || Ok(app.state::<LoadShareService>().status())).await
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T, Error> + Send + 'static) -> Result<T, Error> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| Error::from(format!("Background task failed: {e}")))?
}
