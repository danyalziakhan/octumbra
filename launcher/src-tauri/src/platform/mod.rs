//! Compile-time host boundary. Keep IPC and title policy in shared code.
mod windows;
pub(crate) use windows::*;

use crate::config::Config;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Capabilities {
    required_checks: Vec<&'static str>,
    actions: Vec<&'static str>,
    runtime_dir: Option<PathBuf>,
    core: PathBuf,
    data_dir: PathBuf,
}
pub(crate) fn capabilities(c: &Config) -> Capabilities {
    Capabilities {
        required_checks: vec!["cpu", "gamefiles", "shaders", "shader-folder"],
        actions: vec!["play", "shaders", "profile", "benchmark"],
        runtime_dir: c.paths.larp_exe.parent().map(Path::to_owned),
        core: c.paths.larp_exe.clone(),
        data_dir: c.paths.data_dir.clone(),
    }
}
