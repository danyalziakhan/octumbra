//! Prompts of actions with a key of their own show that key. The title turns a control into icon numbers
//! in `ICONS`, and there the number of the key's cap takes the place of the button's. It is asked for each
//! time the title draws a prompt anew, so a key changed in F10 shows from then on.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use larp_loader::callhook;

use crate::modules::gameinput::mnk;

/// `(control, slot, icons, flag) -> count`.
const ICONS: usize = 0x01b4_e3d0;
const ICONS_BYTES: [u8; 9] = [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x48];
/// Its calls for the controls named in a text. The others feed animated and spoken prompts, which know only
/// the title's own numbers.
const SITES: [usize; 2] = [0x01d8_71ed, 0x022d_9ab9];
const MOST_ICONS: usize = 6;

static BASE: AtomicUsize = AtomicUsize::new(0);

#[repr(C)]
struct Icons {
    numbers: [u32; MOST_ICONS],
    count: u32,
}

/// Puts `key_icon` in place of the only icon that was added after the first `before`.
/// A control with several buttons keeps them.
fn replace(icons: &mut Icons, before: u32, key_icon: Option<u32>) -> bool {
    match (icons.numbers.get_mut(before as usize), key_icon) {
        (Some(number), Some(icon)) if icons.count == before + 1 => {
            *number = icon;
            true
        }
        _ => false,
    }
}

unsafe extern "win64" fn icons(control: u16, slot: u8, out: *mut Icons, flag: u8) -> u64 {
    let base = BASE.load(Ordering::Acquire);
    // SAFETY: the title's own record.
    let before = unsafe { (*out).count };
    // SAFETY: the call that this one replaced, with its arguments.
    let result = unsafe {
        let stock: extern "win64" fn(u16, u8, *mut Icons, u8) -> u64 = std::mem::transmute(base + ICONS);
        stock(control, slot, out, flag)
    };
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: the title is running, so its image is mapped.
        let Some(hash) = (unsafe { crate::native_actions::hash_of(base, control) }) else { return };
        let key = mnk::prompt_key(hash);
        if key == 0 {
            return;
        }
        // SAFETY: the title's own record, which it has just filled in.
        if replace(unsafe { &mut *out }, before, larp_game::prompts::hook::key_icon(key)) {
            note(hash);
        }
    });
    result
}

/// One line for each control, to see which one the title names in a hint.
fn note(hash: u32) {
    static SEEN: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen.contains(&hash) {
        seen.push(hash);
        tracing::info!(control = format_args!("{hash:#010x}"), "prompts: a hint shows the key of its action");
    }
}

/// # Safety
/// `base` is the mapped image of the build in `native_actions`, and no title code runs yet.
pub(crate) unsafe fn install(base: usize) {
    // SAFETY: the caller's mapped image.
    if unsafe { ((base + ICONS) as *const [u8; 9]).read() } != ICONS_BYTES {
        tracing::warn!("prompts: other code at {ICONS:#x}; hints keep the title's buttons");
        return;
    }
    BASE.store(base, Ordering::Release);
    for site in SITES {
        // SAFETY: the caller's promise. `icons` has the signature of `ICONS`, and the call is checked there.
        if let Err(error) = unsafe { callhook::replace_call(base + site, base + ICONS, icons as *const () as usize) } {
            tracing::warn!(%error, "prompts: some hints keep the title's buttons");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(numbers: &[u32]) -> Icons {
        let mut icons = Icons { numbers: [0; MOST_ICONS], count: numbers.len() as u32 };
        icons.numbers[..numbers.len()].copy_from_slice(numbers);
        icons
    }

    #[test]
    fn only_a_single_button_gives_way_to_the_key() {
        let mut one = record(&[16]);
        assert!(replace(&mut one, 0, Some(1078)));
        assert_eq!((one.numbers[0], one.count), (1078, 1));
        let mut after_another = record(&[37, 16]);
        assert!(replace(&mut after_another, 1, Some(1078)));
        assert_eq!(after_another.numbers[..2], [37, 1078]);
        for (numbers, before) in [(&[16, 25][..], 0), (&[16][..], 1), (&[][..], 0), (&[1, 2, 3, 4, 5, 6][..], 6)] {
            let mut icons = record(numbers);
            assert!(!replace(&mut icons, before, Some(1078)));
            assert_eq!(&icons.numbers[..numbers.len()], numbers);
        }
    }

    #[test]
    fn without_a_cap_the_titles_button_stays() {
        let mut icons = record(&[16]);
        assert!(!replace(&mut icons, 0, None));
        assert_eq!(icons.numbers[0], 16);
    }
}
