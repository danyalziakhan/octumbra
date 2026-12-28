//! The keys for the next and the previous radio station, without the radio menu. The controls
//! `INPUT_VEH_NEXT_RADIO` and `INPUT_VEH_PREV_RADIO` exist, but nothing found reads them for a player.
//! So this asks the player's radio for a station the way the title's own `STEP` does. That function
//! allocates and is not made for other threads, so the request is made inside the title's frame, at `SITE`.

use std::sync::atomic::{AtomicI8, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Mutex, Once};

use larp_loader::callhook;

/// A call without arguments in the title's radio update, which does not run while paused.
const SITE: usize = 0x0273_63b1;
const SITE_BYTES: [u8; 9] = [0xe8, 0x5a, 0xf6, 0xec, 0xfd, 0x48, 0x89, 0xf1, 0xe8];
const UPDATE: usize = 0x0060_5a10;
/// `()`: the station after the current one, or the radio on when it is off.
const STEP: usize = 0x036a_7860;
const STEP_BYTES: [u8; 9] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x68, 0x48, 0x8b, 0x0d];
/// `(manager, 1) -> the player's radio`
const PLAYER_RADIO: usize = 0x0064_3db0;
const PLAYER_RADIO_BYTES: [u8; 11] = [0x56, 0x53, 0x48, 0x83, 0xec, 0x28, 0x48, 0x89, 0xce, 0x89, 0xd3];
/// `(request, station, -1, 4)`
const FILL: usize = 0x0017_7370;
const FILL_BYTES: [u8; 10] = [0x48, 0x89, 0xc8, 0x48, 0x89, 0x11, 0xc7, 0x41, 0x08, 0xff];
/// `(radio, request, 1)`
const ASK: usize = 0x0173_bd90;
const ASK_BYTES: [u8; 13] = [0x48, 0x83, 0xec, 0x38, 0x4c, 0x8b, 0x4a, 0x10, 0x48, 0x8d, 0x44, 0x24, 0x20];

const MANAGER: usize = 0x0ab5_cdf8;
/// In the manager: the stations, and how many there are.
const STATIONS_OFF: u64 = 0x40;
const COUNT_OFF: u64 = 0x840;
/// In a station: its data, with the flags at `+1`.
const DATA_OFF: u64 = 0x360;
/// In a radio: the station, and whether it is on. The virtual function at `+0x68` has to agree.
const STATION_OFF: u64 = 0x1c0;
const ON_OFF: u64 = 0x3d7;
const PLAYS_SLOT: u64 = 0x68;

/// The radio takes a new station a moment later. Quick taps go on from the one asked for last.
const ASKED_MS: u64 = 1000;

static BASE: AtomicUsize = AtomicUsize::new(0);
const BOTH: u8 = 3;
/// The keys held at the last poll, bit 0 for the next station.
static HELD: AtomicU8 = AtomicU8::new(BOTH);
/// The step to take: 1, -1 or 0.
static STEPS: AtomicI8 = AtomicI8::new(0);
/// The radio, the station asked for last, and when.
static ASKED: Mutex<Option<(u64, u64, u64)>> = Mutex::new(None);

/// The keys held now for the next and the previous station, or `None` where they do nothing.
/// A key that was held there has to be let go first.
pub(crate) fn set_keys(keys: Option<[bool; 2]>) {
    take_keys(&HELD, &STEPS, keys);
}

fn take_keys(held: &AtomicU8, steps: &AtomicI8, keys: Option<[bool; 2]>) {
    let Some([next, previous]) = keys else {
        held.store(BOTH, Ordering::Relaxed);
        steps.store(0, Ordering::Release);
        return;
    };
    let now = u8::from(next) | u8::from(previous) << 1;
    match now & !held.swap(now, Ordering::Relaxed) {
        1 => steps.store(1, Ordering::Release),
        2 => steps.store(-1, Ordering::Release),
        _ => {}
    }
}

/// The title skips these stations as well, at 0x2433ac5.
fn selectable(flags: u32) -> bool {
    flags & 0x30 != 0x10 && flags & 0xc != 4
}

/// The nearest station that can be chosen, in the title's order. `stations` holds each address and its flags.
fn neighbor(stations: &[(u64, u32)], current: u64, forward: bool) -> Option<u64> {
    let count = stations.len();
    let at = stations.iter().position(|&(station, _)| station == current);
    let start = at.unwrap_or(if forward { count.wrapping_sub(1) } else { 0 });
    (1..=count)
        .map(|n| stations[(start + if forward { n } else { count - n }) % count])
        .find(|&(station, flags)| station != current && selectable(flags))
        .map(|(station, _)| station)
}

fn ptr_ok(at: u64) -> bool {
    at >= 0x1_0000 && at >> 47 == 0 && at % 8 == 0
}

unsafe fn read(at: u64) -> u64 {
    // SAFETY: the caller's address.
    unsafe { (at as *const u64).read_unaligned() }
}

unsafe fn stations(manager: u64) -> Vec<(u64, u32)> {
    // SAFETY: the title's list, bounded by its own count, on the thread that uses it.
    unsafe {
        let count = ((manager + COUNT_OFF) as *const u32).read_unaligned();
        // The list ends where the count begins.
        if u64::from(count) > (COUNT_OFF - STATIONS_OFF) / 8 {
            return Vec::new();
        }
        (0..u64::from(count))
            .map(|n| read(manager + STATIONS_OFF + n * 8))
            .filter(|&station| ptr_ok(station))
            .filter_map(|station| {
                let data = read(station + DATA_OFF);
                (data != 0).then(|| (station, ((data + 1) as *const u32).read_unaligned()))
            })
            .collect()
    }
}

#[repr(C, align(16))]
struct Request([u64; 4]);

/// # Safety
/// The addresses were checked for `base`, and this is the title's radio update.
unsafe fn step(base: usize, forward: bool, now: u64) {
    // SAFETY: as the caller promises. Each call has the arguments of the title's own in `STEP`.
    unsafe {
        let manager = read((base + MANAGER) as u64);
        if !ptr_ok(manager) {
            return;
        }
        let player_radio: extern "win64" fn(u64, u8) -> u64 = std::mem::transmute(base + PLAYER_RADIO);
        let radio = player_radio(manager, 1);
        if !ptr_ok(radio) {
            return;
        }
        let plays: extern "win64" fn(u64) -> u8 = std::mem::transmute(read(read(radio) + PLAYS_SLOT));
        let on = ((radio + ON_OFF) as *const u8).read() == 1 && plays(radio) != 0;
        static FIRST: Once = Once::new();
        FIRST.call_once(|| tracing::info!(on, "radio: a station key was used"));
        if !on {
            let turn_on: extern "win64" fn() = std::mem::transmute(base + STEP);
            turn_on();
            return;
        }
        let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
        let current = asked
            .filter(|&(of, _, at)| of == radio && now.saturating_sub(at) < ASKED_MS)
            .map_or_else(|| read(radio + STATION_OFF), |(_, station, _)| station);
        let Some(station) = neighbor(&stations(manager), current, forward) else { return };
        *asked = Some((radio, station, now));
        let mut request = Request([0; 4]);
        let fill: extern "win64" fn(*mut u64, u64, i32, u32) = std::mem::transmute(base + FILL);
        fill(request.0.as_mut_ptr(), station, -1, 4);
        let ask: extern "win64" fn(u64, *const u64, u8) = std::mem::transmute(base + ASK);
        ask(radio, request.0.as_ptr(), 1);
    }
}

unsafe extern "win64" fn update() {
    let base = BASE.load(Ordering::Acquire);
    // SAFETY: the call that this one replaced.
    unsafe {
        let stock: extern "win64" fn() = std::mem::transmute(base + UPDATE);
        stock();
    }
    let steps = STEPS.swap(0, Ordering::AcqRel);
    if steps != 0 {
        let now = crate::native_actions::now_ms();
        // SAFETY: `install` checked the addresses, and this is the title's radio update.
        let _ = std::panic::catch_unwind(|| unsafe { step(base, steps > 0, now) });
    }
}

/// # Safety
/// `base` is the mapped image of the build in `native_actions`, and no title code runs yet.
pub(crate) unsafe fn install(base: usize) {
    let checks: [(usize, &[u8]); 5] = [
        (SITE, &SITE_BYTES), (STEP, &STEP_BYTES), (PLAYER_RADIO, &PLAYER_RADIO_BYTES), (FILL, &FILL_BYTES),
        (ASK, &ASK_BYTES),
    ];
    // SAFETY: the caller's mapped image.
    let differs = checks.iter().find(|(at, bytes)| unsafe {
        std::slice::from_raw_parts((base + at) as *const u8, bytes.len()) != *bytes
    });
    if let Some((at, _)) = differs {
        tracing::warn!("radio: other code at {at:#x}; the station keys do nothing");
        return;
    }
    BASE.store(base, Ordering::Release);
    // SAFETY: checked above, and the caller's promise. `update` has the signature of `UPDATE`.
    if let Err(error) = unsafe { callhook::replace_call(base + SITE, base + UPDATE, update as *const () as usize) } {
        tracing::warn!(%error, "radio: not hooked; the station keys do nothing");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(polls: &[Option<[bool; 2]>]) -> Vec<i8> {
        let (held, steps) = (AtomicU8::new(BOTH), AtomicI8::new(0));
        polls.iter().map(|&keys| {
            take_keys(&held, &steps, keys);
            steps.swap(0, Ordering::Relaxed)
        }).collect()
    }

    const NONE: Option<[bool; 2]> = Some([false; 2]);
    const NEXT: Option<[bool; 2]> = Some([true, false]);
    const PREVIOUS: Option<[bool; 2]> = Some([false, true]);

    #[test]
    fn a_press_changes_the_station_once_however_long_it_is_held() {
        assert_eq!(steps(&[NONE, NEXT, NEXT, NONE, NEXT, NONE, PREVIOUS, PREVIOUS]), [0, 1, 0, 0, 1, 0, -1, 0]);
        assert_eq!(steps(&[NONE, NONE]), [0, 0]);
        assert_eq!(steps(&[NONE, Some([true; 2])]), [0, 0], "both at once");
    }

    #[test]
    fn a_key_held_across_a_menu_or_while_entering_a_car_does_nothing() {
        assert_eq!(steps(&[NONE, NEXT, None, NEXT, NEXT, NONE, NEXT]), [0, 1, 0, 0, 0, 0, 1]);
        assert_eq!(steps(&[NEXT, NONE, NEXT]), [0, 0, 1], "held from the start");
    }

    #[test]
    fn a_step_not_taken_before_a_menu_is_dropped() {
        let (held, steps) = (AtomicU8::new(0), AtomicI8::new(0));
        take_keys(&held, &steps, NEXT);
        take_keys(&held, &steps, None);
        assert_eq!(steps.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn next_and_previous_visit_the_same_stations_in_opposite_order() {
        let list = [(10, 0), (20, 0x10), (30, 0), (40, 4), (50, 0x20)];
        assert_eq!([10, 30, 50].map(|at| neighbor(&list, at, true).unwrap()), [30, 50, 10]);
        assert_eq!([10, 50, 30].map(|at| neighbor(&list, at, false).unwrap()), [50, 30, 10]);
        assert_eq!(neighbor(&list, 20, true), Some(30), "from a station that cannot be chosen");
        assert_eq!(neighbor(&list, 20, false), Some(10));
    }

    #[test]
    fn an_unknown_station_or_an_empty_list_is_no_fault() {
        let list = [(10, 0), (20, 0)];
        assert_eq!(neighbor(&list, 99, true), Some(10));
        assert_eq!(neighbor(&list, 99, false), Some(20));
        for forward in [false, true] {
            assert_eq!(neighbor(&[], 10, forward), None);
            assert_eq!(neighbor(&[(10, 0)], 10, forward), None, "no other station");
            assert_eq!(neighbor(&[(10, 0), (20, 4)], 10, forward), None);
        }
    }
}
