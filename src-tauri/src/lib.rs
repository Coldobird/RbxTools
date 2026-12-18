//! RBX Tools' Tauri shell: the window, the commands the web interface calls,
//! and shutdown. All backend work lives in `rbx_core`.

mod addons;
mod app;

pub use app::run;
pub use rbx_core::{diagnostics, run_helper_from_args, Error};
