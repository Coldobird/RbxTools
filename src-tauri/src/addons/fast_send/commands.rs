//! The Fast Send commands the interface can invoke.

use super::{FastSendService, FastSendStatus, Plan};
use crate::Error;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub async fn fast_send_host(plan: Plan, app: AppHandle) -> Result<FastSendStatus, Error> {
    blocking(move || app.state::<FastSendService>().host(plan)).await
}

#[tauri::command]
pub async fn fast_send_join(plan: Plan, code: String, app: AppHandle) -> Result<FastSendStatus, Error> {
    blocking(move || app.state::<FastSendService>().join(plan, &code)).await
}

#[tauri::command]
pub fn fast_send_cancel(app: AppHandle) -> FastSendStatus {
    app.state::<FastSendService>().cancel()
}

#[tauri::command]
pub fn fast_send_status(app: AppHandle) -> FastSendStatus {
    app.state::<FastSendService>().status()
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T, Error> + Send + 'static) -> Result<T, Error> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| Error::from(format!("Background task failed: {e}")))?
}
