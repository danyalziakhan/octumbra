//! Leaves out the camera flight between loading a save and playing.
//! Setting `faster_startup`, variable `LARP_FASTER_STARTUP`, off by default.
//!
//! Image offsets are for title version 1.0.2.1. While the loading screen is up, a script asks for the
//! scenes a player can come back with (+0x3c19150) and creates one or more (+0x4bf3120). The one that
//! then becomes the current cutscene (+0x122a800) is the flight. It gets a length of almost nothing,
//! so the title ends it by its own rules. Scenes made at any other time are left alone.
//!
//! Left out: a jump of the script clock, because hundreds of functions read it, and an automatic pass of
//! the account screen, after which controllers can stay without input.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use larp_game::hooks::Function;

/// The script command that lists the scenes for coming back. `push rsi; push rdi; sub rsp, 28h`.
const LIST: Function = Function { rva: 0x3c1_9150, entry: &[0x56, 0x57, 0x48, 0x83, 0xec, 0x28], rip_relative: &[] };
/// The script command that creates a scene. `push rsi; push rdi; push rbx; sub rsp, 40h`.
const CREATE: Function = Function {
    rva: 0x4bf_3120,
    entry: &[0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x40],
    rip_relative: &[],
};
/// Once a frame: the cutscene asked for becomes the current one. `mov eax, [rip+6dd86d2h]`.
const FRAME: Function = Function { rva: 0x122_a800, entry: &[0x8b, 0x05, 0xd2, 0x86, 0xdd, 0x06], rip_relative: &[2] };

/// Not zero while the loading screen is up.
const LOADING: usize = 0x745_3ed0;
/// The id of the current cutscene, or 0.
const CURRENT: usize = 0x800_2edc;
/// The table of all scenes, or null.
const SCENES: usize = 0xa9e_cac8;
/// The title's recursive lock around that table, and its two functions.
const LOCK: usize = 0x800_3018;
const ACQUIRE: usize = 0xf_d6e0;
const RELEASE: usize = 0x52_2430;

/// In the table: how many groups there are, and where.
const GROUPS: usize = 0x8;
const FIRST_GROUP: usize = 0x10;
/// A group is 16 state bytes, with the top bit set for an empty place, then 16 pairs of id and scene.
const PLACES: usize = 16;
const GROUP_BYTES: usize = 0x110;
/// In a scene: the hash of its name, and its length in seconds.
const NAME: usize = 0x5c;
const LENGTH: usize = 0x480;
const NO_TIME: f32 = 0.001;

static BASE: AtomicUsize = AtomicUsize::new(0);
static LISTED: AtomicUsize = AtomicUsize::new(0);
static CREATED: AtomicUsize = AtomicUsize::new(0);
static FRAMED: AtomicUsize = AtomicUsize::new(0);
/// Set from the script's question until the flight is found or the loading screen is gone.
static WAITING: AtomicBool = AtomicBool::new(false);
/// The names of the scenes created meanwhile. 0 is a free place.
static NAMES: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];

/// What the title hands to a script command.
#[repr(C)]
struct Command {
    arguments: *const u64,
    _results: *mut u64,
    count: i32,
}

type Script = extern "system" fn(*mut Command);

/// Installs the hooks if the option is on.
///
/// # Safety
/// `base` is the mapped image of title version 1.0.2.1, and no title code runs yet.
pub unsafe fn install(base: usize) {
    if !larp_hle::settings::faster_startup() {
        return;
    }
    BASE.store(base, Ordering::Release);
    // `listing` arms the others, so it goes in last. Without it they only pass calls on.
    for (f, hook, original) in [
        (FRAME, framing as *const () as usize, &FRAMED),
        (CREATE, creating as *const () as usize, &CREATED),
        (LIST, listing as *const () as usize, &LISTED),
    ] {
        // SAFETY: the offsets are for this exact image and `detour` compares the bytes. Each hook has
        // its function's signature. No title code runs yet.
        if let Err(e) = unsafe { larp_loader::detour(base + f.rva, f.entry, f.rip_relative, hook, original) } {
            tracing::warn!("hook: faster startup: title+{:#x} not placed: {e}; the option does nothing", f.rva);
            return;
        }
    }
    tracing::info!("hook: faster startup: the camera flight after loading a save is left out");
}

fn at(offset: usize) -> usize {
    BASE.load(Ordering::Acquire) + offset
}

fn loading() -> bool {
    // SAFETY: an aligned count in the image's data, which stays mapped.
    unsafe { (*(at(LOADING) as *const AtomicU32)).load(Ordering::Relaxed) != 0 }
}

extern "system" fn listing(command: *mut Command) {
    if !WAITING.load(Ordering::Acquire) && loading() {
        NAMES.iter().for_each(|name| name.store(0, Ordering::Relaxed));
        WAITING.store(true, Ordering::Release);
    }
    // SAFETY: the address the detour stored, of the function's moved start.
    let original: Script = unsafe { std::mem::transmute(LISTED.load(Ordering::Acquire)) };
    original(command);
}

extern "system" fn creating(command: *mut Command) {
    if WAITING.load(Ordering::Acquire) && loading() {
        // SAFETY: the title's record of the call, valid until the command returns.
        if let Some(name) = unsafe { first_argument(command) } {
            remember(&NAMES, name);
        }
    }
    // SAFETY: as in `listing`.
    let original: Script = unsafe { std::mem::transmute(CREATED.load(Ordering::Acquire)) };
    original(command);
}

extern "system" fn framing() {
    // SAFETY: as in `listing`. The function takes and returns nothing.
    let original: extern "system" fn() = unsafe { std::mem::transmute(FRAMED.load(Ordering::Acquire)) };
    original();
    if !WAITING.load(Ordering::Relaxed) {
        return;
    }
    if !loading() {
        WAITING.store(false, Ordering::Release);
        return;
    }
    // SAFETY: an aligned id in the image's data, which stays mapped.
    let id = unsafe { (*(at(CURRENT) as *const AtomicU32)).load(Ordering::Relaxed) };
    if id == 0 {
        return;
    }
    // SAFETY: the lock's two functions of this exact image, on a thread of the title. The lock counts
    // how often its owner takes it. The table stays as it is between the two calls.
    let shortened = unsafe {
        let acquire: extern "system" fn(usize) = std::mem::transmute(at(ACQUIRE));
        let release: extern "system" fn(usize) = std::mem::transmute(at(RELEASE));
        acquire(at(LOCK));
        let table = (at(SCENES) as *const usize).read();
        let shortened = scene(table, id).is_some_and(|scene| shorten(scene, &NAMES));
        release(at(LOCK));
        shortened
    };
    if shortened {
        WAITING.store(false, Ordering::Release);
        tracing::info!("faster startup: camera flight left out");
    }
}

/// # Safety
/// `command` is null or the title's record of a script call.
unsafe fn first_argument(command: *const Command) -> Option<u32> {
    // SAFETY: by contract.
    let command = unsafe { command.as_ref() }?;
    // SAFETY: the record holds `count` arguments.
    (command.count >= 1 && !command.arguments.is_null()).then(|| unsafe { *command.arguments } as u32)
}

fn remember(names: &[AtomicU32], name: u32) {
    for place in names {
        match place.compare_exchange(0, name, Ordering::Relaxed, Ordering::Relaxed) {
            Err(other) if other != name => {}
            _ => return,
        }
    }
}

/// The scene with this id in the title's table.
///
/// # Safety
/// `table` is 0 or a table of scenes that nobody changes meanwhile.
unsafe fn scene(table: usize, id: u32) -> Option<usize> {
    if table == 0 {
        return None;
    }
    // SAFETY: by contract, here and for each group the table counts.
    let (groups, first) =
        unsafe { (((table + GROUPS) as *const u32).read(), ((table + FIRST_GROUP) as *const usize).read()) };
    if first == 0 {
        return None;
    }
    (0..groups as usize)
        .flat_map(|group| (0..PLACES).map(move |place| (first + group * GROUP_BYTES, place)))
        .find_map(|(group, place)| {
            // SAFETY: as above.
            unsafe {
                let pair = group + PLACES + place * 16;
                (((group + place) as *const u8).read() < 0x80 && (pair as *const u32).read() == id)
                    .then(|| ((pair + 8) as *const usize).read())
            }
        })
        .filter(|&scene| scene != 0)
}

/// Gives the scene almost no length, if it is one of `names` and its length is known by now.
///
/// # Safety
/// `scene` is a scene of the title that stays alive meanwhile.
unsafe fn shorten(scene: usize, names: &[AtomicU32]) -> bool {
    // SAFETY: by contract.
    let (name, length) = unsafe { (((scene + NAME) as *const u32).read(), ((scene + LENGTH) as *const f32).read()) };
    let flight = name != 0 && names.iter().any(|known| known.load(Ordering::Relaxed) == name);
    if !flight || !(length > 0.5 && length < 60.0) {
        return false;
    }
    // SAFETY: as above. The title reads the length anew each frame.
    unsafe { ((scene + LENGTH) as *mut f32).write(NO_TIME) };
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_scene(name: u32, length: f32) -> Vec<u64> {
        let mut scene = vec![0u64; 0x500 / 8];
        let at = scene.as_mut_ptr() as usize;
        // SAFETY: inside the buffer.
        unsafe {
            ((at + NAME) as *mut u32).write(name);
            ((at + LENGTH) as *mut f32).write(length);
        }
        scene
    }

    fn length(scene: &[u64]) -> f32 {
        // SAFETY: inside the buffer.
        unsafe { ((scene.as_ptr() as usize + LENGTH) as *const f32).read() }
    }

    fn names(known: &[u32]) -> [AtomicU32; 8] {
        let names = [const { AtomicU32::new(0) }; 8];
        known.iter().for_each(|&name| remember(&names, name));
        names
    }

    #[test]
    fn a_scene_is_found_in_a_later_group_and_never_in_an_empty_place() {
        let mut groups = vec![0u64; 2 * GROUP_BYTES / 8];
        let first = groups.as_mut_ptr() as usize;
        // SAFETY: both groups are in the buffer.
        unsafe {
            std::ptr::write_bytes(first as *mut u8, 0x80, PLACES);
            std::ptr::write_bytes((first + GROUP_BYTES) as *mut u8, 0x80, PLACES);
            // Left behind in an empty place.
            ((first + PLACES + 3 * 16) as *mut u32).write(7);
            ((first + PLACES + 3 * 16 + 8) as *mut usize).write(0xbad);
            let group = first + GROUP_BYTES;
            ((group + 15) as *mut u8).write(0x11);
            ((group + PLACES + 15 * 16) as *mut u32).write(7);
            ((group + PLACES + 15 * 16 + 8) as *mut usize).write(0x1234);
        }
        let mut table = [0u64; 3];
        table[GROUPS / 8] = 2;
        table[FIRST_GROUP / 8] = first as u64;
        let table = table.as_ptr() as usize;
        // SAFETY: a table of ours in the title's layout.
        unsafe {
            assert_eq!(scene(table, 7), Some(0x1234));
            assert_eq!(scene(table, 8), None);
            assert_eq!(scene(0, 7), None);
        }
    }

    #[test]
    fn only_a_scene_made_for_coming_back_is_shortened() {
        let known = names(&[5, 9]);
        for (name, before, after) in [(9, 8.5, NO_TIME), (6, 8.5, 8.5), (0, 8.5, 8.5), (9, 0.0, 0.0), (9, 90.0, 90.0)] {
            let scene = a_scene(name, before);
            // SAFETY: a scene of ours.
            let done = unsafe { shorten(scene.as_ptr() as usize, &known) };
            assert_eq!((done, length(&scene)), (before != after, after), "{name} {before}");
        }
    }

    #[test]
    fn names_beyond_the_room_are_dropped_and_none_is_kept_twice() {
        let known = names(&[1, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(known.map(AtomicU32::into_inner), [1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn a_call_without_arguments_has_no_name() {
        let arguments = [0xffff_ffff_0000_0005u64];
        let mut command = Command { arguments: arguments.as_ptr(), _results: std::ptr::null_mut(), count: 1 };
        // SAFETY: a record of ours.
        unsafe {
            assert_eq!(first_argument(&command), Some(5));
            command.count = 0;
            assert_eq!(first_argument(&command), None);
            assert_eq!(first_argument(std::ptr::null()), None);
        }
    }
}
