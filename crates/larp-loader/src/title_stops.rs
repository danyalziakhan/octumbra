//! Nineteen places where the title stops itself, or faults, although it could go on (Series 1.0.2.1).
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
//! 8. Postponed calls (ring at title+0x98f6088, made at +0x26695c0 with 512 places). Moving an object between areas
//!    leaves a call there, and one task runs them all (+0x53f8f60). With 511 waiting the next one breaks at
//!    +0x2426c2. Made with 32,768 places. Every user reads the size from the ring, whose indexes have 16 bits.
//!    Running a call at once was dropped: it would overtake older calls for the same object.
//!
//! 9. Jobs (pool at title+0x764a8f0, made at +0x5b7b0e0). With no place left a worker looks 10,000 times and breaks at
//!    +0x54a19. If all workers wait there, no job ends. Made with four times the places, but fewer than the 2,048
//!    of one queue. The pool of what is waited for (+0x98f14e8) breaks at +0x54d4e, so it grows as well.
//!
//! 10. Upload queues (title+0x53feb7b). Behind the last queue the loop goes on while other lists hold one. It then
//!    takes out a stale entry and moves -8 bytes. Now it leaves with the last queue.
//! 11. Emptied request (title+0x1ec8c2f). The object of a request can go while the request is looked at, and is read
//!    all the same. Without one the request now stays for the next look, which has a way for it.
//! 12. Vehicle search (title+0x4bebb60). A vehicle without the component that is looked at is not wanted.
//! 13. Parts of an entity (title+0x69af23, +0x44f41a4). Without the component the answers are "inactive" and "no".
//! 14. Loaded model (title+0x4e685c1). For "no model" an entry 16 GB past the table was read. The answer is "no".
//! 15. Visible objects (+0x25e6310 for one, +0x4f2aad0 for a batch). Neither looks for the end of the 47,500 records,
//!    behind which lies the list's next pointer. Batch 5,501 looks for a place forever. What has no room is left out.
//!
//! 16. Road junction ahead of a vehicle (title+0x4f4a2f0). Its record can be unloaded, and is read at four places
//!    all the same. Two then go on as without a junction. The other two answer "not found".
//! 17. Parts of an object (title+0xf4e711). A missing part is tested for, and then read. The next one follows.
//! 18. Ground under a wheel (title+0x2c7b38). When it is gone since the look before, the wheel keeps "still ground".
//! 19. What the wheels touch (title+0x518d310). It is given back before its pointer is cleared, so a second thread
//!    gives it back again. Now one step takes the pointer and clears it.
//!
//! Places 10 and 11 are adapted from Darner, commits 7e3f2378 and aa6a3bd0 (TrustNo1). Places 12 to 14 are from
//! Tequila, commits d85c28a1 (BadmanMassive) and b8632e4d (PengVIn, Kelvaroq). Place 15 is from Darner (TrustNo1),
//! after grosterr and @sanleesam, reported by @0-afk620. All GPL-3.0-or-later.
//! Places 16 to 18 are adapted from Tequila, commits eee046ad (napfkuchen1), 2bbae26c (Elinchi) and 9e7d92bf (recompdev).
//!
//! Places 3 and 4 are answered in the exception handler, which only counts: [`title_stops_notice`] has a
//! normal thread say it. The others are patched before the title runs.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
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

/// The same look-up for the jobs, and for what is waited for.
const JOBS_RVA: usize = 0x5b7_b100;
const JOBS: [u8; 5] = [0xe8, 0x3b, 0x3e, 0x55, 0xff];
const JOBS_MOST: u32 = 2_000;
const WAITED_RVA: usize = 0x5b7_b080;
const WAITED: [u8; 5] = [0xe8, 0xbb, 0x3e, 0x55, 0xff];
/// A handle keeps 17 bits for the place, and the highest values mark an empty list.
const WAITED_MOST: u32 = 0x1_0000;

/// The function's address, and its bytes from the mask to the exchange: `mov edx,-2; rol edx,cl;
/// movsxd rdx,edx; and rdx,rax`.
const TAKES: [usize; 2] = [0x55d_43a0, 0xad_5db0];
const MASK_AT: usize = 12;
const MASK: [u8; 13] = [0xba, 0xfe, 0xff, 0xff, 0xff, 0xd3, 0xc2, 0x48, 0x63, 0xd2, 0x48, 0x21, 0xc2];
/// `jae +4; pause; jmp <start>; mov rdx,rax; btr rdx,rcx`. The `tzcnt` before it sets the carry for "none".
const MASK_NEW: [u8; 13] = [0x73, 0x04, 0xf3, 0x90, 0xeb, 0xee, 0x48, 0x89, 0xc2, 0x48, 0x0f, 0xb3, 0xca];
const TZCNT: [u8; 5] = [0xf3, 0x48, 0x0f, 0xbc, 0xc8];

/// `mov edx,<bytes>; mov word ptr [rsi+0x16],<places>; cmp rcx,<bytes+0x90>; mov dword ptr [rsi+8],<places twice>`.
/// A place has 0xa8 bytes, and the third clears each one from +0x90 on.
const CALLS: [(usize, &[u8], &[u8]); 4] = [
    (0x266_95e2, &[0xba, 0x00, 0x50, 0x01, 0x00], &[0xba, 0x00, 0x00, 0x54, 0x00]),
    (0x266_9601, &[0x66, 0xc7, 0x46, 0x16, 0x00, 0x02], &[0x66, 0xc7, 0x46, 0x16, 0x00, 0x80]),
    (0x266_962f, &[0x48, 0x81, 0xf9, 0x90, 0x50, 0x01, 0x00], &[0x48, 0x81, 0xf9, 0x90, 0x00, 0x54, 0x00]),
    (0x266_9648, &[0xc7, 0x46, 0x08, 0x00, 0x02, 0x00, 0x02], &[0xc7, 0x46, 0x08, 0x00, 0x80, 0x00, 0x80]),
];

/// `mov eax,[rsi+4]; dec eax; mov [rsi+4],eax; jmp <loop's test>` becomes
/// `dec dword [rsi+4]; mov eax,[rsi+4]; jnz <next queue>`, and falls into the function's end.
const QUEUES_RVA: usize = 0x53f_eb7b;
const QUEUES: [u8; 10] = [0x8b, 0x46, 0x04, 0xff, 0xc8, 0x89, 0x46, 0x04, 0xeb, 0xaf];
const QUEUES_NEW: [u8; 10] = [0xff, 0x4e, 0x04, 0x8b, 0x46, 0x04, 0x75, 0xb1, 0x66, 0x90];

/// `mov rax,[rdi+0x10]; mov r12,<mask>; cmp byte [rax+0x28],0; js <end>`. The mask is made from rbp, which
/// holds 1 << 32 on every way in. That gives the room for the test of the object.
const REQUEST_RVA: usize = 0x1ec_8c2f;
const REQUEST: [u8; 24] = [
    0x48, 0x8b, 0x47, 0x10, 0x49, 0xbc, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0x80, 0x78, 0x28, 0,
    0x0f, 0x88, 0x0c, 0x01, 0, 0,
];
const REQUEST_NEW: [u8; 24] = [
    0x48, 0x8b, 0x47, 0x10, 0x4c, 0x6b, 0xe5, 0xff, 0x48, 0xff, 0xc8, 0x78, 0x04, 0x80, 0x78, 0x29, 0,
    0x0f, 0x88, 0x0d, 0x01, 0, 0, 0x90,
];

/// `mov rax,[rax+0x650]`. The stub leaves for the search's own "not wanted" when either pointer is null.
const VEHICLE_RVA: usize = 0x4be_bb60;
const VEHICLE: [u8; 7] = [0x48, 0x8b, 0x80, 0x50, 0x06, 0, 0];
const VEHICLE_STUB: [u8; 24] = [
    0x48, 0x85, 0xc0, 0x74, 0x0d, 0x48, 0x8b, 0x80, 0x50, 0x06, 0, 0, 0x48, 0x85, 0xc0, 0x74, 0x01, 0xc3,
    0x48, 0x83, 0x04, 0x24, 0x4c, 0xc3,
];

/// `test byte [rax+0x20],1; sete al`.
const ACTIVE_RVA: usize = 0x69_af23;
const ACTIVE: [u8; 7] = [0xf6, 0x40, 0x20, 0x01, 0x0f, 0x94, 0xc0];
const ACTIVE_STUB: [u8; 13] = [0x48, 0x85, 0xc0, 0x74, 0x04, 0xf6, 0x40, 0x20, 0x01, 0x0f, 0x94, 0xc0, 0xc3];
/// `mov al,[rax+0xe5d]; and al,0x40; shr al,6`.
const WRITHES_RVA: usize = 0x44f_41a4;
const WRITHES: [u8; 11] = [0x8a, 0x80, 0x5d, 0x0e, 0, 0, 0x24, 0x40, 0xc0, 0xe8, 0x06];
const WRITHES_STUB: [u8; 17] =
    [0x48, 0x85, 0xc0, 0x74, 0x06, 0x8a, 0x80, 0x5d, 0x0e, 0, 0, 0x24, 0x40, 0xc0, 0xe8, 0x06, 0xc3];

/// `mov eax,0xffffffff; jmp <read the table>` becomes `xor eax,eax; jmp <end>`.
const MODEL_RVA: usize = 0x4e6_85c1;
const MODEL: [u8; 7] = [0xb8, 0xff, 0xff, 0xff, 0xff, 0xeb, 0xae];
const MODEL_NEW: [u8; 7] = [0x31, 0xc0, 0xeb, 0xd0, 0xcc, 0xcc, 0xcc];

/// Adds one record for an object: `push rsi; push rdi; push rbx; mov eax,0x20`. Both callers ignore the result.
const SHOW_RVA: usize = 0x25e_6310;
const SHOW: [u8; 8] = [0x56, 0x57, 0x53, 0xb8, 0x20, 0, 0, 0];
/// Adds the records of one job: `push rsi; push rdi; push rbx; sub rsp,0x20`. The caller does not look at them again.
const SHOW_BATCH_RVA: usize = 0x4f2_aad0;
const SHOW_BATCH: [u8; 7] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20];
/// The records of 32 bytes, up to the pointer to the next one.
const RECORDS: usize = 0x940_bff0;
const RECORDS_NEXT: usize = 0x957_f170;
const RECORDS_MOST: usize = 47_500;
/// The count of batches, behind their 5,500 places.
const BATCHES_USED: usize = 0x940_bfe0;
const BATCHES_MOST: usize = 5_500;
/// In the settings that a job names first: the address of the next pointer it adds to.
const NEXT_AT: usize = 0x2_8578;

/// The reads of `[rax+0x8c]` in the junction's record, and where each goes on without one.
const JUNCTION: [(usize, [u8; 8], usize); 4] = [
    (0x4f4_a401, [0xc5, 0xfa, 0x5e, 0x80, 0x8c, 0, 0, 0], 0x4f4_a419), // vdivss xmm0,xmm0,[..]
    (0x4f4_a598, [0xc5, 0xca, 0x5c, 0xb0, 0x8c, 0, 0, 0], 0x4f4_a4a3), // vsubss xmm6,xmm6,[..]
    (0x4f4_a5bb, [0xc5, 0xfa, 0x5e, 0x80, 0x8c, 0, 0, 0], 0x4f4_a4a3), // vdivss xmm0,xmm0,[..]
    (0x4f4_a603, [0xc5, 0xfa, 0x10, 0x80, 0x8c, 0, 0, 0], 0x4f4_a742), // vmovss xmm0,[..]
];

/// `mov edx,[rax+0x58]; cmp rdx,0x1ffff`.
const PART_RVA: usize = 0xf4_e711;
const PART: [u8; 10] = [0x8b, 0x50, 0x58, 0x48, 0x81, 0xfa, 0xff, 0xff, 0x01, 0x00];
const PART_NEXT_RVA: usize = 0xf4_e887;

/// `mov rdx,[rax+rcx]; mov ecx,[rsp+0x30]`.
const GROUND_RVA: usize = 0x2c_7b38;
const GROUND: [u8; 8] = [0x48, 0x8b, 0x14, 0x08, 0x8b, 0x4c, 0x24, 0x30];
const GROUND_STILL_RVA: usize = 0x2c_7812;

/// `mov rax,[rcx+0xc0]; test rax,rax; jne <give back>; mov qword ptr [rcx+0xc0],0` becomes
/// `xor eax,eax; xchg [rcx+0xc0],rax; test rax,rax; jne <give back>`, and the jump back skips the rest.
const TOUCHED_RVA: usize = 0x518_d317;
const TOUCHED: [u8; 23] = [
    0x48, 0x8b, 0x81, 0xc0, 0, 0, 0, 0x48, 0x85, 0xc0, 0x75, 0x55, 0x48, 0xc7, 0x81, 0xc0, 0, 0, 0, 0, 0, 0, 0,
];
const TOUCHED_NEW: [u8; 23] = [
    0x31, 0xc0, 0x48, 0x87, 0x81, 0xc0, 0, 0, 0, 0x48, 0x85, 0xc0, 0x75, 0x53, 0x66, 0x90, 0x0f, 0x1f, 0x80, 0, 0, 0, 0,
];
/// `mov rcx,rsi; jmp <behind the jne>`.
const TOUCHED_BACK_RVA: usize = 0x518_d38a;
const TOUCHED_BACK: [u8; 5] = [0x48, 0x89, 0xf1, 0xeb, 0x94];
const TOUCHED_BACK_NEW: [u8; 5] = [0x48, 0x89, 0xf1, 0xeb, 0x9f];

static PLACED_FULL: AtomicU64 = AtomicU64::new(0);
static POOL_SIZE: AtomicUsize = AtomicUsize::new(0);
/// The mapped image, or 0 while that answer is off.
static ROOM_BASE: AtomicUsize = AtomicUsize::new(0);
static LIST_BASE: AtomicUsize = AtomicUsize::new(0);
static WAITS: AtomicU64 = AtomicU64::new(0);
static WAITED_MS: AtomicU64 = AtomicU64::new(0);
static LISTS: AtomicU64 = AtomicU64::new(0);
static SHOWS: AtomicUsize = AtomicUsize::new(0);
static SHOWS_BATCH: AtomicUsize = AtomicUsize::new(0);
static VISIBLE_BASE: AtomicUsize = AtomicUsize::new(0);
static LEFT_OUT: AtomicU64 = AtomicU64::new(0);

/// Which of the nineteen are in place, in the order above.
///
/// # Safety
/// `base` is the mapped image with the original hash `hash`, and no title code runs yet.
pub unsafe fn enable_title_stops(hash: &str, base: usize, script_lists: bool) -> [bool; 19] {
    if hash != TITLE_HASH || base == 0 {
        return [false; 19];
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
    let (placed, items, jobs) = unsafe {
        POOL_SIZE.store(base + POOL_SIZE_RVA, Ordering::Release);
        (
            crate::detour::call_stub(base + PLACED_RVA, &PLACED, &no_object()).is_ok(),
            crate::call_site(base + ITEMS_RVA, &ITEMS, items_room as *const () as usize).is_ok(),
            // More jobs need more places in the second pool, so that one goes first.
            has(base, JOBS_RVA, JOBS)
                && crate::call_site(base + WAITED_RVA, &WAITED, waited_room as *const () as usize).is_ok()
                && crate::call_site(base + JOBS_RVA, &JOBS, jobs_room as *const () as usize).is_ok(),
        )
    };
    let waits = TAKES.iter().all(|at| has(base, at + MASK_AT - 5, TZCNT) && has(base, at + MASK_AT, MASK))
        && TAKES.iter().all(|at| patched(at + MASK_AT, &MASK, &MASK_NEW));
    // SAFETY: as above, for the comparison. A size changed in only some of the places would overrun the ring.
    let calls = CALLS.iter().all(|&(rva, old, _)| unsafe {
        std::slice::from_raw_parts((base + rva) as *const u8, old.len()) == old
    }) && CALLS.iter().all(|&(rva, old, new)| patched(rva, old, new));
    let queues = patched(QUEUES_RVA, &QUEUES, &QUEUES_NEW);
    let request = patched(REQUEST_RVA, &REQUEST, &REQUEST_NEW);
    // SAFETY: as above. Each stub does what it replaces and keeps every register but rax and the flags.
    let stub = |rva, old: &[u8], stub: &[u8]| unsafe { crate::detour::call_stub(base + rva, old, stub) }.is_ok();
    let vehicle = stub(VEHICLE_RVA, &VEHICLE, &VEHICLE_STUB);
    let parts = stub(ACTIVE_RVA, &ACTIVE, &ACTIVE_STUB) && stub(WRITHES_RVA, &WRITHES, &WRITHES_STUB);
    let model = patched(MODEL_RVA, &MODEL, &MODEL_NEW);
    VISIBLE_BASE.store(base, Ordering::Release);
    let batch = show_batch as *const () as usize;
    // SAFETY: as above. The bytes are the whole first instructions of functions with these signatures.
    let visible = has(base, SHOW_BATCH_RVA, SHOW_BATCH)
        && unsafe {
            crate::detour(base + SHOW_RVA, &SHOW, &[], show as *const () as usize, &SHOWS).is_ok()
                && crate::detour(base + SHOW_BATCH_RVA, &SHOW_BATCH, &[], batch, &SHOWS_BATCH).is_ok()
        };
    let junction = JUNCTION.iter().all(|&(rva, old, _)| has(base, rva, old))
        && JUNCTION.iter().all(|&(rva, old, without)| stub(rva, &old, &unless_none(rva, &[], TEST_RAX, &old, without)));
    let part = stub(PART_RVA, &PART, &unless_none(PART_RVA, &[], TEST_RAX, &PART, PART_NEXT_RVA));
    // The stub's own return address moves what the second instruction reads by 8.
    let rest = [0x8b, 0x4c, 0x24, 0x38];
    let ground = stub(GROUND_RVA, &GROUND, &unless_none(GROUND_RVA, &GROUND[..4], TEST_RDX, &rest, GROUND_STILL_RVA));
    let touched = has(base, TOUCHED_BACK_RVA, TOUCHED_BACK)
        && patched(TOUCHED_RVA, &TOUCHED, &TOUCHED_NEW)
        && patched(TOUCHED_BACK_RVA, &TOUCHED_BACK, &TOUCHED_BACK_NEW);
    [
        pool, stall, room, list, placed, items, waits, calls, jobs, queues, request, vehicle, parts, model, visible,
        junction, part, ground, touched,
    ]
}

const TEST_RAX: [u8; 3] = [0x48, 0x85, 0xc0];
const TEST_RDX: [u8; 3] = [0x48, 0x85, 0xd2];

/// The stub for a call at `rva`: runs `first`, then `rest` and returns. Where the tested register is 0 it goes on
/// at `without` in place of `rest`.
fn unless_none(rva: usize, first: &[u8], test: [u8; 3], rest: &[u8], without: usize) -> Vec<u8> {
    let mut stub = [first, &test, &[0x74, rest.len() as u8 + 1], rest, &[0xc3]].concat();
    stub.extend_from_slice(&[0x48, 0x81, 0x04, 0x24]); // add qword ptr [rsp], <without - return address>
    stub.extend_from_slice(&(without as i32 - (rva as i32 + 5)).to_le_bytes());
    stub.push(0xc3);
    stub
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
    larger_pool(table, buckets, pool, default, |_| ITEMS_ROOM)
}

extern "system" fn jobs_room(table: usize, buckets: u32, pool: u32, default: u32) -> u32 {
    larger_pool(table, buckets, pool, default, |size| size.saturating_mul(4).min(JOBS_MOST))
}

extern "system" fn waited_room(table: usize, buckets: u32, pool: u32, default: u32) -> u32 {
    larger_pool(table, buckets, pool, default, |size| size.saturating_mul(4).min(WAITED_MOST))
}

/// The title's size of a pool, or `room` where that is more.
fn larger_pool(table: usize, buckets: u32, pool: u32, default: u32, room: impl Fn(u32) -> u32) -> u32 {
    // SAFETY: the title's look-up, stored before the calls were aimed here.
    let size: extern "system" fn(usize, u32, u32, u32) -> u32 =
        unsafe { std::mem::transmute(POOL_SIZE.load(Ordering::Acquire)) };
    match size(table, buckets, pool, default) {
        // The answer for a pool the title's data does not name.
        missing @ 0..=1 => missing,
        size => size.max(room(size)),
    }
}

/// Places of a list for one call. They are counted before the list is read, so of several calls at once the last
/// one to read sees all the others.
struct Claim {
    under_way: &'static AtomicUsize,
    places: usize,
}

impl Claim {
    /// Up to `wanted` places of a list with room for `most`, at least one.
    fn take(under_way: &'static AtomicUsize, most: usize, wanted: usize, used: impl Fn() -> usize) -> Option<Self> {
        let mut places = wanted;
        while places != 0 {
            let others = under_way.fetch_add(places, Ordering::SeqCst);
            let claim = Self { under_way, places };
            let free = most.saturating_sub(used().saturating_add(others));
            if free >= places {
                return Some(claim);
            }
            drop(claim);
            places = free;
        }
        None
    }

    fn records(base: usize, wanted: usize) -> Option<Self> {
        static UNDER_WAY: AtomicUsize = AtomicUsize::new(0);
        // SAFETY: the title's own aligned word, which it changes with locked instructions.
        let next = unsafe { AtomicUsize::from_ptr((base + RECORDS_NEXT) as *mut usize) };
        // A pointer from before the list counts as full.
        Self::take(&UNDER_WAY, RECORDS_MOST, wanted, || next.load(Ordering::SeqCst).wrapping_sub(base + RECORDS) / 32)
    }

    fn batch(base: usize) -> Option<Self> {
        static UNDER_WAY: AtomicUsize = AtomicUsize::new(0);
        // SAFETY: as in `records`.
        let used = unsafe { AtomicU32::from_ptr((base + BATCHES_USED) as *mut u32) };
        Self::take(&UNDER_WAY, BATCHES_MOST, 1, || used.load(Ordering::SeqCst) as usize)
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.under_way.fetch_sub(self.places, Ordering::SeqCst);
    }
}

extern "system" fn show(object: usize) -> usize {
    let Some(_claim) = Claim::records(VISIBLE_BASE.load(Ordering::Relaxed), 1) else {
        LEFT_OUT.fetch_add(1, Ordering::Relaxed);
        return 0;
    };
    // SAFETY: the title's function, stored before the hook went in.
    let title: extern "system" fn(usize) -> usize = unsafe { std::mem::transmute(SHOWS.load(Ordering::Acquire)) };
    title(object)
}

extern "system" fn show_batch(job: *const usize, batch: *mut u32) -> usize {
    let base = VISIBLE_BASE.load(Ordering::Relaxed);
    // SAFETY: the title's function, stored before the hook went in.
    let title: extern "system" fn(*const usize, *mut u32) -> usize =
        unsafe { std::mem::transmute(SHOWS_BATCH.load(Ordering::Acquire)) };
    // SAFETY: the count of the caller's batch. With records in it, the function reads the job's words as well.
    let found = unsafe { batch.add(1).read() };
    if found == 0 || unsafe { ((*job + NEXT_AT) as *const usize).read() } != base + RECORDS_NEXT {
        return title(job, batch);
    }
    let claims = Claim::batch(base).and_then(|place| Some((place, Claim::records(base, found as usize)?)));
    let kept = claims.as_ref().map_or(0, |(_, records)| records.places as u32);
    if kept < found {
        LEFT_OUT.fetch_add((found - kept).into(), Ordering::Relaxed);
        // SAFETY: as above. The function adds as many records as the batch says, and nothing for 0.
        unsafe { batch.add(1).write(kept) };
    }
    title(job, batch)
}

fn has<const N: usize>(base: usize, rva: usize, code: [u8; N]) -> bool {
    base.checked_add(rva).and_then(read) == Some(code)
}

/// What a normal thread should log, if there is something new.
pub fn title_stops_notice() -> Option<String> {
    static SAID: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    let now = [&WAITS, &LISTS, &PLACED_FULL, &LEFT_OUT].map(|n| n.load(Ordering::Relaxed));
    let new = |i: usize| {
        let said = SAID[i].load(Ordering::Relaxed);
        now[i] > said && (said < 8 || now[i] >= 2 * said)
    };
    if !(0..4).any(new) {
        return None;
    }
    for (said, n) in SAID.iter().zip(now) {
        said.store(n, Ordering::Relaxed);
    }
    let ms = WAITED_MS.load(Ordering::Relaxed);
    Some(format!(
        "title stops: frame memory asked for before its set-up {} times, waited {ms} ms in all; entries of a missing \
         script list answered with 0 {} times, objects left out as all 1,500 places were taken {} times; visible \
         objects left out of a full list {} times",
        now[0], now[1], now[2], now[3]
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
