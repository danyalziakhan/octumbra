//! Seven places where the title stops itself, or faults, although it could go on (Series 1.0.2.1).
//!
//! 1. World object pool (title+0xc32580). With all places taken it breaks at +0xc32642. It has an exit
//!    that answers "none", and each caller found handles that answer.
//! 2. Frame stall (title+0x2279daa). A break for a debugger behind three slow frames, with a jump to the
//!    normal return after it.
//! 3. Frame memory (title+0x31e30). A thread can ask for some before the set-up (+0xcc8170) has written the
//!    pool's marks, base and size. It then sees a pool without room and breaks at +0x31f50, holding a lock.
//!    It waits for the set-up, gives the lock back and calculates again from its own arguments. What it
//!    read before the set-up is not used.
//! 4. Script list (title+0x3de39f1). The interpreter answers 0 for an entry past the end of a list. A list
//!    that is missing altogether gets the same answer.
//!
//! 5. Placed objects (title+0x5155340, 1,500 of them). Full, it breaks at +0x515566b. Its only caller handles
//!    an empty handle, so it gets one. The pool is not enlarged: two searches (+0xf70b0, +0x51d2530) copy
//!    every entry into arrays on the stack with room for 1,600.
//! 6. Named items (pool at title+0x98d26a0, 40,000 of them). Made with 60,000 in place. Links of 16 bits in
//!    a table with 4,096 more entries allow 61,440.
//!
//! 7. The 40 events (+0x55d43a0) and 16 locks (+0xad5db0) that threads wait on. The title clears the bit of the
//!    place it takes with a mask rotated in 32 bits. Place 31 loses all places above it, those above clear
//!    another place's bit, so two waits share one event. With none free it takes a place past the end.
//!    Rewritten in the same bytes: it clears its own bit, and looks again while none is free.
//!
//! Places 3 and 4 are answered in the exception handler, which only counts: [`title_stops_notice`] has a
//! normal thread say it. The others are patched before the title runs.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, EXCEPTION_BREAKPOINT, GetLastError, SetLastError};
use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, EXCEPTION_RECORD};
use windows_sys::Win32::System::Threading::Sleep;

use crate::script_report::{TITLE_HASH, read, word};

/// `xor edi,edi; jmp <return edi>; int3; xor edi,edi`: the exit with "none", then the break.
const POOL_NONE_RVA: usize = 0xc3_263b;
const POOL_NONE: [u8; 10] = [0x31, 0xff, 0xe9, 0xa6, 0x00, 0x00, 0x00, 0xcc, 0x31, 0xff];
/// The break becomes a jump back to that exit.
const POOL_NONE_NEW: [u8; 10] = [0x31, 0xff, 0xe9, 0xa6, 0x00, 0x00, 0x00, 0xeb, 0xf7, 0xff];

/// `int3; jmp <normal return>`.
const STALL_RVA: usize = 0x227_9daa;
const STALL: [u8; 3] = [0xcc, 0xeb, 0x94];
const STALL_NEW: [u8; 3] = [0x90, 0xeb, 0x94];

/// `mov rcx,rbp; call <lock>; int3; mov rcx,rbp; call <unlock>`.
const ROOM_RVA: usize = 0x3_1f48;
const ROOM: [u8; 17] = [
    0x48, 0x89, 0xe9, 0xe8, 0xf0, 0x2b, 0xfd, 0xff, 0xcc, 0x48, 0x89, 0xe9, 0xe8, 0x57, 0xbb, 0xd6, 0x04,
];
const ROOM_BREAK_RVA: usize = 0x3_1f50;
/// `mov rdx,[r14]; mov rax,[r15]; mov ecx,[rsp+0xa0]`: where the two alignments and the pool are loaded.
const AGAIN_RVA: usize = 0x3_1e82;
const AGAIN: [u8; 13] = [0x49, 0x8b, 0x16, 0x49, 0x8b, 0x07, 0x8b, 0x8c, 0x24, 0xa0, 0x00, 0x00, 0x00];
const UNLOCK_RVA: usize = 0x4d9_dab0;
const UNLOCK: [u8; 6] = [0x48, 0x8b, 0x01, 0xff, 0x49, 0x10];
const ROOM_LOCK: usize = 0x77a_e4a8;
/// One word for each pool: the high mark above, the low one below. The set-up never leaves it at 0.
const MARKS: usize = 0x77a_e340;
const POOLS: u64 = 6;
/// The byte the set-up sets when all of it is written.
const READY: usize = 0x77a_e1c0;
/// Leave a set-up that never comes to the crash report.
const WAIT_MOST: Duration = Duration::from_secs(10);

/// `cmp edx,[rax+8]; jae; imul edx,[rax+0x10]; mov rax,[rax+rdx+0x28]`.
const LIST_RVA: usize = 0x3de_39f1;
const LIST: [u8; 14] = [0x3b, 0x50, 0x08, 0x73, 0x11, 0x0f, 0xaf, 0x50, 0x10, 0x48, 0x8b, 0x44, 0x10, 0x28];
/// `add qword ptr [r13],-8; jmp <next instruction>`.
const LIST_DONE_RVA: usize = 0x3de_82f7;
const LIST_DONE: [u8; 10] = [0x49, 0x83, 0x45, 0x00, 0xf8, 0xe9, 0x24, 0x13, 0x00, 0x00];

/// `int3; xor edi,edi; jmp`: taken when the free list is empty.
const PLACED_RVA: usize = 0x515_566b;
const PLACED: [u8; 8] = [0xcc, 0x31, 0xff, 0xe9, 0x65, 0xfd, 0xff, 0xff];

/// The call that looks up the pool's size.
const ITEMS_RVA: usize = 0x5dc_1020;
const ITEMS: [u8; 5] = [0xe8, 0x1b, 0xdf, 0x30, 0xff];
const POOL_SIZE_RVA: usize = 0x50c_ef40;
const ITEMS_ROOM: u32 = 60_000;

/// The function's address, and its bytes from the mask to the exchange: `mov edx,-2; rol edx,cl;
/// movsxd rdx,edx; and rdx,rax`.
const TAKES: [usize; 2] = [0x55d_43a0, 0xad_5db0];
const MASK_AT: usize = 12;
const MASK: [u8; 13] = [0xba, 0xfe, 0xff, 0xff, 0xff, 0xd3, 0xc2, 0x48, 0x63, 0xd2, 0x48, 0x21, 0xc2];
/// `jae +4; pause; jmp <start>; mov rdx,rax; btr rdx,rcx`. The `tzcnt` before it sets the carry for "none".
const MASK_NEW: [u8; 13] = [0x73, 0x04, 0xf3, 0x90, 0xeb, 0xee, 0x48, 0x89, 0xc2, 0x48, 0x0f, 0xb3, 0xca];
const TZCNT: [u8; 5] = [0xf3, 0x48, 0x0f, 0xbc, 0xc8];

static PLACED_FULL: AtomicU64 = AtomicU64::new(0);
static POOL_SIZE: AtomicUsize = AtomicUsize::new(0);
/// The mapped image, or 0 while that answer is off.
static ROOM_BASE: AtomicUsize = AtomicUsize::new(0);
static LIST_BASE: AtomicUsize = AtomicUsize::new(0);
static WAITS: AtomicU64 = AtomicU64::new(0);
static WAITED_MS: AtomicU64 = AtomicU64::new(0);
static LISTS: AtomicU64 = AtomicU64::new(0);

/// Which of the seven are in place, in the order above.
///
/// # Safety
/// `base` is the mapped image with the original hash `hash`, and no title code runs yet.
pub unsafe fn enable_title_stops(hash: &str, base: usize, script_lists: bool) -> [bool; 7] {
    if hash != TITLE_HASH || base == 0 {
        return [false; 7];
    }
    // SAFETY: as this function's contract. Both keep whole instructions.
    let patched = |rva, old: &[u8], new: &[u8]| unsafe { crate::detour::patch(base + rva, old, new) }.is_ok();
    let pool = patched(POOL_NONE_RVA, &POOL_NONE, &POOL_NONE_NEW);
    let stall = patched(STALL_RVA, &STALL, &STALL_NEW);
    let room = has(base, ROOM_RVA, ROOM) && has(base, AGAIN_RVA, AGAIN) && has(base, UNLOCK_RVA, UNLOCK);
    let list = script_lists && has(base, LIST_RVA, LIST) && has(base, LIST_DONE_RVA, LIST_DONE);
    ROOM_BASE.store(if room { base } else { 0 }, Ordering::Relaxed);
    LIST_BASE.store(if list { base } else { 0 }, Ordering::Relaxed);
    // SAFETY: as above. The stub ends the function in place of the break, and the hook has the look-up's type.
    let (placed, items) = unsafe {
        POOL_SIZE.store(base + POOL_SIZE_RVA, Ordering::Release);
        (
            crate::detour::call_stub(base + PLACED_RVA, &PLACED, &no_object()).is_ok(),
            crate::call_site(base + ITEMS_RVA, &ITEMS, items_room as *const () as usize).is_ok(),
        )
    };
    let waits = TAKES.iter().all(|at| has(base, at + MASK_AT - 5, TZCNT) && has(base, at + MASK_AT, MASK))
        && TAKES.iter().all(|at| patched(at + MASK_AT, &MASK, &MASK_NEW));
    [pool, stall, room, list, placed, items, waits]
}

/// Counts, writes an empty handle to `[rsi]` and leaves as the function's own end does.
fn no_object() -> Vec<u8> {
    let mut stub = vec![0x48, 0xb8]; // mov rax, PLACED_FULL
    stub.extend_from_slice(&(PLACED_FULL.as_ptr() as u64).to_le_bytes());
    stub.extend_from_slice(&[
        0xf0, 0x48, 0xff, 0x00, // lock inc qword ptr [rax]
        0x31, 0xc0, // xor eax, eax
        0x48, 0x89, 0x06, // mov [rsi], rax
        0x48, 0x89, 0x46, 0x08, // mov [rsi+8], rax
        0x48, 0x83, 0xc4, 0x08, // add rsp, 8: the call to this stub
        0xc5, 0xf8, 0x28, 0x74, 0x24, 0x20, // vmovaps xmm6, [rsp+0x20]
        0x48, 0x83, 0xc4, 0x38, // add rsp, 0x38
        0x5b, 0x5d, 0x5f, 0x5e, 0x41, 0x5e, 0x41, 0x5f, 0xc3, // pop rbx, rbp, rdi, rsi, r14, r15; ret
    ]);
    stub
}

extern "system" fn items_room(table: usize, buckets: u32, pool: u32, default: u32) -> u32 {
    // SAFETY: the title's look-up, stored before the call was aimed here.
    let size: extern "system" fn(usize, u32, u32, u32) -> u32 =
        unsafe { std::mem::transmute(POOL_SIZE.load(Ordering::Acquire)) };
    match size(table, buckets, pool, default) {
        // The answer for a pool the title's data does not name.
        missing @ 0..=1 => missing,
        size => size.max(ITEMS_ROOM),
    }
}

fn has<const N: usize>(base: usize, rva: usize, code: [u8; N]) -> bool {
    base.checked_add(rva).and_then(read) == Some(code)
}

/// What a normal thread should log, if there is something new.
pub fn title_stops_notice() -> Option<String> {
    static SAID: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    let now = [&WAITS, &LISTS, &PLACED_FULL].map(|n| n.load(Ordering::Relaxed));
    let new = |i: usize| {
        let said = SAID[i].load(Ordering::Relaxed);
        now[i] > said && (said < 8 || now[i] >= 2 * said)
    };
    if !(0..3).any(new) {
        return None;
    }
    for (said, n) in SAID.iter().zip(now) {
        said.store(n, Ordering::Relaxed);
    }
    let ms = WAITED_MS.load(Ordering::Relaxed);
    Some(format!(
        "title stops: frame memory asked for before its set-up {} times, waited {ms} ms in all; entries of a missing \
         script list answered with 0 {} times, objects left out as all 1,500 places were taken {} times",
        now[0], now[1], now[2]
    ))
}

/// For the exception handler: `true` if `ctx` now goes on past the stop. `false` leaves everything as it was.
pub(crate) fn recover(fault: &EXCEPTION_RECORD, ctx: &mut CONTEXT) -> bool {
    match fault.ExceptionCode {
        EXCEPTION_BREAKPOINT => room(ROOM_BASE.load(Ordering::Relaxed), fault, ctx),
        EXCEPTION_ACCESS_VIOLATION => list(LIST_BASE.load(Ordering::Relaxed), fault, ctx),
        _ => false,
    }
}

fn room(base: usize, fault: &EXCEPTION_RECORD, ctx: &mut CONTEXT) -> bool {
    let at = (fault.ExceptionAddress as usize).wrapping_sub(base);
    // `r14` holds the marks as they were read. Marks that were set belong to a pool that is really full.
    if base == 0
        || at != ROOM_BREAK_RVA
        || ctx.R14 != 0
        || ctx.R12 >= POOLS
        || ctx.Rbp as usize != base + ROOM_LOCK
        || !has(base, ROOM_RVA, ROOM)
    {
        return false;
    }
    // SAFETY: reads this thread's last error, which is put back below.
    let last = unsafe { GetLastError() };
    let start = Instant::now();
    let set_up = loop {
        let Some([ready]) = read::<1>(base + READY) else { break false };
        if ready != 0 {
            break word(base + MARKS + ctx.R12 as usize * 8).is_some_and(|marks| marks != 0);
        }
        if start.elapsed() >= WAIT_MOST {
            break false;
        }
        // SAFETY: takes a time only.
        unsafe { Sleep(1) };
    };
    let first = ctx.Rsp as usize + 0x28;
    let alignments = (word(first), word(first + 8));
    let (true, (Some(a), Some(b))) = (set_up, alignments) else {
        // SAFETY: as above.
        unsafe { SetLastError(last) };
        return false;
    };
    // SAFETY: the title's own unlock (`UNLOCK` was compared), on the thread that took this lock right before
    // the break.
    unsafe {
        let unlock: unsafe extern "system" fn(usize) = std::mem::transmute(base + UNLOCK_RVA);
        unlock(base + ROOM_LOCK);
        SetLastError(last);
    }
    WAITS.fetch_add(1, Ordering::Relaxed);
    WAITED_MS.fetch_add(start.elapsed().as_millis() as u64, Ordering::Relaxed);
    // As the code before `AGAIN` leaves them. `rbp` had the flag that sent the title this way.
    (ctx.R14, ctx.R15) = (first as u64, first as u64 + 8);
    (ctx.Rdi, ctx.Rbx) = (a as u64, b as u64);
    ctx.Rbp = 1;
    ctx.Rip = (base + AGAIN_RVA) as u64;
    true
}

fn list(base: usize, fault: &EXCEPTION_RECORD, ctx: &mut CONTEXT) -> bool {
    let place = ctx.Rcx as usize;
    if base == 0
        || (ctx.Rip as usize).wrapping_sub(base) != LIST_RVA
        || fault.NumberParameters != 2
        || fault.ExceptionInformation[..2] != [0, 8]
        || ctx.Rax != 0
        // The list lies two places below the top of the script's stack, and is the 0 to answer with.
        || word(ctx.R13 as usize) != place.checked_add(16)
        || word(place) != Some(0)
    {
        return false;
    }
    LISTS.fetch_add(1, Ordering::Relaxed);
    ctx.Rip = (base + LIST_DONE_RVA) as u64;
    true
}

#[cfg(test)]
mod tests;
