//! RBX Tools' backend, free of any UI toolkit: Steam controls, the updater,
//! preferences and add-ons. The desktop shell drives it through [`app::AppService`]
//! and the add-on services.
//!
//! The executable doubles as two short-lived helpers, dispatched before any
//! window opens: the Steam login check and the update installer.

pub mod addons;
pub mod app;
mod busy_flag;
mod error;
mod json_file;
mod poll;
mod steam;
pub mod timings;
pub mod update;
mod win32;

pub use error::{Error, ErrorKind};

/// The Steam types the diagnostic examples drive directly.
#[doc(hidden)]
pub mod diagnostics {
    pub use crate::steam::{LoginChecker, LoginHelper, OfflineSwitch, SteamExecutable, SteamUi};
}

/// Runs a helper role if this process was started as one, returning its exit code.
pub fn run_helper_from_args() -> Option<i32> {
    steam::LoginHelper::run_from_args().or_else(update::UpdateHelper::run_from_args)
}
