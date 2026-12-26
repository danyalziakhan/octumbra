//! Lets the pause menu map zoom farther out and closer in.
//! Settings `map_zoom_out` and `map_zoom_in`, variables `LARP_MAP_ZOOM_OUT` and `LARP_MAP_ZOOM_IN`.
//!
//! Image offsets are for title version 1.0.2.1. The map's layout file fills fields of its camera. The
//! title's own table names them (+0x6851aa3). Two functions of the camera read them once, before the map
//! is shown. This changes the fields right before, and only for a camera with the pause map's limit.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use larp_loader::callhook::{self, Regs};

/// Takes the field of view. `push rsi; sub rsp, 20h`.
const SET_UP: (usize, &[u8]) = (0x22c_94e0, &[0x56, 0x48, 0x83, 0xec, 0x20]);
/// Works out the smallest zoom for the size of the view. `push rsi; push rdi; sub rsp, 48h`.
const SET_LIMIT: (usize, &[u8]) = (0x22c_97c0, &[0x56, 0x57, 0x48, 0x83, 0xec, 0x48]);

/// `ZoomMin` and `IsometricZoomMin`: offset and the title's value.
const FARTHEST: [(usize, f32); 2] = [(0x39c, 0.04), (0x44c, 0.04)];
/// `IsometricCameraFoV` in degrees.
const FIELD_OF_VIEW: (usize, f32) = (0x420, 14.0);
/// `ZoomMax`, and the limit that replaces it while the flag at 0x3cc is set.
const CLOSEST: [usize; 2] = [0x3a0, 0x3d0];

/// The limits last written to [`CLOSEST`]. The title's own values are not known here.
static WRITTEN: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

/// Installs the hooks if a limit is changed.
///
/// # Safety
/// `base` is the mapped image of title version 1.0.2.1, and no title code runs yet.
pub unsafe fn install(base: usize) {
    let [out, closer] = larp_hle::settings::map_zoom();
    if out <= 1.0 && closer <= 1.0 {
        return;
    }
    for (rva, entry) in [SET_UP, SET_LIMIT] {
        // SAFETY: the offsets are for this exact image and `hook_entry` compares the bytes.
        if let Err(e) = unsafe { callhook::hook_entry(base + rva, entry, before) } {
            tracing::warn!("hook: map zoom: title+{rva:#x} not placed: {e}; the map may keep its own limits");
            return;
        }
    }
    tracing::info!(out, closer, "hook: map zoom: placed");
}

unsafe extern "C" fn before(regs: *mut Regs) {
    static SAID: AtomicBool = AtomicBool::new(false);
    let [out, closer] = larp_hle::settings::map_zoom();
    // SAFETY: `rcx` is the map's camera in both functions, and the fields are its own floats.
    let changed = unsafe { change((*regs).rcx as usize, out, closer, &WRITTEN) };
    if changed && !SAID.swap(true, Ordering::Relaxed) {
        let closest = [0, 1].map(|i| f32::from_bits(WRITTEN[i].load(Ordering::Relaxed)));
        tracing::info!(?closest, "map zoom: the map's limits are changed");
    }
}

/// # Safety
/// `camera` is an object with a float at each offset above.
unsafe fn change(camera: usize, out: f32, closer: f32, written: &[AtomicU32; 2]) -> bool {
    let is = |value: f32, other: f32| (value - other).abs() < 1e-4;
    let field = |offset: usize| (camera + offset) as *mut f32;
    // SAFETY: by contract, here and below.
    let farthest = unsafe { field(FARTHEST[0].0).read() };
    if !is(farthest, FARTHEST[0].1) && !is(farthest, FARTHEST[0].1 / out) {
        return false;
    }
    let mut changed = false;
    let fields = FARTHEST.map(|(offset, title)| (offset, title, title / out));
    for (offset, title, ours) in fields.into_iter().chain([(FIELD_OF_VIEW.0, FIELD_OF_VIEW.1, FIELD_OF_VIEW.1 * out)]) {
        unsafe {
            if out > 1.0 && is(field(offset).read(), title) {
                field(offset).write(ours);
                changed = true;
            }
        }
    }
    for (offset, written) in CLOSEST.into_iter().zip(written) {
        unsafe {
            let now = field(offset).read();
            // Both functions come here, so a limit that is ours stays.
            if closer > 1.0 && now.is_finite() && now > 0.0 && now.to_bits() != written.load(Ordering::Relaxed) {
                field(offset).write(now * closer);
                written.store((now * closer).to_bits(), Ordering::Relaxed);
                changed = true;
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(values: [f32; 5]) -> Vec<f32> {
        let mut camera = vec![7.0f32; 0x480 / 4];
        for (offset, value) in [0x39c, 0x44c, 0x420, 0x3a0, 0x3d0].into_iter().zip(values) {
            camera[offset / 4] = value;
        }
        camera
    }

    #[test]
    fn each_limit_is_changed_once_and_again_after_the_title_sets_it_anew() {
        let written = [const { AtomicU32::new(0) }; 2];
        let title = [0.04, 0.04, 14.0, 1.0, 6.5];
        for _ in 0..2 {
            let mut map = camera(title);
            let at = map.as_mut_ptr() as usize;
            // SAFETY: a buffer of ours that covers every field.
            unsafe {
                assert!(change(at, 2.0, 1.5, &written));
                assert!(!change(at, 2.0, 1.5, &written));
            }
            assert_eq!(map, camera([0.02, 0.02, 28.0, 1.5, 9.75]));
        }
    }

    #[test]
    fn a_direction_at_one_keeps_the_titles_limits() {
        let title = [0.04, 0.04, 14.0, 1.0, 6.5];
        for (out, closer, expected) in [
            (1.0, 1.0, title),
            (2.0, 1.0, [0.02, 0.02, 28.0, 1.0, 6.5]),
            (1.0, 2.0, [0.04, 0.04, 14.0, 2.0, 13.0]),
        ] {
            let mut map = camera(title);
            // SAFETY: as above.
            let changed = unsafe { change(map.as_mut_ptr() as usize, out, closer, &[const { AtomicU32::new(0) }; 2]) };
            assert_eq!(changed, expected != title);
            assert_eq!(map, camera(expected));
        }
    }

    #[test]
    fn a_camera_with_other_limits_is_left_alone() {
        let other = [0.1, 0.04, 14.0, 1.0, 6.5];
        let mut map = camera(other);
        // SAFETY: as above.
        assert!(!unsafe { change(map.as_mut_ptr() as usize, 2.0, 2.0, &[const { AtomicU32::new(0) }; 2]) });
        assert_eq!(map, camera(other));
    }
}
