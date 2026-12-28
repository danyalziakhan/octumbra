//! Switches weapons on foot with the mouse wheel. The title takes `INPUT_NEXT_WEAPON` and
//! `INPUT_SELECT_NEXT_WEAPON` in and does nothing with them there, so this calls its own equip function.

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

/// The ped component with everything the player owns. Its table is found through `+0x18` and `+0x10`.
const INVENTORY_COMP: usize = 0x26;
/// The table has groups of 16 control bytes and 16 entries: an id and an item.
const GROUP_SIZE: u64 = 0x190;
const MAX_GROUPS: u32 = 1024;

pub(crate) type Guid = [u64; 2];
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    BareHands,
    Melee,
    Pistol,
    Gadget,
    Long,
    /// Throwables, launchers and everything that is not known.
    Other,
}

/// One key each.
pub(crate) const KINDS: [Kind; 6] =
    [Kind::BareHands, Kind::Melee, Kind::Pistol, Kind::Gadget, Kind::Long, Kind::Other];

/// The title's id for a gadget wins over its weapon group.
fn kind_of(weapon: u32, group: u32) -> Kind {
    const fn group_id(name: &str) -> u32 {
        crate::native_actions::joaat(name)
    }
    const MELEE: u32 = group_id("GROUP_MELEE");
    const PISTOL: u32 = group_id("GROUP_PISTOL");
    const REVOLVER: u32 = group_id("GROUP_REVOLVER");
    const STUNGUN: u32 = group_id("GROUP_STUNGUN");
    const RIFLE: u32 = group_id("GROUP_RIFLE");
    const REPEATER: u32 = group_id("GROUP_REPEATER");
    const SHOTGUN: u32 = group_id("GROUP_SHOTGUN");
    const SMG: u32 = group_id("GROUP_SMG");
    const SNIPER: u32 = group_id("GROUP_SNIPER");
    const MG: u32 = group_id("GROUP_MG");
    // Binoculars and the flashlight.
    const HELD: u32 = group_id("GROUP_HELD");
    match (weapon, group) {
        (UNARMED, _) => Kind::BareHands,
        // Binoculars, camera, fishing rod, metal detector, gas can.
        (0x9b1c_613c | 0xa602_3444 | 0xccca_787d | 0xd17e_2826 | 0xa2fb_1cae, _) | (_, HELD) => Kind::Gadget,
        (_, MELEE) => Kind::Melee,
        (_, PISTOL | REVOLVER | STUNGUN) => Kind::Pistol,
        (_, RIFLE | REPEATER | SHOTGUN | SMG | SNIPER | MG) => Kind::Long,
        _ => Kind::Other,
    }
}

/// Follows pointers from `at`: each offset is read, and the last pointer is returned.
unsafe fn follow(at: u64, offsets: &[u64]) -> Option<u64> {
    offsets.iter().try_fold(at, |at, offset| {
        // SAFETY: `at` was checked, and the offsets lie inside the title's own objects.
        let next = unsafe { ((at + offset) as *const u64).read_unaligned() };
        ptr_ok(next).then_some(next)
    })
}

/// The kind of an inventory item, `None` where it is no weapon.
unsafe fn item_kind(item: u64) -> Option<Kind> {
    // SAFETY: as in `follow`. The id is at `+0x20` of the weapon, the group at `+0x2c` of its info.
    unsafe {
        let weapon = follow(item, &[0x78, 0x28])?;
        let id = ((weapon + 0x20) as *const u32).read_unaligned();
        let group = follow(weapon, &[0x10]).map_or(0, |info| ((info + 0x2c) as *const u32).read_unaligned());
        (id != 0).then(|| kind_of(id, group))
    }
}

/// Whether the character `owner` has the item on them. A stored weapon names nobody here.
unsafe fn on_person(item: u64, owner: u32) -> bool {
    // SAFETY: `item` was read from the title's table just now.
    owner != 0 && unsafe { ((item + 0x58) as *const u32).read_unaligned() } == owner
}

/// Everything in the inventory table at `table`.
unsafe fn items(table: u64) -> Vec<(Guid, u64)> {
    let mut found = Vec::new();
    // SAFETY: the group count and the pointers are checked before use.
    unsafe {
        let groups = ((table + 0x60) as *const u32).read_unaligned();
        let Some(first) = follow(table, &[0x68]) else { return found };
        if !groups.is_power_of_two() || groups > MAX_GROUPS {
            return found;
        }
        for group in (0..u64::from(groups)).map(|n| first + n * GROUP_SIZE) {
            for n in 0..16 {
                if ((group + n) as *const u8).read() & 0x80 != 0 {
                    continue;
                }
                let entry = group + 0x10 + n * 0x18;
                let guid = (entry as *const Guid).read_unaligned();
                let item = ((entry + 0x10) as *const u64).read_unaligned();
                if guid != [0, 0] && ptr_ok(item) {
                    found.push((guid, item));
                }
            }
        }
    }
    found
}

/// The id of the character that is played, and all items. The table holds those of the other character too.
unsafe fn inventory(base: usize) -> (u32, Vec<(Guid, u64)>) {
    // SAFETY: as for `carried`.
    unsafe {
        let list = crate::vehicle::player_comp(base, INVENTORY_COMP).and_then(|(comp, _)| follow(comp, &[0x18]));
        let Some(list) = list else { return (0, Vec::new()) };
        let owner = ((list + 8) as *const u32).read_unaligned();
        (owner, follow(list, &[0x10]).map_or_else(Vec::new, |table| items(table)))
    }
}

/// What the right hand holds: `None` where it cannot be read, `Some(None)` for the bare hand.
///
/// # Safety
/// `base` is the title's image of this build, and this is its input-update thread.
pub(crate) unsafe fn hand(base: usize) -> Option<Option<Guid>> {
    // SAFETY: as the caller promises.
    unsafe { carried(base) }.map(|(_, places)| places[0])
}

/// The kind of the weapon `guid` in the hand. Walks the whole inventory, so only ask on a press.
///
/// # Safety
/// As for [`hand`].
pub(crate) unsafe fn hand_kind(base: usize, guid: Option<Guid>) -> Kind {
    let Some(guid) = guid else { return Kind::BareHands };
    // SAFETY: as the caller promises.
    unsafe { inventory(base).1.iter().find(|item| item.0 == guid).and_then(|item| item_kind(item.1)).unwrap_or(Kind::Other) }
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
    // SAFETY: as the caller promises, and the manager was read just now.
    let result = unsafe { equip(base, manager, weapon) };
    static FIRST: Once = Once::new();
    FIRST.call_once(|| tracing::info!(result, "native actions: the mouse wheel switched a weapon"));
}

/// The weapon of a kind that its key draws: the one after `current`, else the one drawn `last`, else the first.
/// `None` where there is nothing to switch to.
fn of_kind(
    owned: &[(Option<Guid>, Kind)], kind: Kind, current: Option<Guid>, last: Option<Guid>,
) -> Option<Option<Guid>> {
    let mut ring: Vec<Option<Guid>> = owned.iter().filter(|weapon| weapon.1 == kind).map(|weapon| weapon.0).collect();
    ring.sort_unstable();
    ring.dedup();
    let place_of = |weapon| ring.iter().position(|&w| w == weapon);
    let weapon = match place_of(current) {
        Some(at) => ring[(at + 1) % ring.len()],
        None => *ring.get(place_of(last).unwrap_or(0))?,
    };
    (weapon != current).then_some(weapon)
}

/// Draws a weapon of the kind `KINDS[at]`.
///
/// # Safety
/// As for [`step`].
pub(crate) unsafe fn choose(base: usize, at: usize, now: u64) {
    /// The weapon drawn last for each kind.
    static LAST: Mutex<[Option<Guid>; KINDS.len()]> = Mutex::new([None; KINDS.len()]);
    // SAFETY: as the caller promises.
    let Some((manager, places)) = (unsafe { carried(base) }) else { return };
    // SAFETY: as above.
    let (owner, items) = unsafe { inventory(base) };
    let placed = |guid| places.iter().enumerate().any(|(n, place)| n != LEFT_HAND && *place == Some(guid));
    // Knives, gadgets and throwables have none of the six places.
    let mut owned: Vec<_> = items.into_iter()
        // SAFETY: the item was read from the title's table just now.
        .filter(|&(guid, item)| placed(guid) || unsafe { on_person(item, owner) })
        // SAFETY: as above.
        .filter_map(|(guid, item)| Some((Some(guid), unsafe { item_kind(item) }?)))
        .collect();
    owned.push((None, Kind::BareHands));
    // A weapon that the inventory does not name is not lost.
    for (n, place) in places.iter().enumerate() {
        if n != LEFT_HAND && place.is_some() && !owned.iter().any(|weapon| weapon.0 == *place) {
            owned.push((*place, Kind::Other));
        }
    }
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    let current = asked.filter(|&(_, at)| now.saturating_sub(at) < SWITCH_MS).map_or(places[0], |(weapon, _)| weapon);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let Some(weapon) = of_kind(&owned, KINDS[at], current, last[at]) else { return };
    last[at] = weapon;
    *asked = Some((weapon, now));
    // SAFETY: as above.
    let result = unsafe { equip(base, manager, weapon) };
    static SEEN: Mutex<[bool; KINDS.len()]> = Mutex::new([false; KINDS.len()]);
    if !std::mem::replace(&mut SEEN.lock().unwrap_or_else(|e| e.into_inner())[at], true) {
        tracing::info!(kind = ?KINDS[at], result, "native actions: a number key switched a weapon");
    }
}

/// # Safety
/// As for [`step`], and `manager` was just read from the player.
unsafe fn equip(base: usize, manager: u64, weapon: Option<Guid>) -> u32 {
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
    unsafe {
        let equip: extern "win64" fn(u64, *const Guid, u32, *const Options) -> u32 = std::mem::transmute(base + EQUIP);
        equip(manager, &guid, 0, &options)
    }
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
    fn a_number_key_goes_through_its_kind_and_remembers_the_last_one() {
        let owned = [
            (REVOLVER, Kind::Pistol), (PISTOL, Kind::Pistol), (RIFLE, Kind::Long), (Some([4, 9]), Kind::Other),
            (None, Kind::BareHands),
        ];
        assert_eq!(of_kind(&owned, Kind::Pistol, RIFLE, None), Some(PISTOL));
        assert_eq!(of_kind(&owned, Kind::Pistol, PISTOL, PISTOL), Some(REVOLVER), "again");
        assert_eq!(of_kind(&owned, Kind::Pistol, REVOLVER, REVOLVER), Some(PISTOL), "around");
        assert_eq!(of_kind(&owned, Kind::Pistol, RIFLE, REVOLVER), Some(REVOLVER), "the one used last");
        assert_eq!(of_kind(&owned, Kind::Pistol, RIFLE, Some([7, 7])), Some(PISTOL), "that one was dropped");
        assert_eq!(of_kind(&owned, Kind::Long, RIFLE, RIFLE), None, "in the hand already");
        assert_eq!(of_kind(&owned, Kind::Melee, RIFLE, None), None, "none owned");
        assert_eq!(of_kind(&owned, Kind::BareHands, RIFLE, None), Some(None));
        assert_eq!(of_kind(&owned, Kind::BareHands, None, None), None);
        assert_eq!(of_kind(&owned, Kind::Other, None, None), Some(Some([4, 9])), "unknown items are not lost");
    }

    #[test]
    fn weapons_are_sorted_by_the_titles_group_and_gadgets_by_id() {
        for (weapon, group, kind) in [
            (UNARMED, 0xa00f_c1e4, Kind::BareHands),
            (0x29e4_8687, 0xd493_21d4, Kind::Melee),
            (0x362c_337e, 0x18d5_fa97, Kind::Pistol),
            (1, 0xbe5b_8969, Kind::Pistol),
            (1, 0x39d5_c192, Kind::Long),
            (1, 0xc6e9_a5c5, Kind::Long),
            (0x39e0_c0cd, 0xc715_f939, Kind::Gadget),
            (0x9b1c_613c, 0xd493_21d4, Kind::Gadget),
            (1, 0x5c4c_5883, Kind::Other),
            (1, 0x9928_27f7, Kind::Other),
            (1, 0xdce4_bb7d, Kind::Other),
            (0, 0, Kind::Other),
        ] {
            assert_eq!(kind_of(weapon, group), kind, "{weapon:#x} {group:#x}");
        }
    }

    #[test]
    fn the_inventory_is_read_by_id_and_knows_what_the_character_has_on_them() {
        let mut info = [0u32; 16];
        info[0x2c / 4] = 0xd493_21d4;
        let mut weapon = [0u64; 8];
        weapon[2] = info.as_ptr() as u64;
        weapon[4] = 0x29e4_8687;
        let mut part = [0u64; 8];
        part[5] = weapon.as_ptr() as u64;
        let mut item = [0u64; 16];
        item[15] = part.as_ptr() as u64;
        item[11] = 0xc000_0003;
        let empty = [0u64; 16];
        // Two groups. Entry 0 of the second holds the bat, entry 1 an item without a weapon.
        let mut groups = vec![u64::from_ne_bytes([0x80; 8]); 100];
        groups[50] = u64::from_le_bytes([1, 1, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80]);
        groups[52..58].copy_from_slice(&[7, 9, item.as_ptr() as u64, 8, 9, empty.as_ptr() as u64]);
        let mut table = [0u64; 14];
        table[12] = 2;
        table[13] = groups.as_ptr() as u64;
        // SAFETY: the arrays above have the title's layout and live to the end of the test.
        unsafe {
            let found = items(table.as_ptr() as u64);
            assert_eq!(found.iter().map(|i| i.0).collect::<Vec<_>>(), [[7, 9], [8, 9]]);
            assert_eq!([item_kind(found[0].1), item_kind(found[1].1)], [Some(Kind::Melee), None]);
            assert_eq!([0xc000_0003, 0xc000_0002, 0].map(|owner| on_person(found[0].1, owner)), [true, false, false]);
            assert!(!on_person(found[1].1, 0));
            table[12] = 3;
            assert!(items(table.as_ptr() as u64).is_empty(), "not a table of the title");
        }
    }

    #[test]
    fn without_a_weapon_and_with_only_the_left_hand_full_nothing_is_drawn() {
        assert_eq!(next(&[None; 6], None, true), None);
        assert_eq!(next(&[None, RIFLE, None, None, None, None], None, true), None);
    }
}
