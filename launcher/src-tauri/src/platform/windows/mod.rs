pub(crate) mod lease;
pub(crate) mod instance;
mod desktop;
pub(crate) mod dll_search;
pub(crate) use desktop::{open, startup_error};
pub(crate) mod checks;
mod approval;
mod driver_cache;
mod dxr;
mod launch;
mod pagefile;
pub(crate) mod review;
pub(crate) use review::{apply as setup_apply, preview as setup_preview};
mod paths;
mod profile;
pub(crate) use launch::*;
pub(crate) use profile::*;
mod display;
mod hardware;
pub(crate) use display::{displays, primary_display};
pub(crate) use hardware::detect;
pub(crate) use paths::*;

use anyhow::Result;
use std::path::Path;
pub(crate) fn ready(_: &Path) -> Result<()> {
    Ok(())
}
