//! Each stop is made to happen in the title's own code, in a process of its own: once as the title has it,
//! where the process has to end, and once with the answer in place.
//! `LARP_TEST_IMAGE` names the title's program:
//! `cargo test -p larp-loader the_title_stops -- --ignored --nocapture`

use super::*;
use std::process::Command;
use windows_sys::Win32::System::Diagnostics::Debug::AddVectoredExceptionHandler;

const CASE: &str = "LARP_TITLE_STOP_CASE";
const STOPPED: i32 = EXCEPTION_BREAKPOINT;
const FAULTED: i32 = EXCEPTION_ACCESS_VIOLATION;
/// A failed check, and a call that was not over after 5 s.
const DIFFERS: i32 = 101;
const HANGS: i32 = 102;
/// Printed by the cases that start with a normal part, which has to pass without the answer as well.
const NORMAL_DONE: &str = "the normal part is done";
const WITH_NORMAL: [&str; 17] = [
    "jobs", "waited", "queues", "request", "vehicle", "vehicle_part", "active", "writhes", "model", "visible",
    "visible_batch", "visible_batches", "junction", "junction_start", "junction_new", "part", "ground",
];

std::arch::global_asm!(
    // Goes on at rcx in the frame of the stall check, which ends with its own epilogue and `ret`.
    ".globl octumbra_test_stall_frame",
    "octumbra_test_stall_frame:",
    "push rsi",
    "push rdi",
    "push rbx",
    "sub rsp, 0x10b0",
    "test dword ptr [rsp + 0x800], eax",
    "movaps [rsp + 0x1090], xmm6",
    "movaps [rsp + 0x10a0], xmm7",
    "jmp rcx",
    // Runs the interpreter's code at rcx, up to a `ret`, with rdx as its pointer to the stack's top.
    ".globl octumbra_test_script_step",
    "octumbra_test_script_step:",
    "push r13",
    "sub rsp, 0x20",
    "mov r13, rdx",
    "call rcx",
    "add rsp, 0x20",
    "pop r13",
    "ret",
    // Goes on at rcx in the wheels' loop, with rdx as the entry of the ground and r8 as what is made of it.
    ".globl octumbra_test_wheel",
    "octumbra_test_wheel:",
    "push rsi",
    "sub rsp, 0x100",
    "mov rsi, r8",
    "mov rax, rdx",
    "mov r10, rcx",
    "xor ecx, ecx",
    "jmp r10",
);
unsafe extern "system" {
    fn octumbra_test_stall_frame(at: usize);
    fn octumbra_test_script_step(at: usize, top: *mut usize);
    fn octumbra_test_wheel(at: usize, entry: *const usize, made: *mut Four);
}

fn run(case: &str, answered: bool) -> i32 {
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "title_stops::tests::child", "--nocapture"])
        .env(CASE, format!("{case}:{answered}"))
        .output()
        .unwrap();
    let code = child.status.code().unwrap();
    println!("{case}, answered {answered}: exit {code:#x}");
    if answered && code != 0 {
        println!("{}{}", String::from_utf8_lossy(&child.stdout), String::from_utf8_lossy(&child.stderr));
    }
    if WITH_NORMAL.contains(&case) {
        assert!(String::from_utf8_lossy(&child.stdout).contains(NORMAL_DONE), "{case} differs in its normal part");
    }
    code
}

#[test]
#[ignore = "needs the title's program in LARP_TEST_IMAGE"]
fn the_title_stops_without_the_answers_and_goes_on_with_them() {
    let cases = [
        ("pool", false, STOPPED), ("pool", true, 0),
        ("stall", false, STOPPED), ("stall", true, 0),
        ("room", false, STOPPED), ("room", true, 0),
        ("list", false, FAULTED), ("list", true, 0),
        ("placed", false, STOPPED), ("placed", true, 0),
        ("waits", false, DIFFERS), ("waits", true, 0),
        ("calls", false, STOPPED), ("calls", true, 0),
        ("items", true, 0), ("sizes", true, 0),
        ("jobs", false, STOPPED), ("jobs", true, 0),
        ("waited", false, STOPPED), ("waited", true, 0),
        ("queues", false, FAULTED), ("queues", true, 0),
        ("request", false, FAULTED), ("request", true, 0),
        ("vehicle", false, FAULTED), ("vehicle", true, 0),
        ("vehicle_part", false, FAULTED), ("vehicle_part", true, 0),
        ("active", false, FAULTED), ("active", true, 0),
        ("writhes", false, FAULTED), ("writhes", true, 0),
        ("model", false, FAULTED), ("model", true, 0),
        ("visible", false, DIFFERS), ("visible", true, 0),
        ("visible_batch", false, DIFFERS), ("visible_batch", true, 0),
        ("visible_batches", false, HANGS), ("visible_batches", true, 0),
        ("visible_threads", true, 0),
        ("junction", false, FAULTED), ("junction", true, 0),
        ("junction_start", false, FAULTED), ("junction_start", true, 0),
        ("junction_new", false, FAULTED), ("junction_new", true, 0),
        ("part", false, FAULTED), ("part", true, 0),
        ("ground", false, FAULTED), ("ground", true, 0),
        ("touched", false, DIFFERS), ("touched", true, 0),
        ("corners", true, 0),
        // Stops that are not ours stay: a pool that was set up and is full, and a set-up that left nothing.
        ("full", true, STOPPED), ("unset", true, STOPPED),
    ];
    // Each maps the whole program, so a few at a time.
    for some in cases.chunks(4) {
        std::thread::scope(|s| {
            for &(case, answered, end) in some {
                s.spawn(move || assert_eq!(run(case, answered), end, "{case}, answered {answered}"));
            }
        });
    }
}

#[test]
#[ignore = "started by the test above"]
fn child() {
    let case = std::env::var(CASE).expect("started by the test above");
    let (case, answered) = case.split_once(':').unwrap();
    let image = std::fs::read(std::env::var("LARP_TEST_IMAGE").unwrap()).unwrap();
    let prepared = crate::prepare(&image).unwrap();
    let image = crate::load(&prepared, &std::env::temp_dir().join("octumbra-title-test")).unwrap();
    let base = image.base();
    // SAFETY: the title's program, mapped, and no thread of its runs.
    unsafe {
        AddVectoredExceptionHandler(1, Some(crate::crash::handler));
        if answered == "true" {
            assert_eq!(enable_title_stops(TITLE_HASH, base, true), [true; 19]);
        }
        match case {
            "pool" => pool(base),
            "placed" => placed(base),
            "items" => items(base),
            "sizes" => sizes(base),
            "jobs" => jobs(base, answered == "true"),
            "waited" => waited(base, answered == "true"),
            "queues" => queues(base),
            "request" => request(base),
            "vehicle" => vehicle(base, false),
            "vehicle_part" => vehicle(base, true),
            "active" => active(base),
            "writhes" => writhes(base),
            "model" => model(base),
            "visible" => visible(base),
            "visible_batch" => visible_batch(base),
            "visible_batches" => visible_batches(base),
            "visible_threads" => visible_threads(base),
            "junction" => junction(base, 3),
            "junction_start" => junction(base, 0),
            "junction_new" => junction(base, -1),
            "part" => part(base),
            "ground" => ground(base),
            "touched" => touched(base),
            "waits" => waits(base),
            "calls" => calls(base),
            "corners" => {
                assert!(crate::view_corners::exact_view_corners(TITLE_HASH, base));
                crate::view_corners::tests::compare_with_the_title(base);
            }
            "stall" => stall(base),
            "room" => room_asked_early(base),
            "full" => full_room(base),
            "unset" => unset_room(base),
            "list" => list_entries(base),
            _ => unreachable!(),
        }
    }
}

unsafe fn put<T>(at: usize, value: T) {
    // SAFETY: the callers name the title's writable data.
    unsafe { std::ptr::write_volatile(at as *mut T, value) };
}

unsafe fn get<T>(at: usize) -> T {
    // SAFETY: as `put`.
    unsafe { std::ptr::read_volatile(at as *const T) }
}

/// Writes over the title's code whatever the bytes there are.
unsafe fn code(at: usize, new: &[u8]) {
    // SAFETY: mapped code that no thread runs.
    unsafe {
        let old = std::slice::from_raw_parts(at as *const u8, new.len()).to_vec();
        crate::detour::patch(at, &old, new).unwrap();
    }
}

/// Sends the title's function at `at` to one of ours.
unsafe fn send(at: usize, to: usize) {
    let mut jump = vec![0x48, 0xb8]; // mov rax, to; jmp rax
    jump.extend_from_slice(&to.to_le_bytes());
    jump.extend_from_slice(&[0xff, 0xe0]);
    // SAFETY: as `code`.
    unsafe { code(at, &jump) };
}

/// Lets the title's functions at `rvas` do nothing.
unsafe fn idle(base: usize, rvas: &[usize]) {
    for rva in rvas {
        // SAFETY: as `code`.
        unsafe { code(base + rva, &[0xc3]) };
    }
}

/// In place of the imported `memcpy` and `memmove`, forward and with whatever length the title gives.
extern "system" fn copy(to: *mut u8, from: *const u8, len: usize) -> *mut u8 {
    // SAFETY: the title's own copy. A length that is none has to fault.
    unsafe {
        std::arch::asm!("rep movsb", inout("rdi") to => _, inout("rsi") from => _, inout("rcx") len => _);
    }
    to
}

const COPIES: [usize; 2] = [0x5f4_0560, 0x5f4_0570];

unsafe fn bind_copies(base: usize) {
    for rva in COPIES {
        // SAFETY: as `code`.
        unsafe { send(base + rva, copy as *const () as usize) };
    }
}

/// Asks for a world object while the pool has none left.
unsafe fn pool(base: usize) {
    #[repr(C)]
    struct Pool {
        storage: usize,
        size: u32,
        count: u32,
        used: u32,
        _gap: u32,
        make: usize,
        free: u64,
        handles: usize,
        flag: u32,
    }
    let (mut storage, mut handles) = ([0u8; 0x260], [0x1_fffeu32; 2]);
    let pool = Pool {
        storage: storage.as_mut_ptr() as usize,
        size: 0x130,
        count: 2,
        used: 2,
        _gap: 0,
        make: 0,
        free: 0x5_0001_fffe,
        handles: handles.as_mut_ptr() as usize,
        flag: 0x8000_0000,
    };
    // SAFETY: the pool's pointer and the look-up of the model before it, which answers "found" here.
    unsafe {
        put(base + 0xa9e_c960, &raw const pool as usize);
        code(base + 0xb_f810, &[0xb8, 1, 0, 0, 0, 0xc3]);
        let take: extern "system" fn(u32, usize, *const u64, u8, u32) -> usize = std::mem::transmute(base + 0xc3_2580);
        let owner = [0usize; 64];
        for _ in 0..1000 {
            assert_eq!(take(8, owner.as_ptr() as usize, &0x1234, 1, 0), 0);
        }
        assert_eq!(get::<u64>(&raw const pool.free as usize), 0x5_0001_fffe);
        assert_eq!(get::<u32>(&raw const pool.used as usize), 2);
    }
}

/// Places an object while the pool has none left.
unsafe fn placed(base: usize) {
    let mut pool = [0u64; 8];
    pool[4] = 0x5_0001_fffe; // The free list, at its end.
    // SAFETY: the pool's pointer, and the title's function with a place for its handle.
    unsafe {
        put(base + 0x98f_1478, pool.as_ptr() as usize);
        let place: extern "system" fn(*const u64, *mut u64) = std::mem::transmute(base + 0x515_5340);
        let mut handle = [7u64; 3];
        for _ in 0..1000 {
            handle[..2].fill(7);
            place(&0, handle.as_mut_ptr());
            assert_eq!(std::hint::black_box(&handle), &[0, 0, 7]);
        }
        assert_eq!(pool[4], 0x5_0001_fffe);
        assert!(title_stops_notice().unwrap().contains("taken 1000 times"));
    }
}

/// Every place once, then one more, which has to wait until a place is given back.
unsafe fn waits(base: usize) {
    for (rva, word, places) in [(0x55d_43a0, 0x9fe_5f00, 40), (0xad_5db0, 0x9fe_5f08, 16)] {
        // SAFETY: the word of the free places, and the title's function, which takes nothing.
        unsafe {
            put(base + word, (1u64 << places) - 1);
            let take: extern "system" fn() -> usize = std::mem::transmute(base + rva);
            let taken: std::collections::BTreeSet<_> = (0..places).map(|_| take()).collect();
            assert_eq!(taken.len(), places, "a place was given out twice");
            assert_eq!(get::<u64>(base + word), 0);
            let again = std::thread::spawn(move || take());
            std::thread::sleep(Duration::from_millis(50));
            assert!(!again.is_finished());
            put(base + word, 1u64 << 9);
            assert_eq!(again.join().unwrap(), *taken.iter().nth(9).unwrap());
        }
    }
}

/// Numbers of the postponed calls, as they ran.
static RAN: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());

extern "system" fn call_runs(payload: *const usize) {
    // SAFETY: the number that `call_copied` put into the ring.
    RAN.lock().unwrap().push(unsafe { *payload });
}

extern "system" fn call_copied(to: *mut usize, from: *const usize) {
    // SAFETY: the ring's place and the caller's number.
    unsafe { *to = *from };
}

/// In place of the title's heap, which does not clear what it gives out either.
extern "system" fn aligned(_align: usize, size: usize) -> *mut u128 {
    vec![u128::from_ne_bytes([0xcc; 16]); size.div_ceil(16)].leak().as_mut_ptr()
}

extern "system" fn plain(size: usize) -> *mut u128 {
    aligned(16, size)
}

/// More postponed calls than 511 before their task runs. Each must run once, in order, and not before.
unsafe fn calls(base: usize) {
    // SAFETY: the title's functions that make the ring, fill it and run it, with a call of four words as they expect.
    unsafe {
        send(base + 0x4f9_7130, plain as *const () as usize);
        send(base + 0x4d9_c140, aligned as *const () as usize);
        // Three settings registered behind the ring count as done.
        for guard in [0x76d_52c0, 0x76d_5368, 0x76d_5410] {
            put(base + guard, i32::MIN);
        }
        let make: extern "system" fn() = std::mem::transmute(base + 0x266_95c0);
        let push: extern "system" fn(usize, *const [usize; 4]) = std::mem::transmute(base + 0x24_25d0);
        let run_all: extern "system" fn() = std::mem::transmute(base + 0x53f_8f60);
        make();
        let ring: usize = get(base + 0x98f_6088);
        let mut first = 0;
        // Enough in all for the indexes to start over twice.
        for count in [511, 2_000, 32_767, 1, 32_767, 5_000] {
            let numbers = first..first + count;
            for number in numbers.clone() {
                let runs = call_runs as *const () as usize;
                let copied = call_copied as *const () as usize;
                push(ring, &[&raw const number as usize, runs, copied, base + 0x4380]);
            }
            assert!(RAN.lock().unwrap().is_empty(), "a call ran before its turn");
            run_all();
            assert!(std::mem::take(&mut *RAN.lock().unwrap()).into_iter().eq(numbers));
            first += count;
        }
    }
}

/// The title's look-up of a size, with a table that names the pool.
unsafe fn items(_base: usize) {
    for (size, room) in [(40_000, 60_000), (61_000, 61_000), (0, 0)] {
        let entry = [0xfd0c_01efu32 as u64 | size << 32, 0];
        let table = [entry.as_ptr()];
        assert_eq!(items_room(table.as_ptr() as usize, 1, 0xfd0c_01ef, 1), room);
        assert_eq!(items_room(table.as_ptr() as usize, 1, 0x1234, 1), 1);
    }
}

/// The same look-up for the jobs. A queue takes 2,048 of them, so the pool stays below that.
unsafe fn sizes(_base: usize) {
    for (size, jobs, waited) in [(448, 1_792, 1_792), (900, 2_000, 3_600), (3_000, 3_000, 12_000), (0, 0, 0)] {
        let entry = [0xd984_b168u32 as u64 | size << 32, 0];
        let table = [entry.as_ptr()];
        assert_eq!(jobs_room(table.as_ptr() as usize, 1, 0xd984_b168, 1), jobs);
        let entry = [0x1174_1695u32 as u64 | size << 32, 0];
        let table = [entry.as_ptr()];
        assert_eq!(waited_room(table.as_ptr() as usize, 1, 0x1174_1695, 1), waited);
    }
}

unsafe fn stall(base: usize) {
    // SAFETY: the flag that sends the check to its break, and the frame that its code expects.
    unsafe {
        put(base + 0x744_6278, 2u8);
        octumbra_test_stall_frame(base + 0x227_9d93);
    }
}

const LOCK_FREE: u64 = 0xffff_ffff_0000_0000;

/// The lock as the title's first use of it makes it, and this thread's number for it.
unsafe fn prepare_lock(base: usize) {
    // SAFETY: the lock's own words, its guard, and this thread's block of the title's thread data.
    unsafe {
        put(base + ROOM_LOCK, LOCK_FREE);
        put(base + 0x77a_e4b0, 0x7fu64);
        put(base + 0x77a_e4b8, 0u32);
        put(base + 0x77a_e4c4, 0x3e8u32);
        put(base + 0x77a_e4c8, i32::MIN);
        put(thread_block() + 0x1454, 77i32);
        // Its wait goes through imports that nothing is bound to here: look again instead.
        code(base + 0xa7_c330, &[0xf3, 0x90, 0x31, 0xc0, 0xc3]);
    }
}

fn thread_block() -> usize {
    let blocks: usize;
    // SAFETY: the thread's array of static thread data.
    unsafe {
        std::arch::asm!("mov {}, gs:[0x58]", out(reg) blocks);
        get(blocks + crate::title_tls_index().unwrap() as usize * 8)
    }
}

/// What the set-up leaves for pool 1: a base that is only 64-byte aligned, as the correction needs one.
unsafe fn set_up(base: usize, memory: usize, marks: u64) {
    // SAFETY: the words the set-up writes, in its order.
    unsafe {
        put(base + MARKS + 8, marks);
        put(base + 0x77a_e310 + 8, memory + 64);
        put(base + 0x77a_e2a0 + 4, 0x40u32);
        put(base + READY, 1u8);
    }
}

fn take_room(base: usize) -> usize {
    // SAFETY: the title's function: size, from the top, alignment by number, alignment, pool.
    unsafe {
        let take: extern "system" fn(usize, u32, u32, usize, u32) -> usize = std::mem::transmute(base + 0x3_1e30);
        take(0x100, 1, 2, 0x100, 1)
    }
}

/// Four threads ask before the set-up. Each must get what it would have got afterwards.
unsafe fn room_asked_early(base: usize) {
    const SIZE: u64 = 0x10000;
    // SAFETY: as the callees.
    unsafe {
        prepare_lock(base);
        let threads: Vec<_> = (0..4)
            .map(|i| {
                std::thread::spawn(move || {
                    // SAFETY: this thread's own block.
                    put(thread_block() + 0x1454, 100 + i);
                    take_room(base)
                })
            })
            .collect();
        std::thread::sleep(Duration::from_millis(100));
        set_up(base, 0x1000_0000, SIZE << 32);
        let mut early: Vec<_> = threads.into_iter().map(|t| t.join().unwrap()).collect();
        assert_eq!(get::<u64>(base + ROOM_LOCK) >> 32, 0xffff_ffff, "the lock is still held");

        put(base + MARKS + 8, SIZE << 32);
        let mut after: Vec<_> = (0..4).map(|_| take_room(base)).collect();
        early.sort_unstable();
        after.sort_unstable();
        println!("early {early:x?}, after the set-up {after:x?}");
        assert_eq!(early, after);
        assert!(title_stops_notice().unwrap().contains(" 4 times"));
        assert!(title_stops_notice().is_none());
    }
}

/// Set up, with nothing left.
unsafe fn full_room(base: usize) {
    // SAFETY: as the callees.
    unsafe {
        prepare_lock(base);
        set_up(base, 0x1000_0000, 0x80 << 32 | 0x80);
    }
    take_room(base);
}

/// The set-up is over, and this pool got no marks. It must not wait.
unsafe fn unset_room(base: usize) {
    // SAFETY: as the callees.
    unsafe {
        prepare_lock(base);
        set_up(base, 0x1000_0000, 0);
    }
    take_room(base);
}

unsafe fn list_entries(base: usize) {
    // SAFETY: the interpreter's step for a list's entry, which leaves by a `ret` in place of its next step.
    unsafe {
        code(base + LIST_DONE_RVA + 5, &[0xc3]);
        let mut entries = [0usize; 8];
        entries[1] = 3; // The length, then the size of an entry, and the entries from +0x28 on.
        entries[2] = 8;
        entries[5..].copy_from_slice(&[70, 71, 72]);
        let step = |list: usize, entry: usize| {
            let mut stack = [9usize, list, entry, 9];
            let mut top = stack.as_ptr().wrapping_add(3) as usize;
            octumbra_test_script_step(base + 0x3de_39e2, &mut top);
            assert_eq!(top, stack.as_ptr().wrapping_add(2) as usize);
            assert_eq!((stack[0], stack[3]), (9, 9));
            std::hint::black_box(&mut stack)[1]
        };
        assert_eq!(step(entries.as_ptr() as usize, 1), 71);
        assert_eq!(step(entries.as_ptr() as usize, 3), 0);
        assert_eq!(step(0, 0), 0);
        assert_eq!(step(0, 5), 0);
        assert!(title_stops_notice().unwrap().contains("0 2 times"));
    }
}

/// A pool's size in the title's table, as [`JOBS_RVA`] and [`WAITED_RVA`] ask for it.
#[repr(C)]
struct Size {
    pool: u32,
    places: u32,
    next: usize,
}

const QUEUE: usize = 2_048;

/// The job system without its workers: both pools made by the title, and one empty queue. Jobs get a place and a turn
/// in the queue by the title's own code, and `run_jobs` runs them by it.
struct Jobs {
    base: usize,
    queue: *mut u32,
}

impl Jobs {
    unsafe fn make(base: usize, jobs: u32, waited: u32) -> Self {
        // SAFETY: the title's functions and words, with a heap of ours and waits that return at once.
        unsafe {
            bind_copies(base);
            idle(base, &[0x4fc_99c0, 0x4fd_9dd0, 0x4fd_9d80, 0x4f4_b620, 0x92_eca0]);
            send(base + 0x4f9_7130, plain as *const () as usize);
            send(base + 0x4fa_c3c0, given as *const () as usize);
            put(thread_block() + 8, 1u8);
            put(thread_block() + 0x1450, u32::MAX);
            let second = Box::leak(Box::new(Size { pool: 0x1174_1695, places: waited, next: 0 }));
            let first = Size { pool: 0xd984_b168, places: jobs, next: &raw const *second as usize };
            let buckets = Box::leak(Box::new([Box::leak(Box::new(first)) as *const Size]));
            put(base + 0xabb_eef0, Box::leak(Box::new([0, buckets.as_ptr() as usize, 1])).as_ptr());
            for make in [0x5b7_b060, 0x5b7_b0e0] {
                let make: extern "system" fn() = std::mem::transmute(base + make);
                make();
            }
            // The tail, a number for each place, then the jobs.
            let queue = aligned(16, 0x6008).cast::<u32>();
            put(base + 0x71b_fd00 + 8, queue);
            let this = Self { base, queue };
            this.empty_queue();
            this
        }
    }

    unsafe fn empty_queue(&self) {
        // SAFETY: the queue made above.
        unsafe {
            self.queue.write(0);
            for i in 0..QUEUE {
                self.queue.add(2 + i).write(i as u32);
            }
        }
    }

    /// Hands in a job that notes `number` when it runs. `flags` with 0x10 asks for a handle to wait for.
    unsafe fn hand_in(&self, number: &usize, flags: u32) -> u32 {
        let (runs, copied) = (call_runs as *const () as usize, call_copied as *const () as usize);
        let call = [&raw const *number as usize, runs, copied, self.base + 0x4380];
        let mut asked = [0u32; 10];
        asked[2] = flags;
        let mut handle = 0;
        // SAFETY: the title's function, with a call and options as its callers give them.
        unsafe {
            let hand_in: extern "system" fn(usize, *mut u32, *const [usize; 4], *const [u32; 10]) =
                std::mem::transmute(self.base + 0x5_48c0);
            hand_in(0, &mut handle, &call, &asked);
        }
        std::hint::black_box(handle)
    }

    /// Runs what is in the queue and gives back how many it were.
    unsafe fn run_all(&self) -> usize {
        // SAFETY: the queue's entries, which are jobs, and the title's function that a worker calls with each.
        unsafe {
            let run: extern "system" fn(usize) -> u8 = std::mem::transmute(self.base + 0x256_fa70);
            let count = self.queue.read() as usize;
            for i in 0..count {
                assert_eq!(self.queue.add(2 + i).read(), i as u32 + 1);
                assert_eq!(run(self.queue.byte_add(0x2008).cast::<usize>().add(i).read_unaligned()), 1);
            }
            self.empty_queue();
            count
        }
    }

    unsafe fn taken(&self, pool: usize) -> u32 {
        // SAFETY: the count of a pool that the title made.
        unsafe { get(get::<usize>(self.base + pool) + 0x10) }
    }
}

const JOB_POOL: usize = 0x764_a8f0;
const WAITED_POOL: usize = 0x98f_14e8;

extern "system" fn given(_heap: usize, size: usize, align: usize) -> *mut u128 {
    aligned(align, size)
}

/// As many jobs at once as the title has places for, then more. Each must run once.
unsafe fn jobs(base: usize, answered: bool) {
    // SAFETY: as `Jobs`.
    unsafe {
        let jobs = Jobs::make(base, 448, 1_024);
        let numbers: Vec<usize> = (0..1_792).collect();
        for (i, count) in [448, 1, if answered { 1_792 } else { 449 }, 448].into_iter().enumerate() {
            if i == 2 {
                println!("{NORMAL_DONE}");
            }
            for number in &numbers[..count] {
                jobs.hand_in(number, 0);
            }
            assert_eq!(jobs.taken(JOB_POOL) as usize, count);
            assert!(RAN.lock().unwrap().is_empty());
            assert_eq!(jobs.run_all(), count);
            assert!(std::mem::take(&mut *RAN.lock().unwrap()).into_iter().eq(0..count));
            assert_eq!(jobs.taken(JOB_POOL), 0);
        }
    }
}

/// The same for jobs that somebody waits for. Their handles stay until they are given back, which nobody does here.
unsafe fn waited(base: usize, answered: bool) {
    // SAFETY: as `Jobs`.
    unsafe {
        let jobs = Jobs::make(base, 448, 100);
        let numbers: Vec<usize> = (0..400).collect();
        for part in [0..100, if answered { 100..400 } else { 100..101 }] {
            let handles: std::collections::BTreeSet<_> =
                numbers[part.clone()].iter().map(|n| jobs.hand_in(n, 0x10)).collect();
            assert_eq!(handles.len(), part.len(), "a handle was given out twice");
            assert_eq!(jobs.taken(WAITED_POOL) as usize, part.end);
            jobs.run_all();
            assert!(std::mem::take(&mut *RAN.lock().unwrap()).into_iter().eq(part));
            println!("{NORMAL_DONE}");
        }
    }
}

/// Takes out what waits in the upload queues. Three queues in turn first, as the title does it. Then the last queue of
/// a list while another list still holds one.
unsafe fn queues(base: usize) {
    #[repr(C)]
    struct Queue {
        room: u32,
        count: u32,
        first: u32,
        _gap: u32,
        items: *const *const usize,
        owner: usize,
        listed: u32,
    }
    extern "system" fn uploads(item: *const usize, _about: usize) -> u8 {
        // SAFETY: the item's number behind its table.
        RAN.lock().unwrap().push(unsafe { *item.add(1) });
        1
    }
    const LISTED: usize = 0x763_a938;
    // SAFETY: the title's function with a list as it keeps one, at the end of readable memory.
    unsafe {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc};
        bind_copies(base);
        let table: &'static [usize; 3] = Box::leak(Box::new([0, 0, uploads as *const () as usize]));
        let queue = |numbers: &[usize]| {
            let items: Vec<*const usize> = numbers
                .iter()
                .map(|&n| {
                    let mut item = [0usize; 0x20];
                    item[..2].copy_from_slice(&[table.as_ptr() as usize, n]);
                    Box::leak(Box::new(item)).as_ptr()
                })
                .collect();
            let count = items.len() as u32;
            let items = items.leak().as_ptr();
            let queue = Queue { room: count, count, first: 0, _gap: 0, items, owner: 0, listed: 1 };
            Box::leak(Box::new(queue)) as *mut Queue
        };
        let memory = VirtualAlloc(std::ptr::null(), 0x2_0000, MEM_RESERVE, PAGE_READWRITE);
        let list = VirtualAlloc(memory, 0x1_0000, MEM_COMMIT, PAGE_READWRITE).cast::<u32>();
        let take_out: extern "system" fn(*mut u32) = std::mem::transmute(base + 0x53f_ea70);
        let run = |queues: &[*mut Queue], listed: u8| {
            list.add(1).write(queues.len() as u32);
            for (i, queue) in queues.iter().enumerate() {
                list.add(2).cast::<*mut Queue>().add(i).write(*queue);
            }
            put(base + LISTED, listed);
            take_out(list);
            for &queue in queues {
                assert_eq!(((*queue).count, (*queue).listed), (0, 0));
            }
            assert_eq!(list.add(1).read(), 0);
            assert_eq!(get::<u8>(base + LISTED), listed - queues.len() as u8);
            std::mem::take(&mut *RAN.lock().unwrap())
        };
        assert_eq!(run(&[queue(&[1, 2, 3]), queue(&[4]), queue(&[5, 6])], 3), [1, 4, 5, 2, 6, 3]);
        assert_eq!(run(&[queue(&[7])], 1), [7]);
        println!("{NORMAL_DONE}");
        assert_eq!(run(&[queue(&[8, 9])], 2), [8, 9]);
    }
}

/// Looks at a list of requests whose objects are ready, not ready, or go away meanwhile.
unsafe fn request(base: usize) {
    #[repr(C)]
    struct Pool {
        storage: usize,
        size: u32,
        count: u32,
        used: u32,
        _gap: u32,
        make: usize,
        free: u64,
        handles: usize,
    }
    // SAFETY: the title's words and function. What it calls answers with constants, and nothing locks.
    unsafe {
        idle(base, &[0x4b40, 0x4d9_dab0, 0x52e_2b10, 0x4ef_6280, 0x13b_42f0]);
        code(base + 0x50e_a240, &[0xb0, 1, 0xc3]);
        code(base + 0x4dd_7540, &[0x31, 0xc0, 0xc3]);
        let part = [0u8; 0x400];
        send(base + 0x4fd_f400, answers_part as *const () as usize);
        PART.store(part.as_ptr() as usize, Ordering::Relaxed);
        // What it calls between its two looks at the object takes the object of request 5 away.
        send(base + 0x13b_4310, empties as *const () as usize);
        let look: extern "system" fn(usize) = std::mem::transmute(base + 0x1ec_84f0);
        // The top bit of the object's flags: not ready yet.
        let (ready, not_ready, entity) = ([0u8; 0x40], [0x80u8; 0x40], [0u8; 0x100]);
        let run = |requests: &[(u32, &[u8; 0x40])]| {
            let mut storage = vec![[0u64; 7]; requests.len()];
            let mut handles = vec![0u32; requests.len()];
            let mut listed: Vec<usize> = Vec::new();
            for (place, (kind, object)) in storage.iter_mut().zip(requests) {
                place[0] = u64::from(*kind);
                place[2] = object.as_ptr() as u64;
                place[5] = entity.as_ptr() as u64;
                listed.push(place.as_ptr() as usize);
            }
            let pool = Pool {
                storage: storage.as_ptr() as usize, size: 56, count: requests.len() as u32, used: requests.len() as u32,
                _gap: 0, make: 0, free: 0xff_fffe, handles: handles.as_mut_ptr() as usize,
            };
            put(base + 0x761_2d88, &raw const pool);
            put(base + 0x761_2db4, requests.len() as u32);
            put(base + 0x761_2db8, listed.as_mut_ptr());
            put(base + 0x761_2dc0, requests.len() as u32);
            look(0);
            let left = get::<u32>(base + 0x761_2dc0) as usize;
            assert_eq!(get::<u32>(&raw const pool.used as usize) as usize, left);
            listed[..left].iter().map(|&at| get::<u32>(at)).collect::<Vec<_>>()
        };
        assert!(run(&[(1, &ready)]).is_empty());
        assert_eq!(run(&[(1, &not_ready)]), [1]);
        assert_eq!(run(&[(1, &ready), (2, &not_ready), (3, &ready), (4, &not_ready)]), [4, 2]);
        println!("{NORMAL_DONE}");
        assert_eq!(run(&[(1, &not_ready), (5, &ready), (2, &ready)]), [1, 5]);
    }
}

static PART: AtomicUsize = AtomicUsize::new(0);

extern "system" fn answers_part(_handle: u32) -> usize {
    PART.load(Ordering::Relaxed)
}

extern "system" fn empties(request: *mut u64, _: u32) {
    // SAFETY: the request that the title looks at.
    unsafe {
        if request.read_volatile() as u32 == 5 {
            request.add(2).write_volatile(0);
        }
    }
}

/// One entity with one part of number `column`, `stride` bytes each, kept in the pool at `pool` of `pools`.
/// Its handle finds the part, and `NO_PART` in its place in the table finds none.
unsafe fn one_part(words: [usize; 3], column: usize, pool: usize, part: usize) -> &'static mut [u16; 0x100] {
    let table = Box::leak(Box::new([NO_PART; 0x100]));
    table[column] = 0;
    let pools = Box::leak(Box::new([0usize; 0x100]));
    pools[pool / 8] = part;
    // SAFETY: the title's words for the parts of a kind of entity.
    unsafe {
        put(words[0], 0x80u32);
        put(words[1], table.as_ptr());
        put(words[2], pools.as_ptr());
    }
    table
}

const NO_PART: u16 = 0xffff;

/// An entity as the title aligns it, with its handle and its kind.
#[repr(C, align(16))]
struct Entity([u8; 0x100]);

fn entity(handle: u32) -> Entity {
    let mut entity = Entity([0; 0x100]);
    entity.0[0x30] = 3;
    entity.0[0x9c..0xa0].copy_from_slice(&handle.to_le_bytes());
    entity
}

/// Whether the search wants a vehicle: one that fits, one that does not, then one without what is looked at.
unsafe fn vehicle(base: usize, part_without: bool) {
    // SAFETY: the title's words and function, with the flags that lead straight to the component.
    unsafe {
        let mut seats = [0usize; 16];
        let part = Box::leak(Box::new([0usize; 0x100]));
        part[0x650 / 8] = seats.as_ptr() as usize;
        let words = [0xabb_eecc, 0xabb_eed8, 0xabb_eee8].map(|rva| base + rva);
        let table = one_part(words, 0x46, 0x460, part.as_ptr() as usize);
        type Wanted = extern "system" fn(*const Entity, u32, u32, u8, u8, u8, u8, u8, u8, u8) -> u8;
        let wanted: Wanted = std::mem::transmute(base + 0x4be_ba70);
        let vehicle = entity(0x6_0000);
        let ask = || wanted(&vehicle, 1, 1, 0, 0, 1, 1, 0, 0, 1);
        (seats[4], seats[9], seats[7]) = (5, 5, 6);
        std::hint::black_box(&mut seats);
        assert_eq!(ask(), 1);
        seats[9] = 7;
        std::hint::black_box(&mut seats);
        assert_eq!(ask(), 0);
        println!("{NORMAL_DONE}");
        if part_without {
            put(&raw mut part[0x650 / 8] as usize, 0usize);
        } else {
            put(&raw mut table[0x46] as usize, NO_PART);
        }
        assert_eq!(ask(), 0);
    }
}

unsafe fn active(base: usize) {
    // SAFETY: the title's words and function.
    unsafe {
        let part = Box::leak(Box::new([0u8; 0x100]));
        let words = [0xabb_e024, 0xabb_e030, 0xabb_e040].map(|rva| base + rva);
        let table = one_part(words, 0xd, 0xd0, part.as_ptr() as usize);
        let inactive: extern "system" fn(*const Entity) -> u8 = std::mem::transmute(base + 0x69_af10);
        let entity = entity(0x8_0000);
        for (flags, answer) in [(0u8, 1), (1, 0), (0xfe, 1), (0xff, 0)] {
            put(&raw mut part[0x20] as usize, flags);
            assert_eq!(inactive(&entity), answer);
        }
        println!("{NORMAL_DONE}");
        put(&raw mut table[0xd] as usize, NO_PART);
        assert_eq!(inactive(&entity), 1);
    }
}

unsafe fn writhes(base: usize) {
    // SAFETY: the title's words and function.
    unsafe {
        let part = Box::leak(Box::new([0u8; 0x1000]));
        let words = [0xabb_eecc, 0xabb_eed8, 0xabb_eee8].map(|rva| base + rva);
        let table = one_part(words, 0x25, 0x250, part.as_ptr() as usize);
        let writhes: extern "system" fn(*const Entity) -> u8 = std::mem::transmute(base + 0x44f_4190);
        let entity = entity(0x6_0000);
        for (flags, answer) in [(0u8, 0), (0x40, 1), (0xbf, 0), (0xff, 1)] {
            put(&raw mut part[0xe5d] as usize, flags);
            assert_eq!(writhes(&entity), answer);
        }
        assert_eq!(writhes(std::ptr::null()), 0);
        println!("{NORMAL_DONE}");
        put(&raw mut table[0x25] as usize, NO_PART);
        assert_eq!(writhes(&entity), 0);
    }
}

static JUNCTION_LOADED: AtomicUsize = AtomicUsize::new(0);

extern "system" fn answers_junction(_handle: u32) -> usize {
    JUNCTION_LOADED.load(Ordering::Relaxed)
}

extern "system" fn answers_yes() -> u8 {
    1
}

extern "system" fn twice(_road: usize, along: f32, _: u8) -> f32 {
    2.0 * along
}

/// The nearest place of the road: the vehicle's own, 1.5 along.
extern "system" fn nearest(_road: usize, from: *const Four, to: *mut Four, whole: *mut i32, rest: *mut f32) -> u8 {
    // SAFETY: the title's own variables.
    unsafe {
        to.write(from.read());
        whole.write(1);
        rest.write(0.5);
    }
    1
}

#[repr(C, align(32))]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Four([f32; 4]);

#[repr(C, align(32))]
struct Bytes<const N: usize>([u8; N]);

/// The distance to a junction from place `at` of a road, or from none yet: with its record loaded, for a road without a
/// junction, and with the record gone.
unsafe fn junction(base: usize, at: i32) {
    // SAFETY: the title's function. All it calls and reads is ours.
    unsafe {
        let mut entry = Bytes([0u8; 0x100]);
        put(&raw mut entry as usize + 0x8c, 4f32);
        let mut loaded = Bytes([0u8; 0x100]);
        put(&raw mut loaded as usize + 0x18, &raw const entry as usize);
        let mut road = Bytes([0u8; 0x1700]);
        put(&raw mut road as usize + 0x15f4, 4i32);
        put(&raw mut road as usize + 0x160c, 7i32);
        let mut driver = Bytes([0u8; 0x800]);
        put(&raw mut driver as usize + 0x700, &raw const road as usize);
        put(&raw mut driver as usize + 0x6e8, 1i16);
        PART.store(&raw const driver as usize, Ordering::Relaxed);
        let mut query = Bytes([0u8; 0x100]);
        let ask_at = &raw mut query as usize;
        put(ask_at + 0x3c, 1f32);
        put(ask_at + 0xb4, 7i32);
        put(ask_at + 0xb8, 4i32);
        put(ask_at + 0xbc, at);
        put(ask_at + 0xc0, at);
        send(base + 0x4e2_4670, answers_part as *const () as usize);
        send(base + 0x4f4_a7f0, answers_junction as *const () as usize);
        send(base + 0x4f4_a750, twice as *const () as usize);
        send(base + 0x4eb_5740, answers_yes as *const () as usize);
        code(base + 0x4f4_aa40, &[0x31, 0xc0, 0xc3]);
        send(base + 0x51b_06a0, nearest as *const () as usize);
        let vehicle = Bytes([0u8; 0x1000]);
        let mut entity = entity(0x8_0000);
        entity.0[0x30] = 2;
        type Distance = extern "system" fn(*const Bytes<0x1000>, *const Entity, usize, *mut f32, *mut f32) -> u8;
        let distance: Distance = std::mem::transmute(base + 0x4f4_a2f0);
        let ask = |junction: usize, number: i8| {
            JUNCTION_LOADED.store(junction, Ordering::Relaxed);
            put(ask_at + 0xc9, number);
            let (mut near, mut far) = (0f32, 0f32);
            let found = distance(&vehicle, &entity, ask_at, &mut near, &mut far);
            (found, near, far)
        };
        let step = get::<f32>(base + 0x5fc_6ed8);
        let with = match at {
            3 => (1, 3.0, -1.0),
            0 => (0, 2.0 * step - 5.0, (4.0 - 2.0 * step) / 4.0),
            _ => (1, -2.0, 0.25),
        };
        assert_eq!(ask(&raw const loaded as usize, 0), with);
        let without = ask(&raw const loaded as usize, -1);
        println!("{NORMAL_DONE}");
        assert_eq!(ask(0, 0), without);
    }
}

/// Counts the parts of an object that have a mark, with one part missing in between.
unsafe fn part(base: usize) {
    // SAFETY: the title's function with an object of ours. Its clock is answered with 0.
    unsafe {
        code(base + 0x4fd_53c0, &[0x31, 0xc0, 0xc3]);
        let count: extern "system" fn(usize) = std::mem::transmute(base + 0xf4_e5e0);
        let mut one = Bytes([0u8; 0x100]);
        put(&raw mut one as usize + 0x58, 0x1_ffffu32);
        let mut marked = Bytes([0u8; 0x100]);
        put(&raw mut marked as usize + 0x58, 0x1_ffffu32);
        put(&raw mut marked as usize + 0xa6, 2u8);
        let [one, marked] = [&raw const one as usize, &raw const marked as usize];
        let mut object = Box::new(Bytes([0u8; 0xc000]));
        let object = &raw mut *object as usize;
        put(object + 0x2a78, 0x1_ffffu32);
        put(object + 0x6b78, 1u32);
        let counted = |parts: &[usize]| {
            put(object + 0x18, parts.as_ptr());
            put(object + 0x20, parts.len() as u16);
            count(object);
            get::<u8>(object + 0xb214)
        };
        assert_eq!(counted(&[one, marked, marked]), 2);
        println!("{NORMAL_DONE}");
        assert_eq!(counted(&[marked, 0, one, 0, marked, marked]), 3);
    }
}

extern "system" fn moves(made: *mut Four, ground: *const Four) -> *mut Four {
    // SAFETY: the title's variable, and the ground it read.
    unsafe { made.write_unaligned(ground.read_unaligned()) };
    made
}

unsafe fn ground(base: usize) {
    // SAFETY: the title's code from the read of the ground on. The end of the loop returns to the test.
    unsafe {
        send(base + 0x26_e850, moves as *const () as usize);
        code(base + GROUND_STILL_RVA, &[0x48, 0x81, 0xc4, 0, 1, 0, 0, 0x5e, 0xc3]); // add rsp,0x100; pop rsi; ret
        let speed = Four([1.0, 2.0, 3.0, 4.0]);
        let mut made = Four([0.0; 4]);
        octumbra_test_wheel(base + GROUND_RVA, &(&raw const speed as usize), &mut made);
        assert_eq!(made, speed);
        println!("{NORMAL_DONE}");
        made = Four([0.0; 4]);
        octumbra_test_wheel(base + GROUND_RVA, &0, &mut made);
        assert_eq!(made, Four([0.0; 4]));
    }
}

static LET_GO: AtomicUsize = AtomicUsize::new(0);
static ENDED: AtomicUsize = AtomicUsize::new(0);
static WHEELS: AtomicUsize = AtomicUsize::new(0);

fn let_go() {
    // SAFETY: the title's function, with the wheels of the test.
    let title: extern "system" fn(usize) = unsafe { std::mem::transmute(LET_GO.load(Ordering::Relaxed)) };
    title(WHEELS.load(Ordering::Relaxed));
}

/// Ends the object. Another thread lets go of the same wheels meanwhile.
extern "system" fn ends(_object: usize, _: u32) {
    if ENDED.fetch_add(1, Ordering::Relaxed) == 0 {
        std::thread::spawn(let_go).join().unwrap();
    }
}

unsafe fn touched(base: usize) {
    let table = [0, ends as *const () as usize];
    let object = [table.as_ptr() as usize];
    let mut contacts = Bytes([7u8; 0x200]);
    let mut wheel = Bytes([0u8; 0x1000]);
    // SAFETY: the title's function. It reads and writes the fields set here.
    unsafe {
        put(&raw mut wheel as usize + 0xb2a, 0u16);
        let list = [&raw const wheel as usize; 2];
        let wheels = &raw mut contacts as usize;
        put(wheels + 0x94, 2i32);
        put(wheels + 0x98, list.as_ptr());
        LET_GO.store(base + 0x518_d310, Ordering::Relaxed);
        WHEELS.store(wheels, Ordering::Relaxed);
        for round in 0..3 {
            put(wheels + 0xc0, object.as_ptr());
            ENDED.store(0, Ordering::Relaxed);
            let_go();
            assert_eq!((ENDED.load(Ordering::Relaxed), get::<usize>(wheels + 0xc0)), (1, 0), "round {round}");
        }
        let_go();
        assert_eq!(ENDED.load(Ordering::Relaxed), 1);
        assert_eq!(std::slice::from_raw_parts(wheels as *const u8, 0x94), [7; 0x94]);
    }
}

/// Whether a model is there: by the table, by its bit, by neither, and for "no model".
unsafe fn model(base: usize) {
    // SAFETY: the title's words and function. The look-up it asks last answers "none".
    unsafe {
        let (mut table, bits) = ([u32::MAX; 64], [1u32 << 6, 0]);
        table[5] = 9;
        put(base + 0xabc_c598, table.as_ptr());
        put(base + 0xabc_c5a0, bits.as_ptr());
        code(base + 0x4da_2430, &[0x31, 0xc0, 0xc3]);
        let loaded: extern "system" fn(u32) -> u8 = std::mem::transmute(base + 0x4e6_8560);
        assert_eq!([5, 6, 7, 0x1000_0005, 0x2000_0007].map(|model| loaded(model)), [1, 1, 0, 1, 0]);
        println!("{NORMAL_DONE}");
        assert_eq!(loaded(0x0fff_ffff), 0);
        assert_eq!(loaded(0xffff_ffff), 0);
    }
}

const RECORDS_END: usize = RECORDS + RECORDS_MOST * 32;

/// The list's words with `used` records and `batches` batches in it.
unsafe fn fill_visible(base: usize, used: usize, batches: u32) {
    // SAFETY: the title's words.
    unsafe {
        put(base + RECORDS_NEXT, base + RECORDS + used * 32);
        put(base + BATCHES_USED, batches);
    }
}

unsafe fn visible_used(base: usize) -> usize {
    // SAFETY: the list's next pointer.
    unsafe { get::<usize>(base + RECORDS_NEXT).wrapping_sub(base + RECORDS) / 32 }
}

/// Shows an object by the title's function. What it does with the finished record behind that is left out.
unsafe fn showing(base: usize) -> extern "system" fn(*const u32) -> usize {
    // SAFETY: the title's function.
    unsafe {
        idle(base, &[0x4f2_ab60]);
        std::mem::transmute(base + SHOW_RVA)
    }
}

fn object() -> [u32; 64] {
    let mut object = [0; 64];
    object[0xa4 / 4] = 0x7ffe; // No model of its own to look up.
    object
}

unsafe fn visible(base: usize) {
    const { assert!(RECORDS_END == RECORDS_NEXT) };
    // SAFETY: the title's list and function.
    unsafe {
        let show = showing(base);
        let objects = [object(); 4];
        for (first, count) in [(0, 3), (RECORDS_MOST - 1, 1)] {
            fill_visible(base, first, 0);
            for (i, object) in objects[..count].iter().enumerate() {
                show(object.as_ptr());
                let record: [usize; 4] = get(base + RECORDS + (first + i) * 32);
                assert_eq!(record[..2], [object.as_ptr() as usize, 0x1_3dcc_cccd]);
                assert_ne!(record[3], 0);
            }
            assert_eq!(visible_used(base), first + count);
        }
        println!("{NORMAL_DONE}");
        for object in &objects {
            show(object.as_ptr());
            assert_eq!(visible_used(base), RECORDS_MOST);
        }
        assert!(title_stops_notice().unwrap().contains("full list 4 times"));
    }
}

/// A job that adds to the list, and a batch of `count` records that start with `first`.
unsafe fn job_and_batch(base: usize, first: usize, count: usize) -> ([usize; 1], Vec<[usize; 4]>) {
    let settings = vec![0usize; 0x2_8598 / 8].leak();
    settings[NEXT_AT / 8] = base + RECORDS_NEXT;
    settings[NEXT_AT / 8 + 2] = base + BATCHES;
    settings[NEXT_AT / 8 + 3] = base + BATCHES_USED;
    let mut batch = vec![[0usize; 4]; count + 1];
    batch[0][0] = 320 | count << 32;
    for i in 0..count {
        // The records begin 16 bytes into the batch.
        batch[i][2..].fill(first + i);
        batch[i + 1][..2].fill(first + i);
    }
    ([settings.as_ptr() as usize], batch)
}

const BATCHES: usize = BATCHES_USED - BATCHES_MOST * 16;

type ShowBatch = extern "system" fn(*const usize, *mut u32) -> usize;

unsafe fn visible_batch(base: usize) {
    // SAFETY: the title's list and function.
    unsafe {
        bind_copies(base);
        let show: ShowBatch = std::mem::transmute(base + SHOW_BATCH_RVA);
        // The records in use before, those of the batch, and those that must be kept.
        const MOST: usize = RECORDS_MOST;
        for (used, count, kept) in
            [(0, 3, 3), (7, 0, 0), (100, 320, 320), (MOST - 10, 10, 10), (MOST - 5, 10, 5), (MOST, 10, 0)]
        {
            if kept < count {
                println!("{NORMAL_DONE}");
            }
            fill_visible(base, used, 2);
            std::ptr::write_bytes((base + BATCHES) as *mut u8, 0, 0x100);
            let (job, mut batch) = job_and_batch(base, 1_000, count);
            show(job.as_ptr(), batch.as_mut_ptr().cast());
            assert_eq!(visible_used(base), used + kept);
            for i in 0..kept {
                assert_eq!(get::<[usize; 4]>(base + RECORDS + (used + i) * 32), [1_000 + i; 4]);
            }
            let noted: [usize; 2] = get(base + BATCHES + 2 * 16);
            let added = kept != 0;
            assert_eq!(noted, if added { [base + RECORDS + used * 32, kept] } else { [0, 0] });
            assert_eq!(get::<u32>(base + BATCHES_USED), 2 + u32::from(added));
        }
        assert!(title_stops_notice().unwrap().contains("full list 15 times"));
    }
}

/// The last place for a batch, and a batch behind it.
unsafe fn visible_batches(base: usize) {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(5));
        std::process::exit(HANGS);
    });
    // SAFETY: the title's list and function.
    unsafe {
        bind_copies(base);
        let show: ShowBatch = std::mem::transmute(base + SHOW_BATCH_RVA);
        fill_visible(base, 0, BATCHES_MOST as u32 - 1);
        for _ in 0..3 {
            let (job, mut batch) = job_and_batch(base, 1, 4);
            show(job.as_ptr(), batch.as_mut_ptr().cast());
            assert_eq!((visible_used(base), get::<u32>(base + BATCHES_USED)), (4, BATCHES_MOST as u32));
            println!("{NORMAL_DONE}");
        }
    }
}

/// Eight threads show more than there is room for, one by one and in batches.
unsafe fn visible_threads(base: usize) {
    // SAFETY: the title's list and functions.
    unsafe {
        bind_copies(base);
        let show = showing(base);
        let show_batch: ShowBatch = std::mem::transmute(base + SHOW_BATCH_RVA);
        let objects = [object(); 8];
        for _ in 0..20 {
            fill_visible(base, 0, 0);
            std::ptr::write_bytes((base + BATCHES) as *mut u8, 0, BATCHES_MOST * 16);
            std::ptr::write_bytes((base + RECORDS) as *mut u8, 0, RECORDS_MOST * 32);
            let before = LEFT_OUT.load(Ordering::Relaxed);
            std::thread::scope(|s| {
                for (i, object) in objects.iter().enumerate() {
                    let at = object.as_ptr() as usize;
                    s.spawn(move || {
                        for _ in 0..200 {
                            let (job, mut batch) = job_and_batch(base, 1, 20 + i);
                            show_batch(job.as_ptr(), batch.as_mut_ptr().cast());
                            for _ in 0..20 {
                                show(at as *const u32);
                            }
                        }
                    });
                }
            });
            let asked: usize = (0..8).map(|i| 200 * (40 + i)).sum();
            let left_out = (LEFT_OUT.load(Ordering::Relaxed) - before) as usize;
            assert_eq!((visible_used(base), left_out), (RECORDS_MOST, asked - RECORDS_MOST));
            assert!((0..RECORDS_MOST).all(|i| get::<usize>(base + RECORDS + i * 32) != 0));
        }
    }
}
