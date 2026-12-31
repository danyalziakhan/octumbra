use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
};

use anyhow::{Context, Result, ensure};
use serde::Serialize;

#[allow(dead_code)]
#[path = "../../../crates/larp-game/src/settings.rs"]
mod title;
pub use title::{MENU_KEYS, Page, SETTINGS};

pub type Values = BTreeMap<String, String>;
pub const DEFAULT: &str = "default";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Definition {
    key: &'static str,
    label: &'static str,
    description: &'static str,
    choices: Vec<&'static str>,
    /// The choice of a player who never chose one. None where it follows the card or another setting.
    start_choice: Option<&'static str>,
    default_detail: Option<&'static str>,
    advanced: bool,
    /// The levels of Series S, of Series X and PS5, and of PS5 Pro.
    console_levels: Option<[&'static str; 3]>,
    launch_only: bool,
}

pub fn definitions() -> Vec<Definition> {
    SETTINGS.iter()
        .map(|def| Definition {
            key: def.key,
            label: def.label,
            description: def.about,
            choices: def.choices.iter().map(|choice| choice.text).collect(),
            start_choice: def.start_choice(),
            default_detail: def.target.layer_default(),
            advanced: def.page == Page::Engine,
            console_levels: title::console_levels(def.key),
            launch_only: def.at_launch(),
        })
        .collect()
}

/// The engine tweaks of Series S or Series X.
pub fn engine_levels(console: &str) -> Values {
    let at = usize::from(console == "series-x");
    title::CONSOLE_LEVELS.iter().map(|(key, levels)| ((*key).into(), levels[at].into())).collect()
}

fn entry(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = line.split_once('=')?;
    Some((key.trim(), value.split([';', '#']).next()?.trim()))
}

fn parse_value(def: &title::Setting, value: &str) -> Option<&'static str> {
    if def.is_default_value(value) {
        return Some(DEFAULT);
    }
    def.choice_index(value).map(|i| def.choices[i].text)
}

pub(crate) fn parse(text: &str) -> Values {
    let mut values = Values::new();
    for (key, value) in text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(entry)
    {
        if let Some(def) = SETTINGS.iter().find(|def| !def.at_launch() && def.key == key)
            && let Some(value) = parse_value(def, value)
        {
            if value == DEFAULT {
                values.remove(key);
            } else {
                values.insert(key.into(), value.into());
            }
        }
    }
    if let Some((key, value)) = choice_of_old_key(text) {
        values.insert(key.into(), value.into());
    }
    values
}

/// What the file still asks for with a key of an earlier version.
fn choice_of_old_key(text: &str) -> Option<(&'static str, &'static str)> {
    title::choice_of_old_key(text.trim_start_matches('\u{feff}').lines().filter_map(entry))
}

pub fn read_optional(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error).with_context(|| format!("Reading {}", path.display())),
    }
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    persist_staged(stage_write(path, data)?, path, || Ok(()))
}

// Adapted from readmet3xt-lab/Beer-by-Foxhound 7cfbd14 (GPL-3.0-or-later).
// A scanner can briefly hold the destination open after a read. Keep the
// synced file and recheck any concurrent edits before each replacement.
pub(crate) fn persist_staged(
    file: tempfile::NamedTempFile,
    path: &Path,
    mut check: impl FnMut() -> Result<()>,
) -> Result<()> {
    retry_persist(
        file,
        path,
        |_| check(),
        |file| file.persist(path),
        std::thread::sleep,
    )
}

fn retry_persist(
    mut file: tempfile::NamedTempFile,
    path: &Path,
    mut check: impl FnMut(&mut tempfile::NamedTempFile) -> Result<()>,
    mut persist: impl FnMut(tempfile::NamedTempFile) -> Result<fs::File, tempfile::PersistError>,
    mut sleep: impl FnMut(std::time::Duration),
) -> Result<()> {
    let mut retries = 20;
    loop {
        check(&mut file)?;
        match persist(file) {
            Ok(_) => return Ok(()),
            Err(e) if e.error.kind() == std::io::ErrorKind::PermissionDenied && retries > 0 => {
                file = e.file;
                retries -= 1;
                sleep(std::time::Duration::from_millis(25));
            }
            Err(e) => return Err(e.error).with_context(|| format!("Replacing {}", path.display())),
        }
    }
}

pub fn stage_write(path: &Path, data: &[u8]) -> Result<tempfile::NamedTempFile> {
    use std::io::Write;
    let parent = path
        .parent()
        .context("Destination has no parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("Creating {}", parent.display()))?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    Ok(file)
}

pub fn path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("7952987A").join("settings.ini")
}

pub fn load(data_dir: &Path) -> Result<Values> {
    Ok(parse(&read_optional(&path(data_dir))?))
}

/// The engine tweaks of a player without a settings file. PS5 Pro is Series X with levels of its own.
pub fn first_levels(data_dir: &Path, console: &str) -> Result<Values> {
    if console != "series-x" || path(data_dir).try_exists()? {
        return Ok(Values::new());
    }
    Ok(title::CONSOLE_LEVELS.iter().map(|(key, levels)| ((*key).into(), levels[2].into())).collect())
}

pub(crate) use crate::budget::vram::VramObserved;

pub(crate) fn load_vram_observed(data_dir: &Path) -> Option<VramObserved> {
    use std::io::Read;
    const LIMIT: u64 = 64 * 1024;
    let file = path(data_dir).with_file_name("vram-observed.json");
    let meta = fs::symlink_metadata(&file).ok()?;
    if !meta.is_file() || meta.len() > LIMIT {
        return None;
    }
    let file = fs::File::open(file).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    let o: VramObserved =
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)).ok()?;
    (o.schema == 1
        && o.windows >= 3
        && o.median_budget_mb > 0
        && o.median_used_mb <= o.peak_used_mb
        && o.total_samples >= o.windows
        && o.over_target_samples <= o.total_samples
        && !o.gpu.trim().is_empty()
        && !o.driver_version.trim().is_empty())
    .then_some(o)
}

#[test]
fn last_run_requires_a_bounded_valid_session() {
    let dir = tempfile::tempdir().unwrap();
    let file = path(dir.path()).with_file_name("vram-observed.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut record = serde_json::to_value(crate::budget::vram::Settings::default()).unwrap();
    record.as_object_mut().unwrap().extend(
        serde_json::json!({
            "schema": 1, "windows": 3, "gpu": "RTX 3070", "driverVersion": "1.2.3.4",
            "peakUsedMb": 6700, "medianUsedMb": 6400, "medianBudgetMb": 6900,
            "maxPressureLevel": 1, "overTargetSamples": 0, "totalSamples": 900
        })
        .as_object()
        .unwrap()
        .clone(),
    );
    fs::write(&file, format!("\u{feff}{record}")).unwrap();
    assert_eq!(
        load_vram_observed(dir.path()).unwrap().median_budget_mb,
        6900
    );
    for bad in [
        format!("{record}{}", " ".repeat(65536)),
        "{".into(),
        record.to_string().replace("\"windows\":3", "\"windows\":2"),
    ] {
        fs::write(&file, bad).unwrap();
        assert!(load_vram_observed(dir.path()).is_none());
    }
}

fn comment_only(line: &str) -> Option<String> {
    let (_, value) = line.split_once('=')?;
    let i = value.find([';', '#'])?;
    let leading = &line[..line.len() - line.trim_start().len()];
    Some(format!("{leading}{}", &value[i..]))
}

pub(crate) fn valid_choice(def: &title::Setting, value: &str) -> bool {
    (value == DEFAULT && def.page != Page::Engine) || def.choices.iter().any(|choice| choice.text == value)
}

/// Maps a choice that is no longer offered to the offered one that equals it.
pub(crate) fn current_choice(def: &title::Setting, value: String) -> String {
    if valid_choice(def, &value) || !matches!(value.as_str(), "0" | "1" | "2" | "3" | "low" | "medium" | "high" | "ultra" | "on" | "off") {
        return value;
    }
    def.choice_index(&value).map_or(value, |i| def.choices[i].text.to_owned())
}

/// Every line that is written holds the value in use, so a reset names the choice.
fn named(changes: &Values) -> Values {
    changes.iter().map(|(key, value)| {
        let start = (value == DEFAULT).then(|| SETTINGS.iter().find(|def| def.key == key)?.start_choice()).flatten();
        (key.clone(), start.map_or_else(|| value.clone(), str::to_owned))
    }).collect()
}

fn rewrite(text: &str, changes: &Values) -> Result<String> {
    let mut changes = named(changes);
    // The line of the old key goes with this write, and its choice stays.
    if let Some((key, value)) = choice_of_old_key(text) {
        changes.entry(key.into()).or_insert_with(|| value.into());
    }
    let changes = &changes;
    let defs: HashMap<_, _> = SETTINGS.iter().map(|def| (def.key, def)).collect();
    for (key, value) in changes {
        let def = defs
            .get(key.as_str())
            .with_context(|| format!("Unknown setting {key}"))?;
        ensure!(!def.at_launch(), "{key} is a launch setting");
        ensure!(valid_choice(def, value), "Invalid value for {}", def.label);
    }

    if changes.contains_key("menu_key") || changes.contains_key("panel_key") {
        let mut values = parse(text);
        values.extend(changes.clone());
        if let Some(menu) = values.get("menu_key").filter(|v| v.as_str() != DEFAULT) {
            ensure!(values.get("panel_key") != Some(menu), "That key is already in use.");
        }
    }
    let source = text.trim_start_matches('\u{feff}');
    let bom = &text[..text.len() - source.len()];
    let newline = if source.contains("\r\n") || source.is_empty() {
        "\r\n"
    } else {
        "\n"
    };
    let lines: Vec<_> = source.lines().collect();
    let last: HashMap<_, _> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| entry(line).map(|(key, _)| (key, i)))
        .collect();
    let mut explicit_defaults = HashSet::new();
    for (key, value) in lines.iter().filter_map(|line| entry(line)) {
        if let Some(def) = defs.get(key)
            && let Some(value) = parse_value(def, value)
        {
            if value == DEFAULT {
                explicit_defaults.insert(key);
            } else {
                explicit_defaults.remove(key);
            }
        }
    }
    let mut written = HashSet::new();
    let mut out = Vec::with_capacity(lines.len() + changes.len());
    for (i, line) in lines.into_iter().enumerate() {
        let Some((key, value)) = entry(line) else {
            out.push(line.to_owned());
            continue;
        };
        let Some(def) = defs.get(key) else {
            if MENU_KEYS.contains(&key) {
                out.push(line.to_owned());
            }
            continue;
        };

        if let Some(new) = changes.get(key) {
            if new != DEFAULT && last.get(key) == Some(&i) {
                let (prefix, value) = line.split_once('=').unwrap();
                let after_indent = value.trim_start();
                let whitespace = &value[..value.len() - after_indent.len()];
                let suffix = after_indent.find([';', '#']).map_or("", |pos| {
                    let start = after_indent[..pos].trim_end().len();
                    &after_indent[start..]
                });
                let suffix = if suffix.starts_with([';', '#']) {
                    format!(" {suffix}")
                } else {
                    suffix.to_owned()
                };
                out.push(format!("{prefix}={whitespace}{new}{suffix}"));
                written.insert(key);
            } else if let Some(comment) = comment_only(line) {
                out.push(comment);
            }
        } else if def.at_launch()
            || explicit_defaults.contains(key)
            || def.is_default_value(value)
            || value.eq_ignore_ascii_case(DEFAULT)
        {
            if let Some(comment) = comment_only(line) {
                out.push(comment);
            }
        } else {
            out.push(line.to_owned());
        }
    }

    for (page, section) in [(Page::Picture, "picture"), (Page::Controller, "controller"), (Page::Engine, "engine")] {
        let additions: Vec<_> = SETTINGS.iter()
            .filter_map(|def| {
                let value = changes.get(def.key)?;
                (def.page == page && value != DEFAULT && !written.contains(def.key))
                    .then(|| format!("{} = {value}", def.key))
            })
            .collect();
        if additions.is_empty() {
            continue;
        }
        let header = format!("[{section}]");
        if let Some(start) = out
            .iter()
            .rposition(|line| line.trim().eq_ignore_ascii_case(&header))
        {
            let end = out[start + 1..]
                .iter()
                .position(|line| line.trim_start().starts_with('['))
                .map_or(out.len(), |next| start + 1 + next);
            let after = (start + 1..end)
                .rev()
                .find(|i| entry(&out[*i]).is_some())
                .unwrap_or(start);
            out.splice(after + 1..after + 1, additions);
        } else {
            if out.last().is_some_and(|line| !line.is_empty()) {
                out.push(String::new());
            }
            out.push(header);
            out.extend(additions);
        }
    }

    if out.is_empty() {
        return Ok(bom.to_owned());
    }
    Ok(format!("{bom}{}{newline}", out.join(newline)))
}

/// A manually supplied mode, including explicit default, wins over the old switch.
pub(crate) fn migrate_overlay(data_dir: &Path) -> Result<()> {
    let path = path(data_dir);
    let before = read_optional(&path)?;
    if before.trim_start_matches('\u{feff}').lines().filter_map(entry).any(|(k, _)| k == "perf_overlay") {
        return Ok(());
    }
    let after = rewrite(&before, &Values::from([("perf_overlay".into(), "full".into())]))?;
    persist_staged(stage_write(&path, after.as_bytes())?, &path, || {
        ensure!(read_optional(&path)? == before, "Settings changed during migration");
        Ok(())
    })
}

pub fn save(data_dir: &Path, changes: &Values) -> Result<Values> {
    let path = path(data_dir);
    save_with(&path, changes, |file| file.persist(&path))
}

fn save_with(
    path: &Path,
    changes: &Values,
    persist: impl FnMut(tempfile::NamedTempFile) -> Result<fs::File, tempfile::PersistError>,
) -> Result<Values> {
    let mut before = read_optional(path)?;
    let mut after = rewrite(&before, changes)?;
    if before != after || !path.try_exists()? {
        let mut merges = 0;
        retry_persist(
            stage_write(path, after.as_bytes())?,
            path,
            |staged| loop {
                // F10 writes outside the launcher's lock. Recheck after each
                // sync and sharing violation, including a sync after a merge.
                let latest = read_optional(path)?;
                if latest == before {
                    return Ok(());
                }
                ensure!(merges < 4, "Settings keep changing. Please retry the save.");
                merges += 1;
                before = latest;
                after = rewrite(&before, changes)?;
                *staged = stage_write(path, after.as_bytes())?;
            },
            persist,
            std::thread::sleep,
        )?;
    }
    Ok(parse(&after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_without_a_settings_file_starts_with_the_levels_of_ps5_pro() {
        let temp = tempfile::tempdir().unwrap();
        let first = first_levels(temp.path(), "series-x").unwrap();
        assert_eq!(first.len(), title::CONSOLE_LEVELS.len());
        assert_eq!(first["rt_local_shadows"], "medium");
        assert!(first_levels(temp.path(), "series-s").unwrap().is_empty());
        save(temp.path(), &Values::from([("frame_rate".into(), "40".into())])).unwrap();
        assert!(first_levels(temp.path(), "series-x").unwrap().is_empty());
    }

    #[test]
    fn reads_and_rewrites_bom_prefixed_first_ini_key() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let original = "\u{feff}\u{feff}frame_rate = 30\n";
        atomic_write(&path(dir), original.as_bytes()).unwrap();
        assert_eq!(load(dir).unwrap()["frame_rate"], "30");
        let values = save(dir, &Values::from([("frame_rate".into(), "40".into())])).unwrap();
        assert_eq!(values["frame_rate"], "40");
        assert_eq!(fs::read_to_string(path(dir)).unwrap(), original.replace("30", "40"));
    }

    #[test]
    fn persist_retries_only_permission_denied_and_keeps_the_staged_file() {
        use std::io::ErrorKind;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.ini");
        for (kind, failures, retries) in [
            (ErrorKind::PermissionDenied, 20, 20),
            (ErrorKind::PermissionDenied, 21, 20),
            (ErrorKind::InvalidInput, 1, 0),
        ] {
            let (mut checks, mut attempts, mut waits) = (0, 0, 0);
            let result = retry_persist(
                stage_write(&path, b"saved").unwrap(),
                &path,
                |_| {
                    checks += 1;
                    Ok(())
                },
                |file| {
                    attempts += 1;
                    if attempts <= failures {
                        Err(tempfile::PersistError { file, error: kind.into() })
                    } else {
                        file.persist(&path)
                    }
                },
                |delay| {
                    assert_eq!(delay, std::time::Duration::from_millis(25));
                    waits += 1;
                },
            );
            assert_eq!((checks, attempts, waits), (retries + 1, retries + 1, retries));
            if failures == retries {
                result.unwrap();
                assert_eq!(fs::read(&path).unwrap(), b"saved");
            } else {
                assert_eq!(result.unwrap_err().downcast::<std::io::Error>().unwrap().kind(), kind);
            }
        }
    }

    #[test]
    fn concurrent_edit_stops_a_pending_persist_retry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bindings.ini");
        fs::write(&path, b"original").unwrap();
        let result = retry_persist(
            stage_write(&path, b"staged").unwrap(),
            &path,
            |_| {
                ensure!(fs::read(&path)? == b"original", "bindings-changed");
                Ok(())
            },
            |file| Err(tempfile::PersistError { file, error: std::io::ErrorKind::PermissionDenied.into() }),
            |_| fs::write(&path, b"edited").unwrap(),
        );
        assert_eq!(result.unwrap_err().to_string(), "bindings-changed");
        assert_eq!(fs::read(&path).unwrap(), b"edited");
    }

    #[test]
    fn save_merges_an_f10_edit_during_a_replacement_retry() {
        let dir = tempfile::tempdir().unwrap();
        let path = path(dir.path());
        atomic_write(&path, b"frame_rate = 30\ndepth_of_field = on\n").unwrap();
        let changes = Values::from([("frame_rate".into(), "40".into())]);
        let mut attempts = 0;
        let saved = save_with(&path, &changes, |file| {
            attempts += 1;
            if attempts == 1 {
                fs::write(&path, "frame_rate = 30\ndepth_of_field = off ; F10\n").unwrap();
                return Err(tempfile::PersistError {
                    file,
                    error: std::io::ErrorKind::PermissionDenied.into(),
                });
            }
            file.persist(&path)
        })
        .unwrap();
        assert_eq!(attempts, 2);
        assert_eq!(saved["frame_rate"], "40");
        assert_eq!(saved["depth_of_field"], "off");
        assert_eq!(saved, load(dir.path()).unwrap());
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "frame_rate = 40\ndepth_of_field = off ; F10\n"
        );
    }

    #[test]
    fn shortcuts_refuse_both_collision_directions_and_an_empty_menu() {
        for (key, value, before) in [
            ("menu_key", "f1", "panel_key = F1"),
            ("panel_key", "f1", "menu_key = F1"),
            ("menu_key", "off", ""),
        ] {
            assert!(rewrite(before, &Values::from([(key.into(), value.into())])).is_err());
        }
        let values = Values::from([
            ("menu_key".into(), "f1".into()), ("panel_key".into(), "f2".into()),
            ("first_person_key".into(), "off".into()),
        ]);
        assert_eq!(parse(&rewrite("", &values).unwrap()), values);
    }

    #[test]
    fn panel_key_shares_the_runtime_choices_and_reserves_f10() {
        let def = definitions().into_iter().find(|d| d.key == "panel_key").unwrap();
        assert_eq!(def.default_detail, Some("f9"));
        assert!(!def.launch_only && !def.advanced);
        assert_eq!(def.choices.len(), 20);
        for choice in def.choices {
            let changes = Values::from([("panel_key".into(), choice.into())]);
            let saved = rewrite("", &changes).unwrap();
            assert!(saved.contains("[picture]"));
            assert_eq!(parse(&saved), changes);
        }
        assert_eq!(parse("panel_key = PgUp")["panel_key"], "pageup");
        assert_eq!(parse("panel_key = Disabled")["panel_key"], "off");
        for invalid in ["f10", "F10", "121"] {
            assert!(parse(&format!("panel_key = {invalid}")).is_empty());
            assert!(rewrite("", &Values::from([("panel_key".into(), invalid.into())])).is_err());
        }
    }

    #[test]
    fn first_person_fov_has_a_distinct_default_and_preserves_camera_mode() {
        let key = "first_person_fov";
        let def = definitions().into_iter().find(|d| d.key == key).unwrap();
        assert_eq!(def.choices, (70..=120).map(|v| v.to_string()).collect::<Vec<_>>());
        let change = |value: &str| Values::from([(key.into(), value.into())]);
        let text = "[picture]\nfirst_person = off\n";
        for value in ["70", "91", "120"] {
            let saved = rewrite(text, &change(value)).unwrap();
            assert_eq!(parse(&saved)[key], value);
            assert_eq!(parse(&saved)["first_person"], "off");
            assert!(!parse(&rewrite(&saved, &change("default")).unwrap()).contains_key(key));
        }
        for invalid in ["69", "121", "90.5", "NaN"] {
            assert!(rewrite(text, &change(invalid)).is_err());
        }
    }

    #[test]
    fn neural_tuning_choices_round_trip_without_changing_other_preferences() {
        let defs = definitions();
        let controls: Vec<_> = defs.iter().filter(|d| d.key.starts_with("neural_rendering_")).collect();
        assert_eq!(controls.len(), 9);
        let existing = "[picture]\nframe_rate = 120\n; keep\n";
        for def in controls {
            assert!(!def.advanced && !def.launch_only);
            let edit = |value: &str| Values::from([(def.key.into(), value.into())]);
            for choice in &def.choices {
                let saved = rewrite(existing, &edit(choice)).unwrap();
                assert_eq!(parse(&saved)[def.key], *choice);
                let reset = rewrite(&saved, &edit(DEFAULT)).unwrap();
                let start = SETTINGS.iter().find(|s| s.key == def.key).unwrap().start_choice();
                assert_eq!(parse(&reset).get(def.key).map(String::as_str), start);
                assert!(reset.contains("frame_rate = 120") && reset.contains("; keep"));
            }
            assert!(rewrite(existing, &edit("invalid")).is_err());
        }
    }

    #[test]
    fn levels_no_longer_offered_load_as_the_one_like_them() {
        let loaded = parse(
            "reflection_quality = ultra\nshadow_grass_shadows = high\nshadow_alpha_shadow_quality = ultra\n\
             directional_screen_space_shadow_quality = 2\ndecal_quality = medium\nshadow_soft_shadows = high\n",
        );
        for (key, value) in [
            ("reflection_quality", "medium"),
            ("shadow_grass_shadows", "medium"),
            ("shadow_alpha_shadow_quality", "ultra"),
            ("directional_screen_space_shadow_quality", "1"),
            ("decal_quality", "low"),
            ("shadow_soft_shadows", "high"),
        ] {
            assert_eq!(loaded[key], value, "{key}");
        }
        let def = SETTINGS.iter().find(|s| s.key == "reflection_quality").unwrap();
        assert_eq!(current_choice(def, "ultra".into()), "medium");
        assert_eq!(current_choice(def, "best".into()), "best");
    }

    #[test]
    fn frame_warp_and_neural_scale_round_trip_in_picture_settings() {
        let warp = "frame_warp";
        let scale = "neural_rendering_scale";
        let def = definitions().into_iter().find(|d| d.key == warp).unwrap();
        assert_eq!(def.default_detail, Some("off"));
        assert_eq!(def.choices, ["off", "on"]);
        assert_eq!(parse("neural_rendering_scale = 0.25")[scale], "25%");
        let changes = Values::from([(warp.into(), "on".into()), (scale.into(), "25%".into())]);
        let text = rewrite("", &changes).unwrap();
        assert!(text.starts_with("[picture]"));
        assert_eq!(parse(&text), changes);
        let text = text.replace("frame_warp = on", "frame_warp = on ; local experiment");
        let reset = Values::from([(warp.into(), "off".into()), (scale.into(), DEFAULT.into())]);
        let saved = rewrite(&text, &reset).unwrap();
        assert!(saved.contains("frame_warp = off ; local experiment"));
        assert_eq!(parse(&saved), Values::from([(warp.into(), "off".into()), (scale.into(), "100%".into())]));
        for (key, invalid) in [(warp, "boost"), (scale, "20%")] {
            assert!(rewrite("", &Values::from([(key.into(), invalid.into())])).is_err());
        }
    }

    #[test]
    fn controller_buttons_are_saved_in_their_own_section() {
        let key = "controller_remap_cross";
        let edge = "controller_edge_left_paddle";
        for name in [key, edge] {
            let def = definitions().into_iter().find(|d| d.key == name).unwrap();
            assert!(!def.advanced && !def.launch_only, "{name}");
        }
        let changes = Values::from([(key.into(), "triangle / Y".into()), (edge.into(), "cross".into())]);
        let text = rewrite("[picture]\nframe_rate = 120\n", &changes).unwrap();
        let (picture, controller) = text.split_once("[controller]").unwrap();
        assert!(picture.starts_with("[picture]\nframe_rate = 120\n") && !picture.contains("controller_"), "{text}");
        assert!(controller.contains("controller_remap_cross = triangle / Y") && controller.contains("controller_edge_left_paddle = cross"));
        assert_eq!(parse(&text)[key], "triangle / Y");
        let reset = rewrite(&text, &Values::from([(key.into(), DEFAULT.into())])).unwrap();
        assert!(!parse(&reset).contains_key(key) && parse(&reset)[edge] == "cross");
    }

    #[test]
    fn stick_response_round_trips_in_picture_and_resets_without_losing_comments() {
        let dir = tempfile::tempdir().unwrap();
        let file = path(dir.path());
        assert!(load(dir.path()).unwrap().is_empty());
        let original = concat!(
            "; keep this profile\r\n[picture]\r\n",
            "frame_rate = 60 # cap\r\n",
            "[other]\r\nmenu_scale = 80% ; note\r\n",
        );
        atomic_write(&file, original.as_bytes()).unwrap();
        let edits = Values::from([
            ("left_stick_sensitivity".into(), "25%".into()),
            ("left_stick_curve".into(), "quadratic".into()),
            ("right_stick_sensitivity".into(), "175%".into()),
            ("right_stick_curve".into(), "linear".into()),
        ]);
        let mut expected = edits.clone();
        expected.insert("frame_rate".into(), "60".into());
        assert_eq!(save(dir.path(), &edits).unwrap(), expected);
        assert_eq!(load(dir.path()).unwrap(), expected);
        let saved = fs::read_to_string(&file).unwrap();
        let (_, section) = saved.split_once("[picture]\r\n").unwrap();
        let (picture, _) = section.split_once("[other]").unwrap();
        for (key, value) in &edits {
            let entry = format!("{key} = {value}");
            assert!(picture.lines().any(|line| line == entry), "{entry}");
        }

        let reset = edits
            .keys()
            .map(|key| (key.clone(), DEFAULT.into()))
            .collect();
        let saved = save(dir.path(), &reset).unwrap();
        assert_eq!((saved["left_stick_sensitivity"].as_str(), saved["right_stick_curve"].as_str()), ("100%", "linear"));
        let text = fs::read_to_string(&file).unwrap();
        assert!(!text.contains(DEFAULT));
        assert!(text.contains("; keep this profile\r\n") && text.contains("frame_rate = 60 # cap") && text.contains("menu_scale = 80% ; note"));
    }

    #[test]
    fn stick_defaults_and_invalid_values_do_not_create_overrides() {
        let defs = definitions();
        for (key, default, invalid) in [
            ("left_stick_sensitivity", "100%", "30%"),
            ("left_stick_curve", "linear", "cubic"),
            ("right_stick_sensitivity", "100%", "201%"),
            ("right_stick_curve", "linear", "2"),
        ] {
            let def = defs.iter().find(|d| d.key == key).unwrap();
            assert_eq!(def.default_detail, Some(default), "{key}");
            assert!(!def.advanced && !def.launch_only, "{key}");
            let change = |value: &str| Values::from([(key.into(), value.into())]);
            let saved = rewrite("", &change(default)).unwrap();
            assert_eq!(parse(&saved), change(default));
            for value in [DEFAULT, invalid] {
                let text = format!("[picture]\n{key} = {value}\n");
                assert!(parse(&text).is_empty(), "{key} = {value}");
            }
            assert!(rewrite(&saved, &change(invalid)).is_err(), "{key}");
        }
    }

    #[test]
    fn upscaler_auto_is_unpinned_and_performance_remains_explicit() {
        let key = "upscaler_mode";
        assert!(definitions().iter().find(|d| d.key == key).unwrap().default_detail.is_none());
        let text = "upscaler = off\nupscaler_mode = performance\nupscaler_mode = Auto\n";
        assert!(!parse(text).contains_key(key));
        let explicit = rewrite(text, &Values::from([(key.into(), "performance".into())])).unwrap();
        assert_eq!(parse(&explicit)[key], "performance");
        let reset = rewrite(&explicit, &Values::from([(key.into(), DEFAULT.into())])).unwrap();
        assert!(!reset.contains(key));
        assert_eq!(parse(&reset)["upscaler"], "off");
    }

    #[test]
    fn upscaler_mode_native_loads_by_text_and_number() {
        for line in ["upscaler_mode = native\r\n", "upscaler_mode = 1.0\r\n"] {
            let temp = tempfile::tempdir().unwrap();
            let text = format!("[picture]\r\n{line}");
            atomic_write(&path(temp.path()), text.as_bytes()).unwrap();
            assert_eq!(load(temp.path()).unwrap()["upscaler_mode"], "native", "{line}");
        }
    }

    #[test]
    fn round_trip_preserves_comments_sections_and_f10_edits() {
        let temp = tempfile::tempdir().unwrap();
        let original = concat!(
            "\u{feff}; header\r\n[picture]\r\n",
            "frame_rate = 40 ; cap\r\n",
            "frame_rate = 60 # active\r\n",
            "resolution = 1280x720 ; launch only\r\n",
            "taa = default ; existing note\r\n",
            "upscaler_mode = 0.5\r\n",
            "menu_scale = 80%\r\n",
            "removed_key = setting\r\n",
            "[engine]\r\n",
            "mirror_quality = high\r\n",
        );
        atomic_write(&path(temp.path()), original.as_bytes()).unwrap();
        assert_eq!(load(temp.path()).unwrap()["upscaler_mode"], "performance");
        let edits = Values::from([
            ("frame_rate".into(), "30".into()),
            ("depth_of_field".into(), "off".into()),
            ("vehicle_hd_count".into(), "4".into()),
        ]);
        let loaded = save(temp.path(), &edits).unwrap();
        let updated = fs::read_to_string(path(temp.path())).unwrap();
        assert!(updated.starts_with("\u{feff}; header\r\n[picture]"));
        for comment in ["; cap", "# active", "; launch only", "; existing note"] {
            assert!(updated.contains(comment));
        }
        assert!(updated.contains("menu_scale = 80%"));
        assert!(!updated.contains("removed_key"));
        assert_eq!(loaded["mirror_quality"], "high");
        assert_eq!(loaded["frame_rate"], "30");
        assert_eq!(loaded, load(temp.path()).unwrap());
        assert!(!updated.contains("resolution ="));
        assert!(!updated.contains(" = default"));
        assert_eq!(rewrite(&updated, &edits).unwrap(), updated);
    }

    #[test]
    fn engine_tweaks_take_no_default() {
        let text = "[engine]\nmirror_quality = default\nbvh_quality = Default ; note\n";
        assert!(parse(text).is_empty());
        let edit = |value: &str| Values::from([("mirror_quality".into(), value.into())]);
        assert!(rewrite(text, &edit("default")).is_err());
        assert_eq!(rewrite(text, &edit("low")).unwrap(), "[engine]\nmirror_quality = low\n; note\n");
    }

    #[test]
    fn a_motion_blur_turned_off_by_the_old_switch_stays_off() {
        for (old, want) in [
            ("motion_blur = off\n", Some("0")),
            ("motion_blur = OFF ; no blur\n", Some("0")),
            ("motion_blur = 0\n", Some("0")),
            ("motion_blur = off\nmotion_blur_strength = 7\n", Some("0")),
            ("motion_blur_strength = 7\nmotion_blur = off\n", Some("0")),
            ("motion_blur = off\nmotion_blur = on\n", None),
            ("motion_blur = on\nmotion_blur_strength = 7\n", Some("7")),
            ("motion_blur = on\n", None),
            ("; motion_blur = off\n", None),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let dir = temp.path();
            let text = format!("[picture]\nhdr = off\n{old}");
            let put = || atomic_write(&path(dir), text.as_bytes()).unwrap();
            let shown = |values: &Values| values.get("motion_blur_strength").cloned();
            let want = want.map(str::to_owned);
            put();
            assert_eq!(shown(&load(dir).unwrap()), want, "{old:?}");
            // Another setting is saved: the old line goes, and its choice stays.
            let saved = save(dir, &Values::from([("hdr".into(), "on".into())])).unwrap();
            assert_eq!(shown(&saved), want, "{old:?}");
            assert_eq!(shown(&load(dir).unwrap()), want, "{old:?}");
            let file = fs::read_to_string(path(dir)).unwrap();
            assert!(!file.lines().filter_map(entry).any(|(key, _)| key == "motion_blur"), "{file}");
            // The strength chosen now, and a reset, count more than the old switch.
            for (choice, want) in [("5", "5"), (DEFAULT, "3")] {
                put();
                let saved = save(dir, &Values::from([("motion_blur_strength".into(), choice.into())])).unwrap();
                assert_eq!(shown(&saved).as_deref(), Some(want), "{old:?}");
            }
        }
    }

    #[test]
    fn removing_a_default_override_does_not_reactivate_a_duplicate() {
        let text = "taa = 1\ntaa = default\n";
        let cleaned = rewrite(text, &Values::new()).unwrap();
        assert!(parse(&cleaned).is_empty());
    }

    #[test]
    fn screen_effects_round_trip_through_settings_ini() {
        let temp = tempfile::tempdir().unwrap();
        let edits = Values::from([
            ("depth_of_field".into(), "off".into()),
            ("yellow_tint".into(), "37%".into()),
            ("vignette".into(), "0%".into()),
            ("aim_vignette".into(), "0%".into()),
            ("dark_edges".into(), "0%".into()),
            ("heat_haze".into(), "0%".into()),
        ]);
        let loaded = save(temp.path(), &edits).unwrap();
        assert_eq!(loaded, edits);
        let tint = definitions()
            .into_iter()
            .find(|d| d.key == "yellow_tint")
            .unwrap();
        assert_eq!(tint.default_detail, Some("100%"));
        assert_eq!(parse("[picture]\nyellow_tint = 37\n")["yellow_tint"], "37%");
        assert!(
            rewrite("", &Values::from([("yellow_tint".into(), "101%".into())])).is_err()
        );
        assert!(
            rewrite("", &Values::from([("resolution".into(), "1920x1080".into())])).is_err()
        );
    }
}
