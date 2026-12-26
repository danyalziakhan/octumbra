//! Shows what engine tweaks change. With `LARP_TWEAK_CHECK=<folder>`, the End key switches each
//! tweak that differs from the PS5 Pro level to that level and back, one at a time. The levels are
//! the player's, or those in `LARP_TWEAK_LEVELS`, such as `lighting_quality=high,fur_display_quality=high`.
//! It saves pictures and the frame rate and card memory of each step. Nothing is written to
//! `settings.ini`. Two pictures at the same level show how much the scene changes by itself.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use larp_game::settings::{When, console_levels};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_END};

use super::{Opt, Pick, QUEUED, state};

const PS5_PRO: usize = 2;
/// The picture settles in this time. A frame reset takes longer.
const SETTLE: Duration = Duration::from_secs(4);
const SETTLE_RESET: Duration = Duration::from_secs(8);
/// The frame rate is counted over this time.
const COUNT: Duration = Duration::from_secs(3);

struct Step {
    key: &'static str,
    /// Given back at the end.
    running: Pick,
    tried: Pick,
    console: Pick,
    names: [&'static str; 2],
    settle: Duration,
}

pub(super) fn start() {
    let Some(folder) = std::env::var_os("LARP_TWEAK_CHECK").filter(|v| !v.is_empty()).map(PathBuf::from) else { return };
    let run = move || loop {
        // SAFETY: reads the state of one key.
        if unsafe { GetAsyncKeyState(i32::from(VK_END)) } < 0 {
            if let Err(e) = check(&folder) {
                tracing::warn!(%e, folder = %folder.display(), "tweak check: stopped");
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if let Err(e) = std::thread::Builder::new().name("tweak check".into()).spawn(run) {
        tracing::warn!(%e, "tweak check: no thread");
    }
}

/// The tweaks to compare, and those that need a new start.
fn steps(opts: &[Opt], live: bool, levels: &str) -> (Vec<Step>, Vec<&'static str>) {
    let asked = |key| levels.split(',').filter_map(|pair| pair.split_once('=')).find(|(k, _)| k.trim() == key);
    let (mut steps, mut later) = (Vec::new(), Vec::new());
    for o in opts {
        let Some(level) = console_levels(o.def.key).map(|levels| levels[PS5_PRO]) else { continue };
        let console = o.def.choice_index(level);
        let tried = asked(o.def.key).map_or(o.running, |(_, level)| o.def.choice_index(level.trim()));
        if o.running.is_none() || o.env.is_some() || console.is_none() || tried.is_none() || tried == console {
            continue;
        }
        let settle = match o.when(live) {
            When::Now => SETTLE,
            When::Reset => SETTLE_RESET,
            When::Start(_) => {
                later.push(o.def.key);
                continue;
            }
        };
        let name = tried.map_or("", |i| o.def.choices[i].text);
        steps.push(Step { key: o.def.key, running: o.running, tried, console, names: [name, level], settle });
    }
    (steps, later)
}

fn check(folder: &Path) -> std::io::Result<()> {
    let levels = std::env::var("LARP_TWEAK_LEVELS").unwrap_or_default();
    let (steps, later) = match state().as_ref() {
        Some(s) => steps(&s.opts, s.live, &levels),
        None => return Ok(()),
    };
    std::fs::create_dir_all(folder)?;
    let mut table = std::fs::File::create(folder.join("steps.tsv"))?;
    writeln!(table, "tweak\tround\tlevel\tfps\tcard_mb\tpicture")?;
    tracing::info!(tweaks = steps.len(), need_a_start = ?later, "tweak check: started");
    for step in &steps {
        for (round, console) in [(1, false), (1, true), (2, false), (2, true)] {
            give(step.key, if console { step.console } else { step.tried });
            std::thread::sleep(step.settle);
            let level = step.names[usize::from(console)];
            let (frames, since) = (larp_gpu::playlog::frames(), Instant::now());
            std::thread::sleep(COUNT);
            let fps = (larp_gpu::playlog::frames() - frames) as f64 / since.elapsed().as_secs_f64();
            let name = format!("{}-{}{round}.png", step.key, if console { "console" } else { "tried" });
            let picture = match larp_gpu::capture::photo::capture_png() {
                Ok((_, png)) => {
                    std::fs::write(folder.join(&name), png)?;
                    name
                }
                Err(e) => format!("no picture: {e}"),
            };
            let card = larp_gpu::playlog::card_mb();
            writeln!(table, "{}\t{round}\t{level}\t{fps:.1}\t{card}\t{picture}", step.key)?;
            tracing::info!(tweak = step.key, level, round, fps, card_mb = card, "tweak check: step");
        }
        give(step.key, step.running);
        std::thread::sleep(step.settle);
    }
    tracing::info!("tweak check: finished, every tweak is back at the player's level");
    Ok(())
}

/// Hands a level to the title as the menu does, without saving it.
fn give(key: &str, pick: Pick) {
    if let Some(s) = state().as_mut()
        && let Some(o) = s.opts.iter_mut().find(|o| o.def.key == key)
    {
        o.queued = Some(pick);
        QUEUED.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tweaks_away_from_the_ps5_pro_level_are_compared() {
        let mut opts = crate::settings::options(Path::new(""), &super::super::file::File::parse(
            "lighting_quality = high\nparticle_quality = medium\nreflection_quality = medium\nframe_rate = 60\n",
        ));
        for o in &mut opts {
            o.env = None;
        }
        let (steps, later) = steps(&opts, true, "");
        assert_eq!(steps.iter().map(|s| (s.key, s.names)).collect::<Vec<_>>(), [("lighting_quality", ["high", "medium"])]);
        assert_eq!(later, ["reflection_quality"]);
    }

    #[test]
    fn asked_levels_are_tried_and_the_running_ones_given_back() {
        let mut opts = crate::settings::options(Path::new(""), &super::super::file::File::parse(
            "lighting_quality = medium\nparticle_quality = medium\nfur_display_quality = low\n",
        ));
        for o in &mut opts {
            o.env = None;
        }
        let (steps, _) = steps(&opts, true, "lighting_quality=high, particle_quality=nonsense,fur_display_quality=low");
        assert_eq!(steps.iter().map(|s| (s.key, s.names)).collect::<Vec<_>>(), [("lighting_quality", ["high", "medium"])]);
        assert_eq!(steps[0].running, steps[0].console);
    }
}
