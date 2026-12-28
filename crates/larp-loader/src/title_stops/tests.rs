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
);
unsafe extern "system" {
    fn octumbra_test_stall_frame(at: usize);
    fn octumbra_test_script_step(at: usize, top: *mut usize);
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
    code
}

#[test]
#[ignore = "needs the title's program in LARP_TEST_IMAGE"]
fn the_title_stops_without_the_answers_and_goes_on_with_them() {
    const DIFFERS: i32 = 101;
    let cases = [
        ("pool", false, STOPPED), ("pool", true, 0),
        ("stall", false, STOPPED), ("stall", true, 0),
        ("room", false, STOPPED), ("room", true, 0),
        ("list", false, FAULTED), ("list", true, 0),
        ("placed", false, STOPPED), ("placed", true, 0),
        ("waits", false, DIFFERS), ("waits", true, 0),
        ("items", true, 0),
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
            assert_eq!(enable_title_stops(TITLE_HASH, base, true), [true; 7]);
        }
        match case {
            "pool" => pool(base),
            "placed" => placed(base),
            "items" => items(base),
            "waits" => waits(base),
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

/// The title's look-up of a size, with a table that names the pool.
unsafe fn items(_base: usize) {
    for (size, room) in [(40_000, 60_000), (61_000, 61_000), (0, 0)] {
        let entry = [0xfd0c_01efu32 as u64 | size << 32, 0];
        let table = [entry.as_ptr()];
        assert_eq!(items_room(table.as_ptr() as usize, 1, 0xfd0c_01ef, 1), room);
        assert_eq!(items_room(table.as_ptr() as usize, 1, 0x1234, 1), 1);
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
