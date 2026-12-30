//! The play log records lamp and sun shadows and heap use, in every build.
//! All lines begin with `play log:`.
//!
//! A thread of its own wakes once a second and reads values that are kept anyway. It never waits
//! for the list of pipelines. It keeps normal priority, because a low-priority thread could be
//! set aside while holding a lock the game needs.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Duration;

use crate::hostmem::Place;

/// Frames shown so far.
pub fn frames() -> u64 {
    crate::queue::presented()
}

/// The card's memory in use, in MB.
pub fn card_mb() -> u64 {
    crate::cardmem::figures().map_or(0, |f| f.used >> 20)
}

/// Seconds between two lines. The lamps are read every second.
const EVERY: u32 = 10;
/// Seconds between two checks for newly used programs.
const LOOK: u32 = 60;
/// Seconds of drawing the world before the title's textures are listed, once.
const LIST: u32 = 180;

/// Growth of the card's memory in no pool that gets a line.
const STEP: u64 = 8 << 20;

/// Compute programs that show which shadow path runs, and candidates for a faster version.
pub(crate) const WATCHED: [(&str, &str); 33] = [
    ("bc76c37f9fa3672b", "lamp masks"),
    ("0a5ecfee6b79e13b", "lamp masks, hair only"),
    ("2889c21328c69e58", "lamp masks, hair in screen space"),
    ("888af37a584acf98", "lamp masks, hair only in screen space"),
    ("12b0005a30bc18a9", "lamp masks, ray traced"),
    ("04e36794ef6fdf63", "lamp denoiser A"),
    ("a7ea75e2653e54d1", "lamp denoiser B"),
    ("1963cfb471a3cf19", "lamp denoiser C"),
    ("0ea6fac38d096770", "lamp denoiser D"),
    ("b1eb5db361c10621", "lamp ray tracing filter A"),
    ("c07823591d4c66c0", "lamp ray tracing filter B"),
    ("2620618869072a85", "ray tracing classifier"),
    ("b0f711280e298008", "distant lamps, ray traced"),
    ("9991e29feaa26e3e", "sun tile classifier"),
    ("804b342cb4b9d1e9", "sun tiles, misc"),
    ("240cb516c1af0bc3", "sun hair"),
    ("1d44a723bdebbf27", "sun hair, alpha"),
    ("b4b0427232707598", "sun hair, PPPC"),
    ("abd7a22106898c66", "sun hair, alpha PPPC"),
    ("a1b20bc47e3c9597", "sun rays at Low A"),
    ("17829ac71aab4e8d", "sun rays at Low B"),
    ("e8c962358d862e3f", "sun rays at Low C"),
    ("afeea48bbb9913ad", "sun rays at Low D"),
    ("ffd9788ba9fec033", "sun rays above Low, 1/2"),
    ("693d1d787d4a22eb", "sun rays above Low, 1/4"),
    ("7ec122fc9eedf367", "sun rays above Low, 1/8"),
    ("191ecaed66eea3b1", "sun 191e"),
    ("02737aba304c298a", "candidate 0273"),
    ("a1bf269d5b19f025", "candidate a1bf"),
    ("0f9382de73901605", "candidate 0f93"),
    ("f76abe011ea678b3", "candidate f76a"),
    ("ca91c1392fd098a4", "candidate ca91"),
    ("d5f6125b52723fc9", "candidate d5f6"),
];

/// Starts the log. `lamps` is where a known build counts its lamps by shadow map size,
/// as four `u32`. `each_second` is called on the log's thread.
///
/// # Safety
/// `lamps` is aligned and readable, 16 bytes, for as long as the process runs.
pub unsafe fn start(lamps: Option<usize>, each_second: fn()) {
    let made = std::thread::Builder::new().name("octumbra play log".into()).spawn(move || {
        // SAFETY: as this function's contract.
        unsafe { run(lamps, each_second) }
    });
    if let Err(e) = made {
        tracing::warn!("play log: not started: {e}");
    }
}

/// # Safety
/// As [`start`].
unsafe fn run(lamps: Option<usize>, each_second: fn()) {
    let mut programs = crate::pipeline::headroom::Watch::new(WATCHED.iter().map(|(hash, _)| *hash));
    let mut seen: Vec<[u32; 4]> = Vec::new();
    let mut released = 0;
    let mut world = 0;
    let mut outside = Outside::default();
    for second in 1u32.. {
        std::thread::sleep(Duration::from_secs(1));
        each_second();
        if let Some(at) = lamps {
            // SAFETY: four aligned counts of the title's ([`start`]). It may be writing them.
            seen.push(std::array::from_fn(|i| unsafe { &*(at as *const AtomicU32).add(i) }.load(Relaxed)));
        }
        if let Some(grown) = in_no_pool().and_then(|bytes| outside.look(bytes)) {
            let [allocators, allocators_released] = crate::allocators::alive_and_released();
            tracing::info!(
                in_no_pool_mb = outside.told >> 20,
                grown_mb = grown >> 20,
                graphics_pipelines_drawn = ?crate::pipeline::headroom::drawn_so_far(),
                allocators,
                allocators_released,
                "play log: card memory in no pool grew"
            );
        }
        if world < LIST && crate::draw::world_drawn_for().is_some() {
            world += 1;
            if world == LIST {
                crate::resource::inventory::log();
            }
        }
        let twins = crate::resource::inventory::twins_named(second);
        if !second.is_multiple_of(EVERY) {
            continue;
        }
        let [made_mb, now_mb, last_10s_mb, last_60s_mb] = twins.map(|bytes| bytes >> 20);
        tracing::info!(made_mb, now_mb, last_10s_mb, last_60s_mb, "play log: depth twins named by a list");
        if second.is_multiple_of(LOOK) {
            for (i, frame) in programs.first_uses() {
                let (hash, what) = WATCHED[i];
                tracing::info!(hash, frame, "play log: program in use since the frame given: {what}");
            }
        }
        let now = crate::heaps::released();
        tracing::info!(
            lamps = %lamps_text(&seen),
            heaps_released = now - released,
            "play log: lamps by shadow map size (0 to 3, 3 the largest; each second's look); heaps given back since the last line"
        );
        released = now;
        seen.clear();
        if let Some([all, repeated]) = crate::pieces::repeated_bytes() {
            tracing::info!(all_mb = all >> 20, repeated_mb = repeated >> 20, "play log: streamed geometry held more than once");
        }
        if let Some(bytes) = crate::pieces::occupied_bytes() {
            let [used_mb, blocks_512k_mb, blocks_1m_mb, blocks_2m_mb] = bytes.map(|bytes| bytes >> 20);
            tracing::info!(
                used_mb,
                blocks_512k_mb,
                blocks_1m_mb,
                blocks_2m_mb,
                "play log: streamed geometry in shared buffers, and the blocks of each size it touches"
            );
        }
    }
}

/// The card's memory in use that no pool counts. The use is the last one the game asked for.
fn in_no_pool() -> Option<u64> {
    let [_, used] = crate::host::card_memory_seen()?;
    Some(used.saturating_sub(crate::hostmem::now().total(Place::Card)))
}

/// Finds lasting changes. The use and the pools are read at different moments, so a single
/// look can be off. Growth goes by the lowest of three, a fall by the highest.
#[derive(Default)]
struct Outside {
    last: [u64; 3],
    told: u64,
}

impl Outside {
    /// The growth since the last time this gave any, or since a lasting fall behind that.
    fn look(&mut self, bytes: u64) -> Option<u64> {
        self.last.rotate_left(1);
        self.last[2] = bytes;
        let [low, high] = [self.last.into_iter().min()?, self.last.into_iter().max()?];
        if high + STEP <= self.told {
            self.told = high;
        }
        let grown = low.checked_sub(self.told).filter(|&grown| grown >= STEP)?;
        self.told = low;
        Some(grown)
    }
}

fn lamps_text(seen: &[[u32; 4]]) -> String {
    if seen.is_empty() {
        return "not known".into();
    }
    seen.iter().map(|[a, b, c, d]| format!("{a}/{b}/{c}/{d}")).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_watched_program_is_a_hash_listed_once() {
        for (i, (hash, what)) in WATCHED.iter().enumerate() {
            assert!(hash.len() == 16 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')), "{hash}");
            assert!(WATCHED[i + 1..].iter().all(|(h, w)| h != hash && w != what), "{hash}");
        }
    }

    #[test]
    fn growth_that_lasts_gets_a_line_also_after_a_fall() {
        let mut outside = Outside::default();
        let looks = [100, 100, 100, 130, 100, 124, 125, 124, 107, 124, 124, 124, 50, 50, 50, 74, 74, 74]
            .map(|mb| outside.look(mb << 20));
        let grown = [(2, 100), (7, 24), (17, 24)];
        for (i, look) in looks.into_iter().enumerate() {
            assert_eq!(look, grown.iter().find(|(at, _)| *at == i).map(|(_, mb)| mb << 20), "{i}");
        }
    }

    #[test]
    fn the_lamps_are_listed_look_by_look() {
        assert_eq!(lamps_text(&[]), "not known");
        assert_eq!(lamps_text(&[[1, 2, 3, 4], [0, 0, 9, 2]]), "1/2/3/4 0/0/9/2");
    }
}
