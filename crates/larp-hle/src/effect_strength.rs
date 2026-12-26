//! Strengths of the title's screen effects, from 0% to 100%, live.
//!
//! Every frame the title fills one array of picture values (+0xab48d40), then lays its modifiers over
//! it (+0x494ca0). This moves the values of an effect toward the ones that do nothing right after that.
//! Indices are checked against the title's own table of names (+0x65d9a20).
//!
//! The darker vignette while aiming or driving fast is two such modifiers with a strength of their own.
//! Their two calls were found by Darner's vi_patch (GPL-3.0, TrustNo1), one of ZiZc3's VI-Patch effects.
//!
//! Image offsets are for title version 1.0.2.1.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use larp_game::settings::EffectStrength;

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const VALUES: usize = 0x0ab4_8d40;
const APPLY: usize = 0x0049_4ca0;
/// `push rsi ; sub rsp, 20h`.
const APPLY_ENTRY: [u8; 5] = [0x56, 0x48, 0x83, 0xec, 0x20];
/// Queues a modifier with a strength.
const QUEUE: usize = 0x052a_9890;
/// The calls of [`QUEUE`] for aiming and for moving fast.
const QUEUE_CALLS: [(usize, [u8; 5]); 2] = [
    (0x0049_6ada, [0xe8, 0xb1, 0x2d, 0xe1, 0x04]),
    (0x0049_6b8b, [0xe8, 0x00, 0x2d, 0xe1, 0x04]),
];

struct Group {
    effect: EffectStrength,
    first: usize,
    count: usize,
    neutral: f32,
}

const fn group(effect: EffectStrength, first: usize, last: usize, neutral: f32) -> Group {
    Group { effect, first, count: last - first + 1, neutral }
}

const GROUPS: [Group; 9] = [
    group(EffectStrength::Vignette, 741, 741, 0.0),
    // Gradient colors for top, middle and bottom, then their multipliers. The same follows for the sides.
    group(EffectStrength::DarkEdges, 687, 695, 1.0),
    group(EffectStrength::DarkEdges, 699, 704, 1.0),
    group(EffectStrength::DarkEdges, 706, 708, 0.0),
    group(EffectStrength::DarkEdges, 709, 717, 1.0),
    group(EffectStrength::DarkEdges, 721, 726, 1.0),
    group(EffectStrength::DarkEdges, 728, 730, 0.0),
    group(EffectStrength::HeatHaze, 1186, 1193, 0.0),
    group(EffectStrength::FilmGrain, 655, 655, 0.0),
];
/// Lens distortion and color fringes.
const LENS: Group = group(EffectStrength::LensEffects, 820, 823, 0.0);
const SLOTS: usize = 1 + 9 + 6 + 3 + 9 + 6 + 3 + 8 + 1 + 4;

const EFFECTS: usize = 6;
static STRENGTH: [AtomicU32; EFFECTS] = [const { AtomicU32::new(1.0f32.to_bits()) }; EFFECTS];
static VALUES_HOOKED: AtomicBool = AtomicBool::new(false);
static AIM_HOOKED: AtomicBool = AtomicBool::new(false);
static VALUES_AT: AtomicUsize = AtomicUsize::new(0);
static QUEUE_AT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
/// For each value the bits last written, and the title's own bits they replaced.
static WRITTEN: [(AtomicU32, AtomicU32); SLOTS] = [const { (AtomicU32::new(u32::MAX), AtomicU32::new(0)) }; SLOTS];

pub fn ask(effect: EffectStrength, percent: Option<f64>) {
    let strength = (percent.unwrap_or(100.0).clamp(0.0, 100.0) / 100.0) as f32;
    STRENGTH[effect as usize].store(strength.to_bits(), Ordering::Relaxed);
}

pub fn strength(effect: EffectStrength) -> f32 {
    f32::from_bits(STRENGTH[effect as usize].load(Ordering::Relaxed))
}

pub fn status(effect: EffectStrength) -> String {
    let hooked = if effect == EffectStrength::AimVignette { &AIM_HOOKED } else { &VALUES_HOOKED };
    if strength(effect) == 1.0 || hooked.load(Ordering::Relaxed) {
        String::new()
    } else {
        "Not available on this build. Your choice is saved.".into()
    }
}

fn toward(neutral: f32, value: f32, strength: f32) -> f32 {
    if strength == 1.0 { value } else { neutral + strength * (value - neutral) }
}

/// Scales every value once. A value that still holds what was written last time was not filled again,
/// so the title's own value is taken in its place.
fn scale(values: &mut [f32], written: &[(AtomicU32, AtomicU32)], strength: impl Fn(EffectStrength) -> f32) {
    let mut slots = written.iter();
    for g in GROUPS.iter().chain([&LENS]) {
        let s = strength(g.effect);
        for (value, (last, own)) in values[g.first..g.first + g.count].iter_mut().zip(&mut slots) {
            if value.to_bits() != last.load(Ordering::Relaxed) {
                own.store(value.to_bits(), Ordering::Relaxed);
            }
            let new = toward(g.neutral, f32::from_bits(own.load(Ordering::Relaxed)), s);
            last.store(new.to_bits(), Ordering::Relaxed);
            *value = new;
        }
    }
}

/// In place of +0x494ca0.
extern "system" fn apply() {
    // SAFETY: `detour` stored the original, with this signature, before the first call.
    let original: extern "system" fn() = unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
    original();
    let at = VALUES_AT.load(Ordering::Relaxed) as *mut f32;
    // SAFETY: the title's array of 1,408 floats. Only this update writes it, and its readers run after.
    let values = unsafe { std::slice::from_raw_parts_mut(at, 1408) };
    scale(values, &WRITTEN, strength);
}

/// In place of +0x52a9890 at the two calls of the aim and speed vignette.
extern "system" fn queue(modifier: *const u8, amount: f32, index: u32) -> usize {
    // SAFETY: set before the calls were patched. The arguments are the title's own.
    unsafe {
        let original: unsafe extern "system" fn(*const u8, f32, u32) -> usize =
            std::mem::transmute(QUEUE_AT.load(Ordering::Acquire));
        original(modifier, amount * strength(EffectStrength::AimVignette), index)
    }
}

/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(blake3_hex: &str, base: usize) {
    if blake3_hex != BUILD {
        tracing::warn!("effect strength: none for this build, the title's own look stays");
        return;
    }
    VALUES_AT.store(base + VALUES, Ordering::Release);
    QUEUE_AT.store(base + QUEUE, Ordering::Release);
    // SAFETY: as this function's contract. Whole instructions without a branch, compared before the write.
    match unsafe { larp_loader::detour(base + APPLY, &APPLY_ENTRY, &[], apply as *const () as usize, &ORIGINAL) } {
        Ok(()) => VALUES_HOOKED.store(true, Ordering::Release),
        Err(e) => tracing::warn!("effect strength: not placed: {e}"),
    }
    let mut placed = true;
    for (rva, call) in &QUEUE_CALLS {
        // SAFETY: as above. Each is a direct call of a function with `queue`'s signature.
        if let Err(e) = unsafe { larp_loader::call_site(base + rva, call, queue as *const () as usize) } {
            tracing::warn!("effect strength: aim and speed vignette not placed at title+{rva:#x}: {e}");
            placed = false;
        }
    }
    AIM_HOOKED.store(placed, Ordering::Release);
    tracing::info!(values = VALUES_HOOKED.load(Ordering::Relaxed), aim = placed, "effect strength: hooks placed");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots() -> Vec<(AtomicU32, AtomicU32)> {
        (0..SLOTS).map(|_| (AtomicU32::new(u32::MAX), AtomicU32::new(0))).collect()
    }

    fn values() -> Vec<f32> {
        (0..1408).map(|i| 0.37 + i as f32 * 0.013).collect()
    }

    #[test]
    fn every_value_has_a_slot_of_its_own() {
        let all: Vec<usize> = GROUPS.iter().chain([&LENS]).flat_map(|g| g.first..g.first + g.count).collect();
        assert_eq!(all.len(), SLOTS);
        assert!(all.iter().enumerate().all(|(n, i)| *i < 1407 && !all[..n].contains(i)));
    }

    #[test]
    fn full_strength_keeps_every_bit() {
        let mut v = values();
        scale(&mut v, &slots(), |_| 1.0);
        assert_eq!(v, values());
    }

    #[test]
    fn half_strength_is_half_way_and_touches_only_its_own_effect() {
        let mut v = values();
        scale(&mut v, &slots(), |e| if e == EffectStrength::DarkEdges { 0.5 } else { 1.0 });
        let title = values();
        assert_eq!(v[741], title[741]);
        assert_eq!(v[700], 1.0 + 0.5 * (title[700] - 1.0));
        assert_eq!(v[707], 0.5 * title[707]);
        assert_eq!((v[696], v[705], v[731]), (title[696], title[705], title[731]));
    }

    #[test]
    fn an_update_without_a_refill_neither_adds_up_nor_sticks() {
        let (mut v, slots) = (values(), slots());
        for _ in 0..5 {
            scale(&mut v, &slots, |_| 0.5);
        }
        assert_eq!(v[741], 0.5 * values()[741]);
        scale(&mut v, &slots, |_| 0.0);
        assert_eq!(v[741], 0.0);
        scale(&mut v, &slots, |_| 1.0);
        assert_eq!(v, values());
    }
}
