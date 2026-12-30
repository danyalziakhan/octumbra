//! Two functions of the title's, with the same results for less work (Series 1.0.2.1).
//!
//! 1. Frame memory (+0x31e30). The title works out the alignment and the offset with 64-bit divisions
//!    between reading the pool's mark and exchanging it. Every thread that asks meanwhile has to start again.
//!    With alignments that are powers of two, a mask gives the same offset. All else goes to the title's own.
//! 2. Context reset (+0x4da9ec0). It looks at 2,248 slots one at a time, and nearly all are empty.
//!    16 at a time are skipped here where all are.
//!
//! Both ideas were first used by larp-more-better and Tequila (GPL-3.0-or-later).

use std::arch::x86_64::{__m256i, _mm256_loadu_si256, _mm256_or_si256, _mm256_testz_si256};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

const ROOM: usize = 0x3_1e30;
/// `push r15; push r14; push r13`.
const ROOM_ENTRY: [u8; 6] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55];
const ALIGNMENTS: usize = 0x620_85c0;
/// By pool: the bytes in front of the buffer, its address, and the mark (front below, back above).
const BIAS: usize = 0x77a_e2a0;
const BASES: usize = 0x77a_e310;
const BUFFERS: usize = 0x77a_e1d0;
const MARKS: usize = 0x77a_e340;

const RESET: usize = 0x4da_9ec0;
/// `push rsi; push rdi; sub rsp,0x28; mov rsi,rcx; call <clear>; mov edi,0xdb40`.
const RESET_ENTRY: [u8; 19] = [
    0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x89, 0xce, 0xe8, 0x42, 0x0b, 0x0e, 0x00, 0xbf, 0x40, 0xdb, 0x00, 0x00,
];
const CLEAR: usize = 0x4e8_aa10;
const LET_GO: usize = 0x4da_9f50;
const SLOTS: std::ops::Range<usize> = 0xdb40..0x1_2180;

static BASE: AtomicUsize = AtomicUsize::new(0);
static ROOM_ORIGINAL: AtomicUsize = AtomicUsize::new(0);

type Room = extern "win64" fn(u64, u64, u64, u64, u64) -> u64;
type LetGo = extern "win64" fn(usize, u64);

/// The offset and the new mark for `size` bytes, or `None` when the pool is full.
/// `ahead` is what the title adds to an offset before it aligns it, `align` a power of two.
#[inline(always)]
fn taken(mark: u64, size: u32, from_back: bool, ahead: u64, align: u64) -> Option<(u32, u64)> {
    let (front, back) = (mark as u32, (mark >> 32) as u32);
    if from_back {
        let top = back.wrapping_sub(size) & 0xffff_ff80;
        let at = top.wrapping_sub((u64::from(top).wrapping_add(ahead) & (align - 1)) as u32);
        (front as i32 <= at as i32).then(|| (at, (front as i32 as i64 as u64) | u64::from(at) << 32))
    } else {
        let at = front.wrapping_add((u64::from(front).wrapping_add(ahead).wrapping_neg() & (align - 1)) as u32);
        let end = at.wrapping_add(size);
        (end as i32 <= back as i32).then(|| (at, (end as i32 as i64 as u64) | u64::from(back) << 32))
    }
}

extern "win64" fn room(size: u64, from_back: u64, class: u64, align: u64, pool: u64) -> u64 {
    let base = BASE.load(Ordering::Relaxed);
    let index = pool as u32 as usize;
    // SAFETY: the tables the title's function reads with the same indexes.
    unsafe {
        let own = *((base + ALIGNMENTS + class as u32 as usize * 8) as *const u64);
        if own.is_power_of_two() && align.is_power_of_two() {
            let address = (base + BASES + index * 8) as *const u64;
            let ahead = u64::from(*((base + BIAS + index * 4) as *const u32))
                .wrapping_add(address.read_volatile())
                .wrapping_sub(*((base + BUFFERS + index * 24) as *const u64));
            let marks = &*((base + MARKS + index * 8) as *const AtomicU64);
            let mut mark = marks.load(Ordering::Relaxed);
            while let Some((at, next)) = taken(mark, size as u32, from_back as u8 != 0, ahead, own.max(align)) {
                match marks.compare_exchange(mark, next, Ordering::SeqCst, Ordering::Relaxed) {
                    // Read again behind the exchange, as the title does: the mark may be of a new buffer.
                    Ok(_) => return u64::from(at).wrapping_add(address.read_volatile()),
                    Err(now) => mark = now,
                }
            }
        }
        // SAFETY: the title's function. The detour stored it before any title code ran.
        let original: Room = std::mem::transmute(ROOM_ORIGINAL.load(Ordering::Relaxed));
        original(size, from_back, class, align, pool)
    }
}

/// Hands each slot that holds something to `let_go` and empties it, in order. A call may fill later slots.
///
/// # Safety
/// `SLOTS` lie in live memory behind `context`, and the processor has AVX2.
#[target_feature(enable = "avx2")]
unsafe fn empty_slots(context: usize, let_go: LetGo) {
    for block in SLOTS.step_by(128) {
        let end = (block + 128).min(SLOTS.end);
        // SAFETY: inside the slots, by the caller's promise.
        unsafe {
            if end - block == 128 {
                let at = |i: usize| _mm256_loadu_si256((context + block + i * 32) as *const __m256i);
                let any = _mm256_or_si256(_mm256_or_si256(at(0), at(1)), _mm256_or_si256(at(2), at(3)));
                if _mm256_testz_si256(any, any) == 1 {
                    continue;
                }
            }
            for slot in (block..end).step_by(8) {
                let slot = (context + slot) as *mut u64;
                let held = slot.read_volatile();
                if held != 0 {
                    let_go(context, held);
                    slot.write_volatile(0);
                }
            }
        }
    }
}

extern "win64" fn reset(context: usize) {
    let base = BASE.load(Ordering::Relaxed);
    // SAFETY: the two functions the title calls here, with its own context. Placed only with AVX2.
    unsafe {
        let clear: extern "win64" fn(usize) = std::mem::transmute(base + CLEAR);
        let let_go: LetGo = std::mem::transmute(base + LET_GO);
        clear(context);
        empty_slots(context, let_go);
    }
}

/// Places both. Where the title's bytes are others, its own function stays.
///
/// # Safety
/// `base` is the mapped image of the retail title, and no title code runs yet.
pub unsafe fn install(base: usize) {
    BASE.store(base, Ordering::Relaxed);
    // SAFETY: the caller's promise. Both compare the entry first and have the functions' signatures.
    let (room, reset) = unsafe {
        (
            larp_loader::detour(base + ROOM, &ROOM_ENTRY, &[], room as *const () as usize, &ROOM_ORIGINAL).is_ok(),
            std::arch::is_x86_feature_detected!("avx2")
                && larp_loader::replace(base + RESET, &RESET_ENTRY, reset as *const () as usize).is_ok(),
        )
    };
    tracing::info!(room, reset, "title: frame memory and context resets with less work");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn random(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    }

    /// The title's own arithmetic (+0x55b0890, +0x55b0c00 and the code around their calls).
    fn title(mark: u64, size: u32, from_back: bool, ahead: u64, align: u64) -> Option<(u32, u64)> {
        let (front, back) = (mark as u32, (mark >> 32) as u32);
        if from_back {
            let off = u64::from(back.wrapping_sub(size) & 0xffff_ff80);
            let at = off.wrapping_sub(ahead.wrapping_add(off) % align) as u32;
            (front as i32 <= at as i32).then(|| (at, (front as i32 as i64 as u64) | u64::from(at) << 32))
        } else {
            let (off, sum) = (u64::from(front), ahead.wrapping_add(u64::from(front)));
            let at = if sum % align == 0 {
                off
            } else {
                align.wrapping_add(off).wrapping_sub(1).wrapping_sub(align.wrapping_add(sum).wrapping_sub(1) % align)
            } as u32;
            let end = at.wrapping_add(size);
            (end as i32 <= back as i32).then(|| (at, (end as i32 as i64 as u64) | (mark & 0xffff_ffff_0000_0000)))
        }
    }

    #[test]
    fn the_mask_takes_the_same_place_as_the_divisions() {
        let mut seed = 0x9e37_79b9_7f4a_7c15;
        let mut full = 0;
        for _ in 0..200_000 {
            let mark = (random(&mut seed) & 0x7fff_ff80) << 32 | random(&mut seed) & 0x7fff_ffff;
            let size = random(&mut seed) as u32 % 70_000;
            let (back, ahead, align) = (seed >> 40 & 1 != 0, random(&mut seed) >> 20, 1 << (random(&mut seed) % 17));
            let want = title(mark, size, back, ahead, align);
            assert_eq!(taken(mark, size, back, ahead, align), want);
            full += u32::from(want.is_none());
        }
        assert!((1_000..199_000).contains(&full));
    }

    thread_local!(static SEEN: std::cell::RefCell<Vec<u64>> = const { std::cell::RefCell::new(Vec::new()) });

    /// Notes the value. An odd one fills the slot it names, as a call of the title's may.
    extern "win64" fn note(context: usize, held: u64) {
        SEEN.with_borrow_mut(|s| s.push(held));
        if held & 1 != 0 {
            // SAFETY: a slot of the test's own memory.
            unsafe { ((context + (held >> 1) as usize) as *mut u64).write_volatile(0x1000) };
        }
    }

    #[test]
    fn skipped_blocks_leave_out_no_slot_and_keep_the_order() {
        if !std::arch::is_x86_feature_detected!("avx2") {
            return;
        }
        let mut seed = 77;
        for round in 0..40u64 {
            let mut one = vec![0u64; SLOTS.end / 8 + 16];
            for slot in SLOTS.step_by(8) {
                if random(&mut seed) % [1, 5, 90, 2_000][round as usize % 4] == 0 {
                    one[slot / 8] = 2 + random(&mut seed) % 1000 * 2;
                }
            }
            let from = SLOTS.start + 8 * (random(&mut seed) % 2_000) as usize;
            one[from / 8] = ((from + 8 * (1 + random(&mut seed) % 40) as usize) as u64) << 1 | 1;
            (one[SLOTS.start / 8 - 1], one[SLOTS.end / 8]) = (6, 8);
            let mut all = one.clone();
            for slot in SLOTS.step_by(8) {
                let held = one[slot / 8];
                if held != 0 {
                    note(one.as_mut_ptr() as usize, held);
                    one[slot / 8] = 0;
                }
            }
            let want = SEEN.take();
            // SAFETY: the test's own memory, with AVX2.
            unsafe { empty_slots(all.as_mut_ptr() as usize, note) };
            assert_eq!((SEEN.take(), &all), (want, &one), "round {round}");
        }
    }
}
