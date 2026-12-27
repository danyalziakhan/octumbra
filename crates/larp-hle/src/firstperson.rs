//! The title's first-person view, which no control of its reaches
//! (`larp_game::hooks::FirstPerson`): the settings' `first_person`, its
//! row of the menu, or F7.
//!
//! The title's own test for that view is true when its view mode is 2; its
//! camera selector then picks the first-person camera. While the option is
//! on, the mode is kept at 2 from the selector's entry ([`selecting`]),
//! which runs on the title's camera thread; switched off, the value found
//! there is put back. A short black cut, as when the title changes view.
//! The hook: `apps/larp` `hooks.rs` `first_person`.
//!
//! The choice "In vehicles" is after Vodka Continued (ClemEsBot1, abb7701c, GPL-3.0-or-later).

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering};

const FIRST_PERSON: u32 = 2;

/// The option's choices, with its values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum View {
    Off = 0,
    Everywhere = 1,
    Vehicles = 2,
}

impl View {
    fn from_code(code: u8) -> Self {
        match code {
            1 => Self::Everywhere,
            2 => Self::Vehicles,
            _ => Self::Off,
        }
    }
}

static VIEW: AtomicU8 = AtomicU8::new(View::Off as u8);
/// The last view that was not off, for F7.
static LAST: AtomicU8 = AtomicU8::new(View::Everywhere as u8);
/// The title's image, once the selector is hooked.
static BASE: AtomicUsize = AtomicUsize::new(0);
/// Whether the player was in a vehicle when that could last be told.
static ABOARD: AtomicBool = AtomicBool::new(false);
/// The mode is ours, and what the title's was.
static HELD: AtomicBool = AtomicBool::new(false);
static SAVED: AtomicU32 = AtomicU32::new(0);

/// The option's value (`crate::settings`).
pub fn set(value: Option<f64>) {
    let view = View::from_code(value.unwrap_or(0.0) as u8);
    if view != View::Off {
        LAST.store(view as u8, Ordering::Relaxed);
    }
    VIEW.store(view as u8, Ordering::Release);
}

/// What F7 switches to: off, or the view it was before.
pub fn toggled() -> View {
    match View::from_code(VIEW.load(Ordering::Acquire)) {
        View::Off => View::from_code(LAST.load(Ordering::Relaxed)),
        _ => View::Off,
    }
}

/// Whether the option asks for first person right now.
pub fn on() -> bool {
    match View::from_code(VIEW.load(Ordering::Acquire)) {
        View::Off => false,
        View::Everywhere => true,
        View::Vehicles => ABOARD.load(Ordering::Relaxed),
    }
}

/// The camera selector of the image at `base` is hooked. Only for a build whose
/// player and vehicle data [`crate::vehicle`] knows.
pub fn hooked(base: usize) {
    BASE.store(base, Ordering::Release);
}

/// At the entry of the title's camera selector: the view mode at `mode`
/// is made first person while the option asks for it, and the title's own again
/// once it does not.
///
/// # Safety
/// `mode` is the title's view mode, readable and writable, on the thread
/// that selects the camera.
pub unsafe fn selecting(mode: *mut u32) {
    if VIEW.load(Ordering::Acquire) == View::Vehicles as u8 {
        // SAFETY: `BASE` is 0 or the hooked image (`hooked`).
        let aboard = unsafe { crate::vehicle::aboard(BASE.load(Ordering::Acquire)) };
        // The answer stays through a pause or a loading screen, where it cannot be told.
        if let Some(aboard) = aboard {
            ABOARD.store(aboard, Ordering::Relaxed);
        }
    }
    let first_person = on();
    larp_gpu::framewarp::set_first_person(first_person);
    // SAFETY: the caller's.
    unsafe { hold(mode, first_person) };
}

/// # Safety
/// As for [`selecting`].
unsafe fn hold(mode: *mut u32, first_person: bool) {
    // SAFETY: the caller's view mode.
    let now = unsafe { mode.read_unaligned() };
    if first_person {
        if now != FIRST_PERSON {
            // Kept anew when the title sets a mode of its own meanwhile.
            SAVED.store(now, Ordering::Relaxed);
            HELD.store(true, Ordering::Relaxed);
            // SAFETY: as above.
            unsafe { mode.write_unaligned(FIRST_PERSON) };
        }
    } else if HELD.swap(false, Ordering::Relaxed) && now == FIRST_PERSON {
        // SAFETY: as above.
        unsafe { mode.write_unaligned(SAVED.load(Ordering::Relaxed)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mode after one look of the selector.
    fn held(mode: &mut u32, first_person: bool) -> u32 {
        // SAFETY: a u32 of the test's own.
        unsafe { hold(mode, first_person) };
        *mode
    }

    // One test, as its parts share the state of the module.
    #[test]
    fn holds_first_person_gives_the_titles_mode_back_and_f7_remembers_the_view() {
        let mut mode = 1u32;
        assert_eq!(held(&mut mode, false), 1);
        assert_eq!(held(&mut mode, true), FIRST_PERSON);
        // Held: a second look does not take 2 for the title's mode.
        assert_eq!(held(&mut mode, true), FIRST_PERSON);
        assert_eq!(held(&mut mode, false), 1);
        assert_eq!(held(&mut mode, false), 1);

        // A mode the title sets while ours is held is the one it gets back.
        assert_eq!(held(&mut mode, true), FIRST_PERSON);
        mode = 0;
        assert_eq!(held(&mut mode, true), FIRST_PERSON);
        assert_eq!(held(&mut mode, false), 0);
        // One it sets just before the release stays.
        assert_eq!(held(&mut mode, true), FIRST_PERSON);
        mode = 1;
        assert_eq!(held(&mut mode, false), 1);

        set(Some(2.0));
        assert_eq!(toggled(), View::Off);
        // Off by F7 or in a menu: both remember the view.
        set(Some(0.0));
        assert_eq!(toggled(), View::Vehicles);
        set(Some(1.0));
        assert!(on());
        set(None);
        assert!(!on());
        assert_eq!(toggled(), View::Everywhere);

        // In vehicles follows the last answer, and keeps it with no title to ask.
        set(Some(2.0));
        for aboard in [true, false] {
            ABOARD.store(aboard, Ordering::Relaxed);
            // SAFETY: a u32 of the test's own, and no image.
            unsafe { selecting(&mut mode) };
            assert_eq!((on(), mode), (aboard, if aboard { FIRST_PERSON } else { 1 }));
        }
        set(None);
    }
}
