//! Remembers which shader preparations are complete, so that a restarted launcher still knows.
//! The record lies in the cache folder and goes away with it.
use std::{fs, path::Path};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::{config::Config, settings::atomic_write, version::installed_build_id};

const FILE: &str = "prepared-shaders.json";

#[derive(Default, Deserialize, Serialize)]
struct Record {
    build: String,
    driver: String,
    /// Whether the cache held finished pipelines too. A fast preparation makes none.
    pipelines: bool,
    /// The launcher's own description of the settings of each complete preparation.
    inputs: Vec<String>,
}

fn filled(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|mut files| files.next().is_some())
}

fn read(cache: &Path, build: &str, driver: &str) -> Option<Record> {
    let record: Record = serde_json::from_slice(&fs::read(cache.join(FILE)).ok()?).ok()?;
    let complete = filled(&cache.join("shaders")) && (!record.pipelines || filled(&cache.join("pipelines/blobs")));
    (record.build == build && record.driver == driver && complete).then_some(record)
}

pub(crate) fn load(config: &Config, driver: &str) -> Vec<String> {
    installed_build_id(&config.paths.larp_exe)
        .and_then(|build| read(&config.paths.cache_dir, &build, driver))
        .map_or_else(Vec::new, |record| record.inputs)
}

pub(crate) fn save(config: &Config, driver: &str, inputs: String) -> Result<()> {
    let cache = &config.paths.cache_dir;
    let build = installed_build_id(&config.paths.larp_exe).context("The build ID could not be read")?;
    let mut record = read(cache, &build, driver).unwrap_or_default();
    record.pipelines = filled(&cache.join("pipelines/blobs"));
    if !record.inputs.contains(&inputs) {
        record.inputs.push(inputs);
    }
    (record.build, record.driver) = (build, driver.into());
    atomic_write(&cache.join(FILE), &serde_json::to_vec(&record)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_counts_only_for_its_build_driver_and_a_filled_cache() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = Config::default();
        config.paths.cache_dir = temp.path().join("cache");
        config.paths.larp_exe = temp.path().join("octumbra.exe");
        let exe = |id: &str| fs::write(&config.paths.larp_exe, format!("MZ\0OCTUMBRA-BUILD-ID:{id};")).unwrap();
        exe("000000000000-20260101000000");
        assert!(load(&config, "card 1").is_empty());
        for folder in ["shaders", "pipelines/blobs"] {
            fs::create_dir_all(config.paths.cache_dir.join(folder)).unwrap();
            fs::write(config.paths.cache_dir.join(folder).join("a"), "").unwrap();
        }
        save(&config, "card 1", "series-s".into()).unwrap();
        save(&config, "card 1", "series-x".into()).unwrap();
        assert_eq!(load(&config, "card 1"), ["series-s", "series-x"]);
        assert!(load(&config, "card 2").is_empty());
        exe("000000000000-20260202000000");
        assert!(load(&config, "card 1").is_empty());
        exe("000000000000-20260101000000");
        fs::remove_file(config.paths.cache_dir.join("pipelines/blobs/a")).unwrap();
        assert!(load(&config, "card 1").is_empty());
    }
}
