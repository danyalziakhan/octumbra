//! `LARP_` variables that the player adds in Settings → Advanced.
//!
//! After an idea in Vodka Continued (ClemEsBot1, abb7701c, GPL-3.0-or-later).

use std::ffi::OsString;

use anyhow::{Context, Result, ensure};
use serde::Serialize;

use crate::{config::LaunchOptions, process::is_managed_larp_env};

// SHADERS, RUNTIME_ONLY and RUNTIME_ONLY_PREFIXES, taken from the runtime's own lists by build.rs.
include!(concat!(env!("OUT_DIR"), "/variable_lists.rs"));

/// The launcher sets these for some choices only, so they are not managed.
const SET_FOR_SOME_CHOICES: [&str; 3] = ["LARP_DUALSENSE", "LARP_DS_SDL", "LARP_NO_MODS"];

/// The names in upper case with their values, or what is wrong with the first bad one.
pub(crate) fn parse(text: &str) -> Result<Vec<(String, String)>> {
    let mut variables: Vec<(String, String)> = Vec::new();
    for part in text.split(';').map(str::trim).filter(|part| !part.is_empty()) {
        let (name, value) = part
            .split_once('=')
            .with_context(|| format!("“{part}” needs a value, as in LARP_NAME=1."))?;
        let (name, value) = (name.trim().to_ascii_uppercase(), value.trim());
        ensure!(
            name.strip_prefix("LARP_").is_some_and(|rest| {
                !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            }),
            "“{name}” is not a name that begins with LARP_ and has only letters, digits and _."
        );
        ensure!(!value.is_empty(), "{name} has no value.");
        ensure!(!value.contains(char::is_control), "The value of {name} has a character that cannot be used.");
        ensure!(
            !value.to_ascii_uppercase().contains("LARP_"),
            "Put a semicolon between {name} and the next variable."
        );
        ensure!(
            !is_managed_larp_env(&name) && !SET_FOR_SOME_CHOICES.contains(&name.as_str()),
            "{name} cannot be set here, because the launcher sets it itself."
        );
        ensure!(variables.iter().all(|(other, _)| *other != name), "{name} is listed twice.");
        variables.push((name, value.to_owned()));
    }
    Ok(variables)
}

/// The value the player gives `name`: the one in the field, else the one set in Windows.
pub(crate) fn chosen(launch: &LaunchOptions, name: &str) -> Option<OsString> {
    let field = parse(&launch.extra_variables).unwrap_or_default();
    field
        .into_iter()
        .find_map(|(other, value)| (other == name).then(|| value.into()))
        .or_else(|| std::env::var_os(name))
}

/// Whether the runtime keeps a list of pipelines of its own for this variable, as `blob_env`
/// in larp-gpu decides it.
fn has_own_startup_list(name: &str, value: &str) -> bool {
    match name {
        "LARP_INLINE_COMPUTE_BIND" | "LARP_INLINE_COMPUTE_V2" | "LARP_INLINE_GRAPHICS_BIND" => value == "1",
        _ => !RUNTIME_ONLY.contains(&name) && !RUNTIME_ONLY_PREFIXES.iter().any(|prefix| name.starts_with(prefix)),
    }
}

#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Check {
    error: Option<String>,
    /// What the variables cost at the next start.
    note: Option<String>,
    /// Those that a shader preparation depends on.
    prepares: String,
}

#[tauri::command]
pub(crate) fn check_extra_variables(text: &str) -> Check {
    let variables = match parse(text) {
        Ok(variables) => variables,
        Err(error) => return Check { error: Some(error.to_string()), ..Check::default() },
    };
    let mut shaders = Vec::new();
    let mut lists = Vec::new();
    let mut prepares = Vec::new();
    for (name, value) in &variables {
        if SHADERS.contains(&name.as_str()) {
            shaders.push(name.as_str());
        } else if has_own_startup_list(name, value) {
            lists.push(name.as_str());
        } else {
            continue;
        }
        prepares.push(format!("{name}={value}"));
    }
    prepares.sort();
    let note = if !shaders.is_empty() {
        Some(format!("Prepares every shader again, which takes long: {}.", shaders.join(", ")))
    } else if !lists.is_empty() {
        Some(format!("The next start checks every pipeline once: {}.", lists.join(", ")))
    } else {
        None
    };
    Check { error: None, note, prepares: prepares.join(";") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_are_separated_by_semicolons_and_named_in_upper_case() {
        let read = |text| parse(text).unwrap();
        assert!(read("").is_empty() && read(" ; ").is_empty());
        let pair = |name: &str, value: &str| (name.to_owned(), value.to_owned());
        assert_eq!(
            read(r" LARP_CORES = free; larp_heap_direct=1;LARP_SDL_PATH=D:\My files\a,b=c;"),
            [pair("LARP_CORES", "free"), pair("LARP_HEAP_DIRECT", "1"), pair("LARP_SDL_PATH", r"D:\My files\a,b=c")]
        );
    }

    #[test]
    fn a_bad_entry_is_named_and_never_left_out() {
        for (text, part) in [
            ("LARP_CORES", "LARP_CORES"),
            ("LARP_CORES=", "no value"),
            ("LARP_=1", "LARP_"),
            ("PATH=C:", "PATH"),
            ("LARP_A B=1", "LARP_A B"),
            ("LARP_CORES=free, LARP_HEAP_DIRECT=1", "semicolon"),
            ("LARP_CORES=freeLARP_HEAP_DIRECT=1", "semicolon"),
            ("LARP_CORES=a\0b", "character"),
            ("LARP_CORES=free;larp_cores=all", "twice"),
            ("LARP_CORES=free;LARP_X", "LARP_X"),
        ] {
            let error = parse(text).unwrap_err().to_string();
            assert!(error.contains(part), "{text:?}: {error}");
            let check = check_extra_variables(text);
            assert_eq!((check.error, check.prepares), (Some(error), String::new()));
        }
    }

    #[test]
    fn what_the_launcher_sets_itself_is_refused() {
        for name in ["LARP_LOG", "larp_hdr", "LARP_FIRST_PERSON", "LARP_CACHE_DIR"].into_iter().chain(SET_FOR_SOME_CHOICES) {
            let error = parse(&format!("{name}=1")).unwrap_err().to_string();
            assert!(error.contains("the launcher sets it itself"), "{name}: {error}");
        }
    }

    #[test]
    fn the_cost_follows_the_lists_of_the_runtime() {
        // Nothing to prepare for what only acts while the game runs.
        for text in ["", "LARP_CORES=free", "LARP_LOG_HITCH_DETAIL=1;LARP_CARD_TIMES=1", "LARP_INLINE_COMPUTE_BIND=0"] {
            assert_eq!(check_extra_variables(text), Check::default(), "{text}");
        }
        // One of each list that counts for the translated shaders.
        for name in ["LARP_SHADER_OPT", "LARP_KILLS_GO_ON", "LARP_WARP"] {
            let checked = check_extra_variables(&format!("{name}=1;LARP_FUTURE_OVERRIDE=1"));
            let note = checked.note.unwrap();
            assert!(note.starts_with("Prepares every shader again") && note.contains(name), "{note}");
            assert_eq!(checked.prepares.split(';').count(), 2);
        }
        for text in ["LARP_FUTURE_OVERRIDE=1", "LARP_INLINE_GRAPHICS_BIND=1"] {
            let checked = check_extra_variables(text);
            assert!(checked.note.unwrap().starts_with("The next start checks every pipeline once"));
            assert_eq!(checked.prepares, text);
        }
        // The order in the field does not matter.
        assert_eq!(check_extra_variables("LARP_B=1;LARP_A=1").prepares, check_extra_variables("LARP_A=1;LARP_B=1").prepares);
    }
}
