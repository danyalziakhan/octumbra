//! Strengths of the title's screen effects, from 0% to 100%, live.
//!
//! Every frame the title fills one array of picture values (+0xab48d40), then lays its modifiers over
//! it (+0x494ca0). This moves the values of an effect toward the ones that do nothing right after that.
//! Indices are checked against the title's own table of names (+0x65d9a20).
//!
//! The darker vignette while aiming or driving fast is two such modifiers with a strength of their own.
//! Their part of the vignette is followed through the blending, so that the strength of the vignette leaves it alone.
//! Their two calls were found by Darner's vi_patch (GPL-3.0, TrustNo1), one of ZiZc3's VI-Patch effects.
//!
//! Image offsets are for title version 1.0.2.1.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering};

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

/// Blends a modifier's list into the values: `value * (1 - amount) + target * amount` for the vignette (kind 2 at +0x65d9a20).
const BLEND: usize = 0x052a_9c70;
const BLEND_CALLS: [(usize, [u8; 5]); 2] = [
    (0x052a_9b7b, [0xe8, 0xf0, 0x00, 0x00, 0x00]),
    (0x052a_9f19, [0xe8, 0x52, 0xfd, 0xff, 0xff]),
];
const VIGNETTE: usize = 741;

/// Blends one smaller bloom picture into the next larger one. The last two of its seven calls make the two largest.
/// The final picture and a screen blur read the largest. The blur also reads the third, so the five before stay.
const BLOOM_UP: usize = 0x028e_3ee0;
const BLOOM_CALL: (usize, [u8; 5]) = (0x028e_3e80, [0xe8, 0x5b, 0x00, 0x00, 0x00]);
const BLOOM_JUMP: (usize, [u8; 5]) = (0x028e_3ecf, [0xe9, 0x0c, 0x00, 0x00, 0x00]);
/// Whether that blur runs in this frame. Asked by the title behind the bloom (+0x17bf8ba).
const BLUR_RUNS: usize = 0x0080_8b50;
/// Gives a pass a picture to read. This call hands the largest bloom picture to the final one.
const BIND: usize = 0x006f_e1a0;
const BIND_BLOOM: (usize, [u8; 5]) = (0x017c_0809, [0xe8, 0x92, 0xd9, 0xf3, 0xfe]);
/// The title's 1x1 picture for whatever has none, also for lens flares that are off.
const NO_PICTURE: usize = 0x0a95_8670;
/// Set to 1 once the lens flares are set up. At 0 the title skips their passes (+0x28f6994) and binds a default picture (+0x17bfe93).
const FLARES_READY: usize = 0x07b9_4590;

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
const LENS: Group = group(EffectStrength::LensDistortion, 820, 823, 0.0);
/// `postfx_intensity_bloom` and `postfx_lens_flares_intensity`. +0x162f070 and +0x16303b1 hand them to the shaders in each frame.
const BLOOM: Group = group(EffectStrength::Bloom, 648, 648, 0.0);
const FLARES: Group = group(EffectStrength::LensFlares, 828, 828, 0.0);
const SLOTS: usize = 1 + 9 + 6 + 3 + 9 + 6 + 3 + 8 + 1 + 4 + 1 + 1;

const EFFECTS: usize = 8;
static STRENGTH: [AtomicU32; EFFECTS] = [const { AtomicU32::new(1.0f32.to_bits()) }; EFFECTS];
static VALUES_HOOKED: AtomicBool = AtomicBool::new(false);
static AIM_HOOKED: AtomicBool = AtomicBool::new(false);
/// What the motion blur is made of: the switch as a byte, then as `f32` the limit, the scale and a factor of the title's
/// own data. +0x88dca0 and +0xa5ccc0 read them for each frame.
const BLUR_SWITCH: usize = 0x092c_766c;
const BLUR_PARTS: [usize; 3] = [0x092c_76bc, 0x092c_7674, 0x092c_76b0];
/// Three values that shape its strength. The last is `postfx_motionblur_strength_scale`.
const BLUR_VALUES: [usize; 3] = [657, 658, 659];
/// The strength of the frame at hand, in the block that the index picks.
const FRAME_INDEX: usize = 0x0a21_0d14;
const FRAME_BLOCKS: usize = 0x0918_8cd0;
const FRAME_BLOCK_LEN: usize = 0x1_1e50;
const BLUR_STRENGTH: usize = 0x26c;
/// Lines about the motion blur in one run, as scenes change its values too.
const BLUR_LINES: usize = 100;

static VALUES_AT: AtomicUsize = AtomicUsize::new(0);
static QUEUE_AT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static BLEND_AT: AtomicUsize = AtomicUsize::new(0);
static BLOOM_UP_AT: AtomicUsize = AtomicUsize::new(0);
static BLUR_RUNS_AT: AtomicUsize = AtomicUsize::new(0);
static BIND_AT: AtomicUsize = AtomicUsize::new(0);
static NO_PICTURE_AT: AtomicUsize = AtomicUsize::new(0);
/// Whether this frame leaves out the two largest bloom pictures. One thread records them and the final picture.
static BLOOM_LEFT_OUT: AtomicBool = AtomicBool::new(false);
static FLARES_AT: AtomicUsize = AtomicUsize::new(0);
/// Whether [`FLARES_READY`] is 0 because of us.
static FLARES_HELD: AtomicBool = AtomicBool::new(false);
/// The lists of the aim and speed modifiers queued in this update.
static AIM_LISTS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// What they add to the vignette, as bits.
static AIM_PART: AtomicU32 = AtomicU32::new(0);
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
fn scale(values: &mut [f32], written: &[(AtomicU32, AtomicU32)], aim: f32, strength: impl Fn(EffectStrength) -> f32) {
    let mut slots = written.iter();
    for g in GROUPS.iter().chain([&LENS, &BLOOM, &FLARES]) {
        let s = strength(g.effect);
        for (value, (last, own)) in values[g.first..g.first + g.count].iter_mut().zip(&mut slots) {
            if value.to_bits() != last.load(Ordering::Relaxed) {
                own.store(value.to_bits(), Ordering::Relaxed);
            }
            let title = f32::from_bits(own.load(Ordering::Relaxed));
            let neutral = if g.effect == EffectStrength::Vignette { aim.min(title).max(0.0) } else { g.neutral };
            let new = toward(neutral, title, s);
            last.store(new.to_bits(), Ordering::Relaxed);
            *value = new;
        }
    }
}

/// The aim and speed part of the vignette after one more blend, which took it from `before` to `after`.
fn aim_part(part: f32, before: f32, after: f32, amount: f32, aim: bool) -> f32 {
    let kept = 1.0 - amount;
    if aim {
        part * kept + (after - before * kept)
    } else if before != after {
        part * kept
    } else {
        part
    }
}

/// In place of +0x52a9c70 at its two calls in the update.
extern "system" fn blend(count: i32, list: *const u8, amount: f32) {
    let at = (VALUES_AT.load(Ordering::Relaxed) as *const f32).wrapping_add(VIGNETTE);
    // SAFETY: set before the calls were patched. The arguments are the title's own, and `at` lies in its array.
    let (before, after) = unsafe {
        let original: unsafe extern "system" fn(i32, *const u8, f32) = std::mem::transmute(BLEND_AT.load(Ordering::Acquire));
        let before = at.read();
        original(count, list, amount);
        (before, at.read())
    };
    let aim = AIM_LISTS.iter().any(|l| l.load(Ordering::Relaxed) == list as usize);
    let part = f32::from_bits(AIM_PART.load(Ordering::Relaxed));
    AIM_PART.store(aim_part(part, before, after, amount, aim).to_bits(), Ordering::Relaxed);
}

/// In place of +0x28e3ee0 for the larger of the two bloom pictures left out, which decides for both.
extern "system" fn bloom_second(from: usize, to: usize, weight: f32) {
    // SAFETY: set before the calls were patched. It only reads three bytes of the title's.
    let blur_runs = || unsafe {
        let ask: unsafe extern "system" fn() -> bool = std::mem::transmute(BLUR_RUNS_AT.load(Ordering::Acquire));
        ask()
    };
    BLOOM_LEFT_OUT.store(strength(EffectStrength::Bloom) == 0.0 && !blur_runs(), Ordering::Relaxed);
    bloom_up(from, to, weight);
}

extern "system" fn bloom_up(from: usize, to: usize, weight: f32) {
    if BLOOM_LEFT_OUT.load(Ordering::Relaxed) {
        return;
    }
    // SAFETY: set before the calls were patched. The arguments are the title's own.
    unsafe {
        let original: unsafe extern "system" fn(usize, usize, f32) = std::mem::transmute(BLOOM_UP_AT.load(Ordering::Acquire));
        original(from, to, weight);
    }
}

/// In place of +0x6fe1a0 for the final picture. The bloom picture has a weight of 0 there, but 0 times an invalid
/// leftover value would still be black.
extern "system" fn bind_bloom(context: usize, slot: u32, picture: usize) {
    // SAFETY: set before the call was patched. The arguments are the title's own.
    unsafe {
        let none = (NO_PICTURE_AT.load(Ordering::Relaxed) as *const usize).read();
        let picture = if BLOOM_LEFT_OUT.load(Ordering::Relaxed) && none != 0 { none } else { picture };
        let original: unsafe extern "system" fn(usize, u32, usize) = std::mem::transmute(BIND_AT.load(Ordering::Acquire));
        original(context, slot, picture);
    }
}

/// Logs what the title makes its motion blur of, whenever that changed. Called once a second by the play log.
pub fn log_motion_blur() {
    static SAID: std::sync::Mutex<(usize, [u32; 7])> = std::sync::Mutex::new((0, [0; 7]));
    let Some(base) = VALUES_AT.load(Ordering::Acquire).checked_sub(VALUES).filter(|base| *base != 0) else { return };
    // SAFETY: aligned places in the title's data, which stays mapped. It may be writing them.
    let word = |rva: usize| unsafe { &*((base + rva) as *const AtomicU32) }.load(Ordering::Relaxed);
    let on = word(BLUR_SWITCH) & 0xff;
    let [limit, scale, factor] = BLUR_PARTS.map(word);
    let [a, b, c] = BLUR_VALUES.map(|i| word(VALUES + 4 * i));
    let now = [on, limit, scale, factor, a, b, c];
    let Ok(mut said) = SAID.lock() else { return };
    if said.1 == now || said.0 == BLUR_LINES {
        return;
    }
    *said = (said.0 + 1, now);
    let frame = word(FRAME_INDEX) as usize % 2;
    let strength = f32::from_bits(word(FRAME_BLOCKS + frame * FRAME_BLOCK_LEN + BLUR_STRENGTH));
    let [limit, scale, factor, a, b, c] = [limit, scale, factor, a, b, c].map(f32::from_bits);
    tracing::info!(on = on == 1, limit, scale, factor, values = ?[a, b, c], strength, "play log: motion blur");
}

/// Holds the title's own switch at 0 while the lens flares are off. A 0 that is not ours stays.
fn hold_flares(ready: &AtomicU8, held: &AtomicBool, off: bool) {
    if off {
        if ready.load(Ordering::Relaxed) == 1 {
            ready.store(0, Ordering::Relaxed);
            held.store(true, Ordering::Relaxed);
        }
    } else if held.load(Ordering::Relaxed) {
        held.store(false, Ordering::Relaxed);
        ready.store(1, Ordering::Relaxed);
    }
}

/// In place of +0x494ca0.
extern "system" fn apply() {
    // SAFETY: `detour` stored the original, with this signature, before the first call.
    let original: extern "system" fn() = unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
    AIM_PART.store(0, Ordering::Relaxed);
    original();
    AIM_LISTS.iter().for_each(|l| l.store(0, Ordering::Relaxed));
    let at = VALUES_AT.load(Ordering::Relaxed) as *mut f32;
    // SAFETY: the title's array of 1,408 floats. Only this update writes it, and its readers run after.
    let values = unsafe { std::slice::from_raw_parts_mut(at, 1408) };
    scale(values, &WRITTEN, f32::from_bits(AIM_PART.load(Ordering::Relaxed)), strength);
    // SAFETY: a byte of the title's data. Its set-up writes it once, and the recorder only reads it.
    let ready = unsafe { AtomicU8::from_ptr(FLARES_AT.load(Ordering::Relaxed) as *mut u8) };
    hold_flares(ready, &FLARES_HELD, strength(EffectStrength::LensFlares) == 0.0);
}

/// In place of +0x52a9890 at the two calls of the aim and speed vignette.
extern "system" fn queue(modifier: *const u8, amount: f32, index: u32) -> usize {
    // SAFETY: set before the calls were patched. The arguments are the title's own.
    unsafe {
        let original: unsafe extern "system" fn(*const u8, f32, u32) -> usize =
            std::mem::transmute(QUEUE_AT.load(Ordering::Acquire));
        let list = modifier.add(8).cast::<usize>().read();
        if let Some(free) = AIM_LISTS.iter().find(|l| [0, list].contains(&l.load(Ordering::Relaxed))) {
            free.store(list, Ordering::Relaxed);
        }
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
    BLEND_AT.store(base + BLEND, Ordering::Release);
    BLOOM_UP_AT.store(base + BLOOM_UP, Ordering::Release);
    BLUR_RUNS_AT.store(base + BLUR_RUNS, Ordering::Release);
    BIND_AT.store(base + BIND, Ordering::Release);
    NO_PICTURE_AT.store(base + NO_PICTURE, Ordering::Release);
    FLARES_AT.store(base + FLARES_READY, Ordering::Release);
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
    for (rva, call) in &BLEND_CALLS {
        // SAFETY: as above, with `blend`'s signature.
        if let Err(e) = unsafe { larp_loader::call_site(base + rva, call, blend as *const () as usize) } {
            tracing::warn!("effect strength: the vignette also scales aim and speed, title+{rva:#x}: {e}");
        }
    }
    // SAFETY: as above, with the signatures of `bind_bloom`, `bloom_up` and `bloom_second`. The jump is the last
    // instruction of its function. The call that decides comes last, so nothing is left out before all are in place.
    let bloom = unsafe {
        larp_loader::call_site(base + BIND_BLOOM.0, &BIND_BLOOM.1, bind_bloom as *const () as usize)
            .and_then(|()| larp_loader::replace(base + BLOOM_JUMP.0, &BLOOM_JUMP.1, bloom_up as *const () as usize))
            .and_then(|()| larp_loader::call_site(base + BLOOM_CALL.0, &BLOOM_CALL.1, bloom_second as *const () as usize))
    };
    if let Err(e) = bloom {
        tracing::warn!("effect strength: bloom at 0% still costs its passes: {e}");
    }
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
        let all: Vec<usize> = GROUPS.iter().chain([&LENS, &BLOOM, &FLARES]).flat_map(|g| g.first..g.first + g.count).collect();
        assert_eq!(all.len(), SLOTS);
        assert!(all.iter().enumerate().all(|(n, i)| *i < 1407 && !all[..n].contains(i)));
    }

    #[test]
    fn full_strength_keeps_every_bit() {
        let mut v = values();
        scale(&mut v, &slots(), 0.0, |_| 1.0);
        assert_eq!(v, values());
    }

    #[test]
    fn half_strength_is_half_way_and_touches_only_its_own_effect() {
        let mut v = values();
        scale(&mut v, &slots(), 0.0, |e| if e == EffectStrength::DarkEdges { 0.5 } else { 1.0 });
        let title = values();
        assert_eq!(v[741], title[741]);
        assert_eq!(v[700], 1.0 + 0.5 * (title[700] - 1.0));
        assert_eq!(v[707], 0.5 * title[707]);
        assert_eq!((v[696], v[705], v[731]), (title[696], title[705], title[731]));
    }

    #[test]
    fn bloom_and_lens_flares_go_to_zero_apart() {
        for (effect, at, other) in [(EffectStrength::Bloom, 648, 828), (EffectStrength::LensFlares, 828, 648)] {
            let mut v = values();
            scale(&mut v, &slots(), 0.0, |e| if e == effect { 0.0 } else { 1.0 });
            assert_eq!((v[at], v[other]), (0.0, values()[other]));
            assert_eq!(v.iter().zip(values()).filter(|(a, b)| **a != *b).count(), 1);
        }
    }

    #[test]
    fn the_vignette_leaves_the_aim_and_speed_part_alone() {
        // A scene, then aiming at 60%, then another modifier over both.
        let step = |v: f32, target: f32, amount: f32| v * (1.0 - amount) + target * amount;
        let (scene, aimed) = (0.3, step(0.3, 0.6, 0.6));
        let last = step(aimed, 0.2, 0.25);
        let part = aim_part(aim_part(0.0, scene, aimed, 0.6, true), aimed, last, 0.25, false);
        assert!((part - 0.6 * 0.6 * 0.75).abs() < 1e-6);
        for (strength, expected) in [(0.0, part), (0.5, part + 0.5 * (last - part)), (1.0, last)] {
            let mut v = values();
            v[VIGNETTE] = last;
            scale(&mut v, &slots(), part, |e| if e == EffectStrength::Vignette { strength } else { 1.0 });
            assert!((v[VIGNETTE] - expected).abs() < 1e-6, "{strength}");
        }
    }

    #[test]
    fn flares_come_back_only_when_we_held_them() {
        let (ready, held) = (AtomicU8::new(0), AtomicBool::new(false));
        let now = |off| {
            hold_flares(&ready, &held, off);
            ready.load(Ordering::Relaxed)
        };
        assert_eq!([now(true), now(false)], [0, 0]);
        ready.store(1, Ordering::Relaxed);
        let now = |off| {
            hold_flares(&ready, &held, off);
            ready.load(Ordering::Relaxed)
        };
        assert_eq!([now(false), now(true), now(true), now(false)], [1, 0, 0, 1]);
    }

    #[test]
    fn an_update_without_a_refill_neither_adds_up_nor_sticks() {
        let (mut v, slots) = (values(), slots());
        for _ in 0..5 {
            scale(&mut v, &slots, 0.0, |_| 0.5);
        }
        assert_eq!(v[741], 0.5 * values()[741]);
        scale(&mut v, &slots, 0.0, |_| 0.0);
        assert_eq!(v[741], 0.0);
        scale(&mut v, &slots, 0.0, |_| 1.0);
        assert_eq!(v, values());
    }

    static BLENDS: std::sync::Mutex<Vec<(usize, usize, u32)>> = std::sync::Mutex::new(Vec::new());

    extern "system" fn note_blend(from: usize, to: usize, weight: f32) {
        BLENDS.lock().unwrap().push((from, to, weight.to_bits()));
    }

    static BLOCK: AtomicUsize = AtomicUsize::new(0);

    extern "system" fn settings_block() -> usize {
        BLOCK.load(Ordering::Relaxed)
    }

    extern "system" fn note_bind(context: usize, slot: u32, picture: usize) {
        BLENDS.lock().unwrap().push((context, picture, slot));
    }

    /// Runs the title's own queue, blending and bloom chain with the hooks in place.
    #[test]
    #[ignore = "needs the title's program in LARP_TEST_IMAGE"]
    fn the_title_blends_with_the_hooks_in_place() {
        let image = std::fs::read(std::env::var("LARP_TEST_IMAGE").unwrap()).unwrap();
        let prepared = larp_loader::prepare(&image).unwrap();
        let image = larp_loader::load(&prepared, &std::env::temp_dir().join("octumbra-title-test")).unwrap();
        let base = image.base();
        let mut queue_room = [0u64; 3 * 16];
        let phases = [0u32];
        // A modifier: its list with one target for the vignette, no children, full strength of its own.
        let modifier = |target: f32| {
            let list: &'static [u32; 3] = Box::leak(Box::new([VIGNETTE as u32, target.to_bits(), 0]));
            let mut m = Box::new([0u32; 32]);
            m[1] = 1;
            m[2..4].copy_from_slice(&[list.as_ptr() as usize as u32, (list.as_ptr() as usize >> 32) as u32]);
            m[0x54 / 4] = u32::MAX;
            m[0x58 / 4] = 1f32.to_bits();
            Box::leak(m).as_ptr().cast::<u8>()
        };
        let (weather, aiming, speed, later) = (modifier(0.9), modifier(0.6), modifier(1.0), modifier(0.2));
        // SAFETY: the title's program, mapped, and no thread of its runs. The addresses are its own.
        unsafe {
            install(prepared.original_hash.to_hex().as_str(), base);
            assert!(VALUES_HOOKED.load(Ordering::Relaxed) && AIM_HOOKED.load(Ordering::Relaxed));
            for (rva, _) in &BLEND_CALLS {
                let to = ((base + rva + 1) as *const i32).read_unaligned();
                assert_ne!((base + rva + 5).wrapping_add_signed(to as isize), base + BLEND);
            }
            ((base + 0x0ab7_ed20) as *mut usize).write(base + 0x065d_9a20);
            ((base + 0x0ab4_7eb8) as *mut usize).write(phases.as_ptr() as usize);
            ((base + 0x0ab4_7ec0) as *mut u16).write(1);
            ((base + 0x0ab4_7f60) as *mut usize).write(queue_room.as_mut_ptr() as usize);
            ((base + 0x0ab4_7f6a) as *mut u16).write(16);
            let push: extern "system" fn(*const u8, f32, u32) -> usize = std::mem::transmute(base + QUEUE);
            let update: extern "system" fn() = std::mem::transmute(base + APPLY);
            let value = (base + VALUES + 4 * VIGNETTE) as *mut f32;
            let ready = (base + FLARES_READY) as *mut u8;
            let run = |scene: f32, aim: f32, fast: f32| {
                value.write(scene);
                push(weather, 0.5, u32::MAX);
                queue(aiming, aim, u32::MAX);
                queue(speed, fast, u32::MAX);
                push(later, 0.25, u32::MAX);
                update();
                value.read()
            };
            let step = |v: f32, target: f32, amount: f32| v * (1.0 - amount) + target * amount;
            for (scene, aim, fast) in [(0.0, 0.0, 0.0), (0.3, 0.0, 0.0), (0.3, 1.0, 0.0), (0.0, 0.7, 0.4), (0.8, 0.2, 0.9)] {
                for vignette in [0.0, 37.0, 100.0] {
                    for own in [0.0, 50.0, 100.0] {
                        ask(EffectStrength::Vignette, Some(vignette));
                        ask(EffectStrength::AimVignette, Some(own));
                        let (a, f, s) = (aim * own as f32 / 100.0, fast * own as f32 / 100.0, vignette as f32 / 100.0);
                        // The scene is scaled, aim and speed are not.
                        let mut expected = step(scene * s, 0.9 * s, 0.5);
                        expected = step(step(expected, 0.6, a), 1.0, f);
                        expected = step(expected, 0.2 * s, 0.25);
                        let got = run(scene, aim, fast);
                        assert!((got - expected).abs() < 1e-5, "{scene} {aim} {fast} at {vignette} and {own}: {got} for {expected}");
                    }
                }
            }

            ready.write(1);
            for (percent, on) in [(100.0, 1), (0.0, 0), (0.0, 0), (1.0, 1)] {
                ask(EffectStrength::LensFlares, Some(percent));
                run(0.3, 0.0, 0.0);
                assert_eq!(ready.read(), on, "lens flares at {percent}%");
            }

            larp_loader::replace(base + BLOOM_UP, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x54], note_blend as *const () as usize).unwrap();
            (0..8).for_each(|i| ((base + 0x0765_a554 + 4 * i) as *mut f32).write(1.0 + i as f32));
            let pictures: [usize; 16] = std::array::from_fn(|i| 0x1000 * i);
            let chain: extern "system" fn(*const usize) = std::mem::transmute(base + 0x028e_3ca0);
            let blends = |percent| {
                ask(EffectStrength::Bloom, Some(percent));
                chain(pictures.as_ptr());
                std::mem::take(&mut *BLENDS.lock().unwrap())
            };
            let (full, off, back) = (blends(100.0), blends(0.0), blends(1.0));
            assert_eq!((full.len(), off.len()), (7, 5));
            assert_eq!(off, full[..5]);
            assert_eq!(full[5..].iter().map(|b| b.1).collect::<Vec<_>>(), [0x3000, 0x2000]);
            assert_eq!(back, full);

            // The final picture gets the title's empty one only where the two were left out.
            larp_loader::replace(base + BIND, &[0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x30], note_bind as *const () as usize).unwrap();
            ((base + NO_PICTURE) as *mut usize).write(0x77);
            let bound = |percent| {
                blends(percent);
                bind_bloom(1, 0x8c7d_cc95, 0x55);
                std::mem::take(&mut *BLENDS.lock().unwrap())
            };
            assert_eq!([bound(100.0), bound(0.0), bound(1.0)], [[(1, 0x55, 0x8c7d_cc95)], [(1, 0x77, 0x8c7d_cc95)], [(1, 0x55, 0x8c7d_cc95)]]);
            // While the screen blur runs, all seven stay.
            [0x07b9_5860, 0x07b9_5861, 0x0765_9980].iter().for_each(|at| ((base + at) as *mut u8).write(1));
            assert_eq!(blends(0.0), full);
            assert_eq!(bound(0.0), [(1, 0x55, 0x8c7d_cc95)]);
            [0x07b9_5861usize].iter().for_each(|at| ((base + at) as *mut u8).write(0));
            assert_eq!(blends(0.0).len(), 5);

            // Motion blur, from the settings to the answer that leaves out its passes (+0x17bf272) and its part of the
            // final picture (+0x17bff8d). The block holds the switch, the limit and the scale.
            let mut block = [0u8; 0x200];
            let at = block.as_mut_ptr() as usize;
            BLOCK.store(at, Ordering::Relaxed);
            for rva in [0x0504_c1b0usize, 0x04ec_8b40, 0x0524_5a00] {
                let code = std::slice::from_raw_parts((base + rva) as *const u8, 5).to_vec();
                larp_loader::replace(base + rva, &code, settings_block as *const () as usize).unwrap();
            }
            ((base + 0x0a21_0d14) as *mut i32).write(0);
            ((base + 0x0918_8cd0 + 0x26c) as *mut f32).write(0.5);
            ((base + 0x092c_7697) as *mut u8).write(1);
            let take: extern "system" fn() = std::mem::transmute(base + 0x00ca_4290);
            let blurs: extern "system" fn() -> bool = std::mem::transmute(base + 0x0088_dc60);
            for (on, limit, expected) in [(1u8, 16f32, true), (0, 16.0, false), (1, 16.0, true), (1, 0.0, false), (0, 0.0, false)] {
                ((at + 0x11c) as *mut u8).write(on);
                ((at + 0x120) as *mut f32).write(limit);
                ((at + 0x124) as *mut f32).write(1.5);
                take();
                assert_eq!(blurs(), expected, "motion blur {on} with a limit of {limit}");
                log_motion_blur();
            }
            // The slider is a factor of the strength, so 0 leaves out the same with the switch on.
            ((at + 0x11c) as *mut u8).write(1);
            ((at + 0x120) as *mut f32).write(16.0);
            take();
            for (strength, expected) in [(0.5f32, true), (0.0, false)] {
                ((base + 0x0918_8cd0 + 0x26c) as *mut f32).write(strength);
                assert_eq!(blurs(), expected, "a strength of {strength}");
            }
        }
    }
}
