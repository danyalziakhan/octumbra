//! Opt-in `LARP_JOIN_WAKE=1`: sleeping job workers are woken when the title's main thread starts to wait
//! for a task graph.
//!
//! The title wakes one worker for each 16 units of pending work. Small jobs therefore stand in line behind
//! busy workers while others sleep, also when the main thread waits for them. Before that wait, this asks
//! the title's own wake routine for one worker for each queued job.
//!
//! No wake can get lost. A worker clears its flag with `xchg`, looks at its queue once more and only then
//! waits on its auto-reset event. The wake routine sets the event after each flag it sets, and the title
//! already calls it from several threads at once without a lock. A worker woken for nothing sleeps again.
//!
//! From larp-more-better (GPL-3.0-or-later), reduced to the wake itself. It also raised the main thread's
//! priority and hooked a second wait. Both are left out.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

use larp_loader::callhook::{self, Regs};

const KNOWN_BUILD: &str = "b99f876b74d4a77f";

/// Waits for a task graph and resets it: `push rsi; sub rsp, 0x20`. `rcx` is the graph.
const WAIT: usize = 0x0509_8940;
const WAIT_OLD: [u8; 5] = [0x56, 0x48, 0x83, 0xec, 0x20];
/// Where the wait of the title's world update returns to. Only the main thread makes that call.
const WORLD_WAIT_RETURN: usize = 0x0067_b779;
/// `wake(pool, workers)`: wakes sleeping workers until that many are awake.
const WAKE: usize = 0x04da_4240;
/// The title's pools for its jobs, 0x40 bytes each. The first one passes work on to the second.
const POOLS: usize = 0x071b_fd00;
const POOL_SIZE: usize = 0x40;

/// Offset, length and FNV-1a of the title's code that the reasoning above rests on: the wait, the wake, its
/// caller, the look at the queues, the worker's way to sleep, and the push.
const CODE: [(usize, usize, u64); 7] = [
    (WAIT, 97, 0xebac_855a_dd95_736f),
    (WAKE, 150, 0xcb37_03ec_74e3_f60d),
    (0x04da_4200, 60, 0x1822_a524_ebbb_52b9),
    (0x04d9_d9f0, 88, 0x7e92_3b57_483f_acd3),
    (0x04d9_da50, 81, 0x525a_87ec_3356_4deb),
    (0x0221_c381, 97, 0x7b80_8f41_4fc3_df45),
    (0x04da_41a0, 89, 0xbeeb_889c_b725_abed),
];

const LEVEL_SIZE: usize = 0x6008;
/// Entries in one level's queue.
const LEVEL_ENTRIES: u32 = 2048;

static BASE: AtomicUsize = AtomicUsize::new(0);
/// The main thread, known from its first world update on.
static MAIN: AtomicU32 = AtomicU32::new(0);

fn enabled(raw: Option<&str>) -> bool {
    raw.is_some_and(|v| v.trim() == "1")
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
}

/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(blake3_hex: &str, base: usize) {
    if !enabled(std::env::var("LARP_JOIN_WAKE").ok().as_deref())
        || !blake3_hex.to_ascii_lowercase().starts_with(KNOWN_BUILD)
    {
        return;
    }
    for (at, len, hash) in CODE {
        // SAFETY: inside the mapped image of the build checked above.
        if fnv1a(unsafe { std::slice::from_raw_parts((base + at) as *const u8, len) }) != hash {
            tracing::warn!("join wake: other code at {at:#x}; not installed");
            return;
        }
    }
    BASE.store(base, Relaxed);
    // SAFETY: as this function's contract. The wait begins with these two whole instructions.
    match unsafe { callhook::hook_entry(base + WAIT, &WAIT_OLD, before_wait) } {
        Ok(()) => tracing::info!("join wake: workers are woken when the main thread waits (LARP_JOIN_WAKE=1)"),
        Err(e) => tracing::warn!(error = ?e, "join wake: not installed"),
    }
}

/// # Safety
/// Called by the hook, with the registers of a call to the title's wait.
unsafe extern "C" fn before_wait(regs: *mut Regs) {
    let base = BASE.load(Relaxed);
    // SAFETY: the hook's saved registers.
    let (graph, back) = unsafe { ((*regs).rcx as usize, (*regs).ret as usize) };
    // SAFETY: no preconditions.
    let thread = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
    match MAIN.load(Relaxed) {
        0 if back == base + WORLD_WAIT_RETURN => MAIN.store(thread, Relaxed),
        main if main == thread => {}
        _ => return,
    }
    // SAFETY: the wait reads the same word first: 0 once the graph is done.
    if unsafe { word(graph + 0x48) } == 0 {
        return;
    }
    // SAFETY: the title has made its pools before its first world update, and never frees them.
    unsafe {
        for pool in [base + POOLS, base + POOLS + POOL_SIZE] {
            if let Some(awake) = wanted(pool) {
                let wake = std::mem::transmute::<usize, unsafe extern "C" fn(usize, u32)>(base + WAKE);
                wake(pool, awake);
            }
        }
    }
}

/// # Safety
/// `at` is a readable, aligned word.
unsafe fn word(at: usize) -> u32 {
    // SAFETY: the caller's promise. Other threads write these words.
    unsafe { (*(at as *const AtomicU32)).load(Relaxed) }
}

/// How many workers of `pool` should be awake: those that are, and one for each queued job. `None` where
/// that wakes nobody. The figures may be out of date at once, which wakes one too many or one too few.
///
/// # Safety
/// `pool` is a pool the title has made.
unsafe fn wanted(pool: usize) -> Option<u32> {
    // SAFETY: the caller's promise. The pool holds its workers at +0, its queues at +8, the number of
    // workers at +0x14 and its highest level at +0x18.
    unsafe {
        let (workers, levels) = (*(pool as *const usize), *((pool + 8) as *const usize));
        let (count, top) = (word(pool + 0x14), word(pool + 0x18));
        if workers == 0 || levels == 0 || count > 64 || top > 15 {
            return None;
        }
        let awake: u32 = (0..count as usize).map(|i| word(workers + i * 0x40 + 0x10).min(1)).sum();
        if awake == count {
            return None;
        }
        let queued: u32 = (0..=top as usize)
            .map(|i| {
                let level = levels + i * LEVEL_SIZE;
                let waiting = word(level).wrapping_sub(word(level + 4));
                // Two reads of moving counters can cross.
                if waiting > LEVEL_ENTRIES { 0 } else { waiting }
            })
            .sum();
        (queued > 0).then(|| (awake + queued).min(count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(C)]
    struct Pool {
        workers: usize,
        levels: usize,
        index: u32,
        count: u32,
        top: u32,
        rest: [u32; 9],
    }
    const _: () = assert!(std::mem::size_of::<Pool>() == POOL_SIZE);

    fn ask(awake: &[u32], queued: &[(u32, u32)]) -> Option<u32> {
        let mut workers = vec![0u32; awake.len() * 16];
        for (i, a) in awake.iter().enumerate() {
            workers[i * 16 + 4] = *a;
        }
        let mut levels = vec![0u32; queued.len() * LEVEL_SIZE / 4];
        for (i, (pushed, taken)) in queued.iter().enumerate() {
            levels[i * LEVEL_SIZE / 4] = *pushed;
            levels[i * LEVEL_SIZE / 4 + 1] = *taken;
        }
        let pool = Pool {
            workers: workers.as_ptr() as usize,
            levels: levels.as_ptr() as usize,
            index: 0,
            count: awake.len() as u32,
            top: queued.len() as u32 - 1,
            rest: [0; 9],
        };
        // SAFETY: a pool of this test's own, laid out as the title's.
        unsafe { wanted(&raw const pool as usize) }
    }

    #[test]
    fn only_a_one_turns_it_on() {
        assert!(enabled(Some(" 1 ")));
        assert!(!enabled(None));
        assert!(!enabled(Some("0")));
        assert!(!enabled(Some("on")));
    }

    #[test]
    fn asks_for_one_more_worker_for_each_queued_job() {
        assert_eq!(ask(&[1, 0, 0, 0], &[(7, 5), (3, 3)]), Some(3));
        assert_eq!(ask(&[1, 0, 0, 0], &[(9, 0), (3, 1)]), Some(4));
        assert_eq!(ask(&[0, 0], &[(0, u32::MAX)]), Some(1), "the counters wrap");
    }

    #[test]
    fn asks_for_nobody_without_need_or_without_sleepers() {
        assert_eq!(ask(&[0, 0, 0], &[(5, 5)]), None);
        assert_eq!(ask(&[1, 1], &[(9, 0)]), None);
        assert_eq!(ask(&[0, 0], &[(4, 5)]), None, "counters read across a change");
    }
}
