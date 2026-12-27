//! Switches weapons on foot with the mouse wheel. The title takes `INPUT_NEXT_WEAPON` and
//! `INPUT_SELECT_NEXT_WEAPON` in and does nothing with them there, so this calls its own equip function.
//! The function and the layout are from TrueKeys in Darner, research by Night6767 (GPL-3.0-or-later).

use std::sync::{Mutex, Once};

const EQUIP: usize = 0x0053_32f0;
const EQUIP_PROLOGUE: [u8; 14] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xec, 0x60, 0x03, 0, 0];
/// The ped component with the equipped weapons. The manager that `EQUIP` takes is at `+0x10`.
const EQUIPPED_COMP: usize = 0x19;
const MANAGER_OFF: u64 = 0x10;
/// Six records of 0x28 bytes: right hand, left hand, two holsters, two on the back. The item is at `+8`.
const PLACES_OFF: u64 = 0x88;
const PLACE_SIZE: u64 = 0x28;
const LEFT_HAND: usize = 1;
const UNARMED: u32 = 0xa271_9263;
/// A switch is animated, and the hand keeps the old weapon until it is done.
const SWITCH_MS: u64 = 1000;

type Guid = [u64; 2];
type Carried = [Option<Guid>; 6];

/// What `EQUIP` reads: an animated switch, to the bare hands when `weapon` is set.
#[repr(C, align(16))]
struct Options {
    mode: [u32; 2],
    _8: [u8; 5],
    flags: [u8; 2],
    _f: [u8; 17],
    weapon: u32,
    _24: [u8; 28],
}

const _: () = assert!(std::mem::offset_of!(Options, flags) == 0xd && std::mem::offset_of!(Options, weapon) == 0x20);

/// The weapon asked for last, and when.
static ASKED: Mutex<Option<(Option<Guid>, u64)>> = Mutex::new(None);

fn ptr_ok(at: u64) -> bool {
    at >= 0x1_0000 && at >> 47 == 0 && at % 4 == 0
}

/// Whether the image has the equip function where it is expected.
///
/// # Safety
/// `base` is the title's mapped image.
pub(crate) unsafe fn matches(base: usize) -> bool {
    // SAFETY: inside the mapped image.
    unsafe { ((base + EQUIP) as *const [u8; 14]).read() == EQUIP_PROLOGUE }
}

/// The player's weapon manager and what is carried in each place.
unsafe fn carried(base: usize) -> Option<(u64, Carried)> {
    // SAFETY: `.data` globals of build 1.0.2.1, pointer-checked, read on the thread that changes them.
    unsafe {
        let manager = crate::vehicle::player_comp(base, EQUIPPED_COMP)?.0 + MANAGER_OFF;
        let owner = (manager as *const u64).read_unaligned();
        if !ptr_ok(owner) {
            return None;
        }
        let mut places = Carried::default();
        for (n, place) in places.iter_mut().enumerate() {
            let item = ((owner + PLACES_OFF + n as u64 * PLACE_SIZE + 8) as *const u64).read_unaligned();
            if ptr_ok(item) {
                *place = Some((item as *const Guid).read_unaligned()).filter(|guid| *guid != [0, 0]);
            }
        }
        Some((manager, places))
    }
}

/// The next weapon in a fixed order that begins with the bare hands (`None`).
/// The order is by id, as a weapon changes its place when it is drawn.
fn next(places: &Carried, asked: Option<Option<Guid>>, down: bool) -> Option<Option<Guid>> {
    let mut ring: Vec<Option<Guid>> =
        places.iter().enumerate().filter(|&(n, place)| n != LEFT_HAND && place.is_some()).map(|(_, place)| *place).collect();
    if ring.is_empty() {
        return None;
    }
    ring.push(None);
    ring.sort_unstable();
    ring.dedup();
    let place_of = |weapon| ring.iter().position(|&w| w == weapon);
    let at = asked.and_then(place_of).or_else(|| place_of(places[0])).unwrap_or(0);
    Some(ring[(at + if down { 1 } else { ring.len() - 1 }) % ring.len()])
}

/// Draws the next weapon, or the one before it.
///
/// # Safety
/// [`matches`] was true for `base`, and this is the title's input-update thread.
pub(crate) unsafe fn step(base: usize, down: bool, now: u64) {
    // SAFETY: as the caller promises.
    let Some((manager, places)) = (unsafe { carried(base) }) else { return };
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    let recent = asked.filter(|&(_, at)| now.saturating_sub(at) < SWITCH_MS).map(|(weapon, _)| weapon);
    let Some(weapon) = next(&places, recent, down) else { return };
    *asked = Some((weapon, now));
    let options = Options {
        mode: [2, 3],
        _8: [0; 5],
        flags: [1, 1],
        _f: [0; 17],
        weapon: if weapon.is_none() { UNARMED } else { 0 },
        _24: [0; 28],
    };
    let guid = weapon.unwrap_or_default();
    // SAFETY: the prologue was checked, and the manager and the id were read from the player just now.
    let result = unsafe {
        let equip: extern "win64" fn(u64, *const Guid, u32, *const Options) -> u32 = std::mem::transmute(base + EQUIP);
        equip(manager, &guid, 0, &options)
    };
    static FIRST: Once = Once::new();
    FIRST.call_once(|| tracing::info!(result, "native actions: the mouse wheel switched a weapon"));
}

#[cfg(test)]
mod tests {
    use super::*;

    const PISTOL: Option<Guid> = Some([1, 9]);
    const REVOLVER: Option<Guid> = Some([2, 9]);
    const RIFLE: Option<Guid> = Some([3, 9]);

    #[test]
    fn the_wheel_visits_every_weapon_and_the_bare_hands_once() {
        // Drawing a weapon moves the others to other places.
        let mut places = [RIFLE, None, REVOLVER, None, PISTOL, None];
        let mut seen = Vec::new();
        for _ in 0..4 {
            let weapon = next(&places, None, true).unwrap();
            seen.push(weapon);
            let from = places.iter().position(|p| *p == weapon && weapon.is_some());
            let old = places[0];
            places[0] = weapon;
            if let Some(from) = from {
                places[from] = old;
            } else {
                places[5] = old;
            }
        }
        assert_eq!(seen, [None, PISTOL, REVOLVER, RIFLE]);
        assert_eq!(next(&places, None, false), Some(REVOLVER));
    }

    #[test]
    fn a_second_notch_goes_on_from_the_weapon_that_is_still_being_drawn() {
        let places = [PISTOL, None, REVOLVER, None, RIFLE, None];
        assert_eq!(next(&places, Some(REVOLVER), true), Some(RIFLE));
        // A weapon that was dropped meanwhile does not count.
        assert_eq!(next(&places, Some(Some([7, 7])), true), Some(REVOLVER));
    }

    #[test]
    fn without_a_weapon_and_with_only_the_left_hand_full_nothing_is_drawn() {
        assert_eq!(next(&[None; 6], None, true), None);
        assert_eq!(next(&[None, RIFLE, None, None, None, None], None, true), None);
    }
}
