//! Separates the nitro key from the horn key. The title has one control for both, `INPUT_VEH_HORN`:
//! pressed with the gas held in a car that has nitro it is nitro, else the horn. Nothing found reads
//! `INPUT_VEH_CAR_BOOST`. So this takes the place of one question in the title's vehicle input,
//! "does this car have nitro?" (`INSTALLED`, asked at `SITE`). After "no" the control is only the horn,
//! and the title leaves the car's nitro state to us.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use larp_loader::callhook;

const SITE: usize = 0x0382_22d7;
/// From 7 bytes before `SITE`: `mov rcx,[r15+8]; mov rdx,rbx; call INSTALLED; mov ebp,[rsi+0x9c]; mov [rsp+0x36],al`.
const SITE_BYTES: [u8; 22] = [
    0x49, 0x8b, 0x4f, 0x08, 0x48, 0x89, 0xda, 0xe8, 0x14, 0x2d, 0xd4, 0xfc, 0x8b, 0xae, 0x9c, 0, 0, 0, 0x88, 0x44,
    0x24, 0x36,
];
/// `(variables, key) -> bool`
const INSTALLED: usize = 0x0056_4ff0;
const INSTALLED_BYTES: [u8; 12] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x89, 0xd6, 0x48, 0x89, 0xcf];
/// `(variables, key, value, flags, 0)`, as the title calls it at 0x3822520.
const SET: usize = 0x0529_9a50;
const SET_BYTES: [u8; 12] = [0x48, 0x83, 0xec, 0x38, 0x8b, 0x44, 0x24, 0x60, 0x4d, 0x8b, 0x10, 0x4c];
const SET_FLAGS: u32 = 0x400;
/// `(vehicle handle) -> state`. `+0x10` bit 2 has to be set, most likely "engine on".
/// `+0xa4` and `+0xb0` are the charges of the two kinds of nitro.
const STATE: usize = 0x0505_72a0;
const STATE_BYTES: [u8; 14] = [0x89, 0xc8, 0x25, 0, 0, 0x3e, 0, 0x3d, 0, 0, 4, 0, 0x75, 0x3a];
/// `(vehicle handle) -> variables`, for `THROTTLE`.
const VARIABLES: usize = 0x04ec_2d10;
/// `(variables) -> f32`
const THROTTLE: usize = 0x04ec_2d60;
const THROTTLE_BYTES: [u8; 12] = [0x48, 0x83, 0xec, 0x28, 0x48, 0x8d, 0x54, 0x24, 0x20, 0x49, 0xb8, 0];
/// joaat("booststate"), in the upper half.
const BOOST_STATE: u64 = 0x0ed3_880e_0000_0000;

/// The title sees the horn's button go up later than we do.
const HORN_REST_MS: u64 = 200;

static BASE: AtomicUsize = AtomicUsize::new(0);
static NITRO: AtomicBool = AtomicBool::new(false);
/// Until when the horn key counts.
static HORN_UNTIL: AtomicU64 = AtomicU64::new(0);
/// The handle of the vehicle whose nitro we have on, else 0.
static OURS: AtomicU32 = AtomicU32::new(0);

/// The horn and nitro keys held now, from the pad poll.
pub(crate) fn set_keys(horn: bool, nitro: bool, now_ms: u64) {
    NITRO.store(nitro, Ordering::Release);
    if horn {
        HORN_UNTIL.store(now_ms + HORN_REST_MS, Ordering::Release);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Answer {
    /// What the title is told: whether the car has nitro.
    installed: bool,
    /// The nitro state to write.
    boost: Option<bool>,
}

fn answer(installed: bool, horn: bool, nitro: bool, ours: bool, can_burn: impl FnOnce() -> bool) -> Answer {
    if !installed || !(horn || nitro || ours) {
        Answer { installed, boost: None }
    } else if nitro && can_burn() {
        Answer { installed: false, boost: Some(true) }
    } else if horn || ours {
        Answer { installed: false, boost: Some(false) }
    } else {
        Answer { installed, boost: None }
    }
}

/// # Safety
/// `base` is the title's image and `handle` a live vehicle, on the thread of its vehicle input.
unsafe fn can_burn(base: usize, handle: u32) -> bool {
    // SAFETY: the title's functions as described at their addresses. Both may return null.
    unsafe {
        let state: extern "win64" fn(u32) -> *const u8 = std::mem::transmute(base + STATE);
        let variables: extern "win64" fn(u32) -> u64 = std::mem::transmute(base + VARIABLES);
        let throttle: extern "win64" fn(u64) -> f32 = std::mem::transmute(base + THROTTLE);
        let (state, variables) = (state(handle), variables(handle));
        if state.is_null() || variables == 0 {
            return false;
        }
        let charge = |at: usize| state.add(at).cast::<f32>().read_unaligned();
        state.add(0x10).read() & 4 != 0
            && (charge(0xa4) > 0.0 || charge(0xb0) > 0.0)
            && throttle(variables) > 0.0
    }
}

#[repr(C, align(16))]
struct Value([u32; 4]);

unsafe extern "win64" fn installed(variables: u64, key: u64) -> u8 {
    let base = BASE.load(Ordering::Acquire);
    // SAFETY: the call that this one replaced, with its arguments.
    let stock = unsafe {
        let stock: extern "win64" fn(u64, u64) -> u8 = std::mem::transmute(base + INSTALLED);
        stock(variables, key)
    };
    let nitro = NITRO.load(Ordering::Acquire);
    let horn = crate::native_actions::now_ms() < HORN_UNTIL.load(Ordering::Acquire);
    let ours = OURS.load(Ordering::Relaxed);
    if !(nitro || horn || ours != 0) {
        return stock;
    }
    std::panic::catch_unwind(|| {
        // SAFETY: the title read the vehicle and its handle from the same places just before.
        let (vehicle, handle) = unsafe {
            let vehicle = ((variables + 8) as *const u64).read_unaligned() & !0xf;
            (vehicle, ((vehicle + 0x9c) as *const u32).read_unaligned())
        };
        if !crate::vehicle::drives(vehicle) {
            return stock;
        }
        // SAFETY: see above.
        let answer = answer(stock != 0, horn, nitro, ours == handle, || unsafe { can_burn(base, handle) });
        if let Some(on) = answer.boost {
            let value = Value([u32::from(on), 1, 0, 0]);
            // SAFETY: as the title does it later in the same function when it is told "yes".
            unsafe {
                let set: extern "win64" fn(u64, u64, *const u32, u32, u32) = std::mem::transmute(base + SET);
                set(variables, BOOST_STATE, value.0.as_ptr(), SET_FLAGS, 0);
            }
        }
        OURS.store(if answer.boost == Some(true) { handle } else { 0 }, Ordering::Relaxed);
        u8::from(answer.installed)
    })
    .unwrap_or(stock)
}

/// # Safety
/// `base` is the mapped image of the build in `native_actions`, and no title code runs yet.
pub(crate) unsafe fn install(base: usize) {
    let checks: [(usize, &[u8]); 6] = [
        (SITE - 7, &SITE_BYTES), (INSTALLED, &INSTALLED_BYTES), (SET, &SET_BYTES), (STATE, &STATE_BYTES),
        (VARIABLES, &STATE_BYTES), (THROTTLE, &THROTTLE_BYTES),
    ];
    // SAFETY: the caller's mapped image.
    let differs = checks.iter().find(|(at, bytes)| unsafe {
        std::slice::from_raw_parts((base + at) as *const u8, bytes.len()) != *bytes
    });
    if let Some((at, _)) = differs {
        tracing::warn!("nitro: other code at {at:#x}; the horn key stays the title's button and the nitro key does nothing");
        return;
    }
    BASE.store(base, Ordering::Release);
    // SAFETY: checked above, and the caller's promise. `installed` has the signature of `INSTALLED`.
    match unsafe { callhook::replace_call(base + SITE, base + INSTALLED, installed as *const () as usize) } {
        Ok(()) => tracing::info!("nitro: the nitro and horn keys are separate"),
        Err(error) => tracing::warn!(%error, "nitro: not hooked; the nitro key does nothing"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STOCK: Answer = Answer { installed: true, boost: None };
    const BURN: Answer = Answer { installed: false, boost: Some(true) };
    const HORN: Answer = Answer { installed: false, boost: Some(false) };

    #[test]
    fn a_controller_alone_gets_the_titles_own_answer() {
        for installed in [false, true] {
            let answer = answer(installed, false, false, false, || panic!("not asked"));
            assert_eq!(answer, Answer { installed, boost: None });
        }
    }

    #[test]
    fn the_horn_key_never_gives_nitro() {
        for ours in [false, true] {
            assert_eq!(answer(true, true, false, ours, || true), HORN);
        }
    }

    #[test]
    fn the_nitro_key_burns_only_while_the_car_can_and_ends_once() {
        assert_eq!(answer(true, false, true, false, || true), BURN);
        assert_eq!(answer(true, false, true, true, || true), BURN);
        assert_eq!(answer(true, false, true, false, || false), STOCK, "no gas or no charge");
        assert_eq!(answer(true, false, true, true, || false), HORN, "the gas was let go");
        assert_eq!(answer(true, false, false, true, || true), HORN, "the key was let go");
        assert_eq!(answer(true, false, false, false, || true), STOCK);
        assert_eq!(answer(true, true, true, false, || true), BURN, "both keys: nitro, and the horn sounds");
    }

    #[test]
    fn a_car_without_nitro_is_left_alone() {
        for keys in 0..8 {
            let answer = answer(false, keys & 1 != 0, keys & 2 != 0, keys & 4 != 0, || true);
            assert_eq!(answer, Answer { installed: false, boost: None });
        }
    }

    #[test]
    fn the_horn_key_counts_a_moment_longer_than_it_is_held() {
        set_keys(true, false, 1000);
        set_keys(false, false, 1008);
        assert_eq!(HORN_UNTIL.load(Ordering::Acquire), 1000 + HORN_REST_MS);
        assert!(!NITRO.load(Ordering::Acquire));
    }
}
