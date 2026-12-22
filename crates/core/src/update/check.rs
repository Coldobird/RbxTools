//! Asking GitHub whether a newer version is available.

use super::release::GitHubReleases;
use crate::Error;

/// The version of a newer stable release that is ready to install, if there is one.
pub fn check() -> Result<Option<String>, Error> {
    let download = GitHubReleases::new()?.newer_than(env!("CARGO_PKG_VERSION"))?;
    Ok(download.map(|download| download.version))
}
