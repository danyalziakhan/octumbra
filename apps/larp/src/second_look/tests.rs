use super::*;
use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::AtomicU32;

#[test]
fn the_second_set_stays_half_a_cycle_away() {
    assert_eq!([0, 1, 15, 16, 31].map(half_a_cycle_on), [16, 17, 31, 0, 15]);
}

#[test]
fn only_what_belongs_to_the_probes_moves_to_the_second_set() {
    let trace = 0x356_b6b0;
    let to = |by, place, bytes| aim(&Named { by, to: BLOCK + place, bytes, code: false }, 0x10_0000).unwrap();
    assert_eq!(to(trace, 0x4e8, 8), Some(0x10_04e8));
    assert_eq!(to(trace, COUNTER, 4), Some(0x10_01c0));
    // Shared memory, the sizes and the switch are the title's, but for the functions that make and end the memory.
    assert_eq!([0x1c8, 0x638, 0x150, 0x0d8].map(|place| to(trace, place, 8)), [None; 4]);
    assert_eq!([0x1c8, 0x638, 0x150].map(|place| to(DESTROY + 0x10, place, 8)), [0x1c8, 0x638, 0x150].map(|p| Some(0x10_0000 + p)));
    assert_eq!(to(CREATE + 0x10, 0x0d8, 1), None);
    // One access to memory of both kinds cannot be split.
    assert!(aim(&Named { by: trace, to: BLOCK + 0x388, bytes: 32, code: false }, 0x10_0000).is_err());
    // Only the creating function's calls are answered here.
    let call = |by| aim(&Named { by, to: 0x164_7940, bytes: 0, code: true }, 0x10_0000).unwrap();
    assert!(call(CREATE + 0x10).is_some() && call(trace).is_none());
    // The global tables are bound here for every step.
    assert!(aim(&Named { by: trace, to: BIND, bytes: 0, code: true }, 0x10_0000).unwrap().is_some());
}

extern "win64" fn gives_up_at_zero(left: usize) -> usize {
    if left == 0 {
        // SAFETY: runs under `octumbra_guarded` below, and no frame holds anything to drop.
        unsafe { octumbra_give_up(SAVED.as_ptr()) }
    }
    std::hint::black_box(gives_up_at_zero(std::hint::black_box(left - 1)) + 1)
}

extern "win64" fn comes_back(_: usize) -> usize {
    5
}

/// What the title's functions made, by address: how often it was released.
static MADE_HERE: Mutex<Vec<(usize, u32)>> = Mutex::new(Vec::new());
static CALLS: AtomicU32 = AtomicU32::new(0);
/// The call that fails, counted from 1.
static FAILS_AT: AtomicU32 = AtomicU32::new(0);

/// An object with the fields the program reads, or null at the call that is to fail.
fn object(fields: &[(usize, usize)]) -> usize {
    if CALLS.fetch_add(1, Ordering::Relaxed) + 1 == FAILS_AT.load(Ordering::Relaxed) {
        return 0;
    }
    let words: &mut [usize; 16] = Box::leak(Box::new([0; 16]));
    fields.iter().for_each(|&(at, value)| words[at / 8] = value);
    let at = words.as_ptr() as usize;
    MADE_HERE.lock().unwrap().push((at, 0));
    at
}

fn view_of(resource: usize) -> usize {
    static NAMES: AtomicU32 = AtomicU32::new(1);
    let name = u64::from(NAMES.fetch_add(1, Ordering::Relaxed));
    let record = Box::leak(Box::new([u64::from(u32::from_le_bytes(*b"vVIE")) | name << 32, 1, 0, 0]));
    object(&[(8, resource), (0x18, record.as_ptr() as usize)])
}

fn resource_with_view() -> usize {
    let resource = Box::leak(Box::new([0usize; 16]));
    let at = resource.as_ptr() as usize;
    let view = view_of(at);
    if view == 0 {
        return 0;
    }
    resource[0x28 / 8] = view;
    // A number of its own among the title's records.
    resource[0x10 / 8] = 0x20_0000;
    // Released as a part of its owner.
    MADE_HERE.lock().unwrap().pop();
    at
}

extern "win64" fn fake_texture(_: A, _: A, existing: A, _: A, _: A, _: A, _: A, _: A) -> A {
    fake_release(existing);
    let resource = resource_with_view();
    if resource == 0 { 0 } else { object(&[(8, resource)]) }
}

fn fake_buffer_object() -> usize {
    let resource = resource_with_view();
    if resource != 0 {
        MADE_HERE.lock().unwrap().push((resource, 0));
    }
    resource
}

extern "win64" fn fake_buffer(_: A, _: A, _: A, _: A, _: A, _: A, existing: A) -> A {
    fake_release(existing);
    fake_buffer_object()
}

extern "win64" fn fake_own_buffer(_: A, _: A, _: A, _: A, _: A, _: A, _: A, _: A, existing: A) -> A {
    fake_release(existing);
    fake_buffer_object()
}

extern "win64" fn fake_view_of_texture(texture: A, _: A, existing: A) -> A {
    fake_release(existing);
    // SAFETY: a texture made above.
    view_of(unsafe { ((texture + 8) as *const usize).read() })
}

extern "win64" fn fake_view(resource: A, _: A, existing: A) -> A {
    fake_release(existing);
    view_of(resource)
}

extern "win64" fn fake_release(object: A) {
    if object != 0 {
        let mut made = MADE_HERE.lock().unwrap();
        made.iter_mut().find(|(at, _)| *at == object).expect("a released object was made here").1 += 1;
    }
}

extern "win64" fn nothing() -> usize {
    0
}

extern "win64" fn made_constants() -> usize {
    1
}

extern "win64" fn layers_less_one() -> usize {
    3
}

extern "win64" fn thread_number() -> usize {
    1
}

extern "win64" fn width() -> usize {
    1472
}

extern "win64" fn height() -> usize {
    832
}

extern "win64" fn view_size() -> usize {
    static SIZE: [u32; 64] = [2; 64];
    SIZE.as_ptr() as usize
}

unsafe fn stand_in(base: usize, rva: usize, with: *const ()) {
    let mut jump = [0xffu8, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    jump[6..].copy_from_slice(&(with as usize as u64).to_le_bytes());
    // SAFETY: the beginning of a function of the mapped image, which no thread runs.
    unsafe {
        let old = std::slice::from_raw_parts((base + rva) as *const u8, jump.len()).to_vec();
        larp_loader::callhook::patch_bytes(base + rva, &old, &jump).unwrap();
    }
}

/// All functions outside of the copied code that record the probes' work.
const CALLED: [usize; 46] = [
    0x003_7a50, 0x005_6a20, 0x005_6cb0, 0x03a_8100, 0x0ad_58c0, 0x200_ad60, 0x200_ae00, 0x200_e810, 0x202_e7d0,
    0x202_e880, 0x248_ca90, 0x249_d0f0, 0x249_d1a0, 0x326_de20, 0x326_e300, 0x329_b5c0, 0x4d9_dcb0, 0x4da_8e20,
    0x4db_ce00, 0x4e6_c030, 0x4e8_8f60, 0x4e8_9080, 0x4ee_01b0, 0x4f2_b4a0, 0x4fa_7ab0, 0x4fd_8550, 0x4fd_8c50,
    0x509_8370, 0x50c_c3e0, 0x50d_16f0, 0x515_4180, 0x515_4190, 0x520_53d0, 0x525_e770, 0x52d_22e0, 0x52d_2310,
    0x52d_d400, 0x533_8c90, 0x533_8ef0, 0x53c_8f10, 0x557_6530, 0x55b_ee80, 0x55b_ee90, 0x55d_b994, 0x5f4_0560,
    0x5f4_0880,
];

/// A call: the function, its first four arguments and four from the stack, and what those on the stack point to.
type Recorded = (usize, [usize; 8], Vec<[usize; 8]>);
static RECORDED: Mutex<Vec<Recorded>> = Mutex::new(Vec::new());
/// Where the stack of the recorded code begins.
static TOP: AtomicUsize = AtomicUsize::new(0);
const ROOM: usize = 0x40000;
/// What the stood-in functions answer: memory in which every address leads back to it.
static ANSWER: AtomicUsize = AtomicUsize::new(0);

std::arch::global_asm!(
    // Keeps the arguments of a call. The function's own beginning calls this, which tells its address.
    ".globl octumbra_test_record",
    "octumbra_test_record:",
    "pop r11",
    "lea rax, [rsp + 0x28]",
    "sub rsp, 0x38",
    "mov [rsp + 0x20], r11",
    "mov [rsp + 0x28], rax",
    "call {record}",
    "xorps xmm0, xmm0",
    "add rsp, 0x38",
    "jmp octumbra_test_clean",
    // In place of `bind_table`. What it leaves in registers and on the stack must not look like an argument
    // of the next call.
    ".globl octumbra_test_bind",
    "octumbra_test_bind:",
    "sub rsp, 0x28",
    "call {bind}",
    "add rsp, 0x28",
    "octumbra_test_clean:",
    "mov ecx, 0x4000",
    "2:",
    "sub rcx, 8",
    "mov qword ptr [rsp + rcx - 0x4000], 0",
    "jnz 2b",
    "xor edx, edx",
    "xor r8d, r8d",
    "xor r9d, r9d",
    "xor r10d, r10d",
    "xor r11d, r11d",
    "ret",
    record = sym record,
    bind = sym bind_table,
);

unsafe extern "win64" {
    fn octumbra_test_record();
    pub(super) fn octumbra_test_bind();
}

/// The function whose beginning made the call that returns to `at`.
fn rva_of(at: usize) -> usize {
    at - 6 - LOOK.get().unwrap().title(0)
}

unsafe extern "win64" fn record(a: A, b: A, c: A, d: A, which: usize, stack: *mut usize) -> A {
    // SAFETY: the caller's stack, which goes on for more than this.
    unsafe {
        let top = TOP.load(Ordering::Relaxed);
        let s = |i| if (stack.add(i) as usize) < top { stack.add(i).read() } else { 0 };
        let mut given = [a, b, c, d, s(0), s(1), s(2), s(3)];
        let here = stack as usize;
        let rva = rva_of(which);
        // The fifth argument of a barrier is a state of 16 bits. What lies above it is older, so none of it may stay.
        if rva == 0x4db_ce00 {
            given[4] &= 0xffff;
            stack.write(0);
        }
        // It takes a list and a number. The rest is whatever its caller left.
        if rva == BIND {
            given[2..].fill(0);
        }
        let behind = given
            .iter()
            .filter(|at| (here..top).contains(&(**at + 64)) && **at >= here && **at % 8 == 0)
            .map(|at| (*at as *const [usize; 8]).read())
            .collect();
        RECORDED.lock().unwrap().push((rva, given, behind));
    }
    // A count of passes, where memory is no answer.
    if rva_of(which) == 0x55b_ee90 { 2 } else { ANSWER.load(Ordering::Relaxed) }
}

/// Runs the code at `at`. What lies on the stack below is the same each time.
#[inline(never)]
fn on_a_clean_stack(at: usize) {
    #[inline(never)]
    fn clean() {
        std::hint::black_box([0u8; 0x8000]);
    }
    clean();
    let here = 0u8;
    // This function's own frame lies between the two.
    TOP.store((&raw const here as usize) - 0x60, Ordering::Relaxed);
    // SAFETY: a function of the title's without arguments, or its copy.
    unsafe { std::mem::transmute::<usize, Call>(at)() }
}

unsafe fn record_calls(base: usize) {
    for rva in CALLED.into_iter().filter(|rva| *rva != 0x4ee_01b0) {
        // SAFETY: the function records and answers.
        unsafe { stand_in(base, rva, octumbra_test_record as *const ()) };
        // call in place of jmp
        // SAFETY: the beginning written just now.
        unsafe { larp_loader::callhook::patch_bytes(base + rva, &[0xff, 0x25], &[0xff, 0x15]).unwrap() };
    }
}

/// Memory that a stand-in for the title's objects may be read and written in. Each address in it leads back to it.
unsafe fn room(base: usize) -> usize {
    let room = near_data(base, ROOM).unwrap();
    // SAFETY: fresh memory of that size.
    (0..ROOM / 8).for_each(|i| unsafe { ((room + 8 * i) as *mut usize).write(room) });
    room
}

/// Records every step for the title's set and for the second one. Both make the same calls and leave the same command
/// list, but for the memory that is each set's own.
unsafe fn both_sets_are_recorded_alike(look: &Look) {
    let base = look.title(0);
    // SAFETY: the title's program and objects made here. No thread of the title's runs.
    unsafe {
        let mut own = Vec::new();
        let read = |at: usize| (at as *const usize).read();
        for place in (0x390..0x630).chain(0x660..0x730).step_by(8) {
            let [first, second] = look.pointers(place);
            if first != 0 {
                own.push((first, second));
                // A view shows a resource, a texture holds one, and a resource has a view.
                own.push((read(first + 8), read(second + 8)));
                for (first, second) in [(first, second), (read(first + 8), read(second + 8))] {
                    if first != 0 {
                        own.push((read(first + 0x28), read(second + 0x28)));
                    }
                }
            }
        }
        own.retain(|(first, _)| *first != 0);
        // What a word of the title's set has to be in the second one.
        let twin = |word: usize| {
            if let Some((first, second)) = own.iter().find(|(first, _)| (*first..first + 128).contains(&word)) {
                return second + (word - first);
            }
            let rva = word.wrapping_sub(base);
            if let Some(at) = look.copy.at(rva) {
                return at;
            }
            let place = rva.wrapping_sub(BLOCK);
            if within(&OWN, place) { look.block + place } else { word }
        };

        record_calls(base);
        let list = room(base);
        ANSWER.store(list, Ordering::Relaxed);
        look.write(BLOCK + VALID, 1u8);
        let threads: *const *const usize;
        std::arch::asm!("mov {}, gs:[0x58]", out(reg) threads);
        // What the title keeps for a thread that records: its list and its view.
        let thread = threads.add(larp_loader::title_tls_index().unwrap() as usize).read() as usize;
        [0x12a8, 0x12b0, 0x12b8].into_iter().for_each(|at| ((thread + at) as *mut usize).write(list));
        // Other objects of the title's that the code reads.
        let others = Mutex::new(HashSet::new());
        let _ = copy_code(base, &CODE, DIGESTS[0], |named| {
            if !named.code && named.bytes == 8 && named.by >= CODE[2].start && !(BLOCK..BLOCK + BLOCK_LEN).contains(&named.to) {
                others.lock().unwrap().insert(named.to);
            }
            Ok(None)
        });
        for at in others.into_inner().unwrap() {
            if look.read::<usize>(at) == 0 {
                look.write(at, room(base));
            }
        }
        // Where each program finds its views. The title fills these in when it loads its programs.
        for (i, at) in (0x790..0x820).step_by(2).enumerate() {
            look.write(BLOCK + at, (4 * i + 5) as u16);
        }
        let mut swapped = HashSet::new();
        for step in [0x356_6be0, PLACE, 0x356_b6b0, 0x357_1aa0, 0x357_2850, 0x356_ec40] {
            let [first, second] = [look.title(step), look.copy.at(step).unwrap()].map(|at| {
                (0..ROOM / 8).for_each(|i| ((list + 8 * i) as *mut usize).write(list));
                on_a_clean_stack(at);
                let calls = std::mem::take(&mut *RECORDED.lock().unwrap());
                let list = std::slice::from_raw_parts(list as *const usize, ROOM / 8).to_vec();
                let block = std::slice::from_raw_parts((base + BLOCK) as *const u8, BLOCK_LEN).to_vec();
                (calls, list, block)
            });
            assert_eq!(first.0.len(), second.0.len(), "{step:x}");
            assert!(!first.0.is_empty());
            let words = |(calls, list, _): &(Vec<Recorded>, Vec<usize>, Vec<u8>)| -> Vec<usize> {
                let of_calls = calls.iter().flat_map(|(rva, given, behind)| {
                    std::iter::once(*rva).chain(*given).chain(behind.iter().flatten().copied())
                });
                of_calls.chain(list.iter().copied()).collect()
            };
            let (a, b) = (words(&first), words(&second));
            assert_eq!(a.len(), b.len());
            let mut own_words = 0;
            for (i, (a, b)) in a.iter().zip(&b).enumerate() {
                assert_eq!(twin(*a), *b, "{step:x}, word {i}: {a:x} in the title's set");
                if a != b {
                    own_words += 1;
                    swapped.insert(*b);
                }
            }
            // The second set leaves no trace in the title's data.
            assert!(first.2 == second.2, "{step:x}");
            println!("step {step:x}: {} calls each, {own_words} words of each set's own", first.0.len());
        }
        println!("{} addresses of the second set in use", swapped.len());

        look.write(BLOCK + COUNTER, 3u32);
        constants();
        assert_eq!(((look.block + COUNTER) as *const u32).read(), 19);
        RECORDED.lock().unwrap().clear();
    }
}

/// Three global tables as the title keeps them, and room for more. Their layout names slots 0, 1 and 3.
unsafe fn global_tables(look: &Look) -> [usize; 2] {
    let layout: &[u32; 9] = Box::leak(Box::new([0, 0, 4 | 3 << 24, 0, 0, 0, 0, 1 << 16, 3 << 16]));
    // SAFETY: the title's data, with objects of ours. A heap has the size of a view at +0x30.
    unsafe {
        let tables = near_data(look.title(0), 0x400).unwrap();
        for (i, number) in GLOBAL.into_iter().enumerate() {
            for half in 0..2 {
                let table = tables + 128 * (2 * i + half);
                look.write(OBJECTS + 16 * number + 8 * half, Box::leak(Box::new([0, layout.as_ptr() as usize | 1, table])).as_ptr() as usize);
            }
        }
        let heap: &[usize; 8] = Box::leak(Box::new([0, 0, 0, 0, 0, 0, 32, 0]));
        let room = near_data(look.title(0), 0x4000).unwrap();
        [heap.as_ptr() as usize, room, room + 0x4000].into_iter().enumerate().for_each(|(i, word)| look.write(VIEW_HEAP + 8 * i, word));
        [tables, room]
    }
}

unsafe fn the_second_set_has_global_tables_of_its_own(look: &Look, &[tables, room]: &[usize; 2]) {
    type Record = [u64; 4];
    // SAFETY: tables and lists made here. Both sets and their views are known.
    unsafe {
        let record = |view: usize| (((view + 0x18) as *const *const Record).read()).read();
        let [first, second] = look.pointers(0x4e8).map(|buffer| record(((buffer + 0x28) as *const usize).read()));
        assert_ne!(first, second);
        let other = [7u64; 4];
        for i in 0..6 {
            ((tables + 128 * i) as *mut [Record; 4]).write([other, first, [5; 4], other]);
        }
        let list = near_data(look.title(0), 0x40000).unwrap();
        let bound = || ((list + 0x32160 + 8) as *const usize).read();
        let mut used = HashSet::new();
        for frame in 0..6 {
            FRAME.fetch_add(1, Ordering::Relaxed);
            look.write(HALF, frame as u32 & 1);
            for number in GLOBAL {
                bind_table(list, number as u32);
                let table = bound();
                assert!((room..room + 0x4000).contains(&table), "{table:x}");
                let entries = (table as *const [Record; 4]).read();
                assert_eq!([entries[0], entries[1], entries[3]], [other, second, other]);
                // Once a frame. A second bind finds the same table.
                bind_table(list, number as u32);
                assert_eq!(bound(), table);
                used.insert(table);
            }
        }
        assert_eq!(used.len(), FRAMES * GLOBAL.len());
        // The title's own tables stay as they are, and it was asked first each time.
        assert_eq!((tables as *const [Record; 4]).read()[1], first);
        let asked = std::mem::take(&mut *RECORDED.lock().unwrap());
        assert_eq!(asked.iter().filter(|call| call.0 == BIND).count(), 36);
        the_second_set_is_traced_with_its_own_table(look, room);
        // Only the table for sorting may be without probes. Else the second set goes.
        for i in 0..6 {
            ((tables + 128 * i) as *mut [Record; 4]).write([other; 4]);
        }
        FRAME.fetch_add(1, Ordering::Relaxed);
        bind_table(list, SORTING as u32);
        assert!(!REFUSED.load(Ordering::Relaxed));
        bind_table(list, GLOBAL[2] as u32);
        assert!(REFUSED.swap(false, Ordering::Relaxed));
        // Another table is the title's.
        ((list + 0x32160 + 8) as *mut usize).write(0);
        bind_table(list, 7);
        assert_eq!(bound(), 0);
        RECORDED.lock().unwrap().clear();
    }
}

/// The title's step for tracing finds its table bound already. The second set has to find its own, and the title's again
/// afterwards.
unsafe fn the_second_set_is_traced_with_its_own_table(look: &Look, room: usize) {
    // SAFETY: objects made here. No thread of the title's runs.
    unsafe {
        let list = self::room(look.title(0));
        // What the list keeps about bound tables starts empty.
        ((list + 0x32000) as *mut u8).write_bytes(0, ROOM - 0x32000);
        ((crate::hooks::title_tls_block() + 0x12a8) as *mut usize).write(list);
        look.write(BLOCK + VALID, 1u8);
        on_a_clean_stack(trace as *const () as usize);
        let calls: Vec<usize> = std::mem::take(&mut *RECORDED.lock().unwrap()).iter().map(|call| call.0).collect();
        let binds: Vec<usize> = (0..calls.len()).filter(|i| calls[*i] == BIND).collect();
        let [first, last] = binds[..] else { panic!("{} binds", binds.len()) };
        assert!(first > 0);
        assert_eq!(calls[..first], calls[first + 1..last]);
        assert_eq!(last, calls.len() - 1);
        // The title's bind only leaves a record here, so what is bound still came from us.
        assert!((room..room + 0x4000).contains(&((list + 0x32160 + 8) as *const usize).read()));
    }
}

/// Runs the title's own creating and ending functions and their copies. The functions below them are stood in for.
#[test]
#[ignore = "needs the title's program in LARP_TEST_IMAGE"]
fn the_copied_code_makes_and_ends_a_set_of_its_own() {
    // SAFETY: both functions fit the call.
    unsafe {
        assert_eq!(octumbra_guarded(comes_back as *const () as usize, 0, SAVED.as_ptr()), 1);
        assert_eq!(octumbra_guarded(gives_up_at_zero as *const () as usize, 9, SAVED.as_ptr()), 0);
    }
    let image = std::fs::read(std::env::var("LARP_TEST_IMAGE").unwrap()).unwrap();
    let prepared = larp_loader::prepare(&image).unwrap();
    let image = larp_loader::load(&prepared, &std::env::temp_dir().join("octumbra-title-test")).unwrap();
    let base = image.base();
    // SAFETY: the title's program, mapped, and no thread of its runs.
    unsafe {
        // The copy has to fit the code with and without the correction that a start applies.
        let probes = larp_game::identify(prepared.original_hash.to_hex().as_str()).unwrap().level_leftovers;
        let digest = || match copy_code(base, &CODE, 0, |_| Ok(None)) {
            Err(CopyError::OtherCode(found)) => found,
            _ => panic!("0 is no digest"),
        };
        let without = digest();
        for patch in probes {
            larp_loader::callhook::patch_bytes(base + patch.rva as usize, patch.expect, patch.write).unwrap();
        }
        assert_eq!([digest(), without], DIGESTS, "{:x?}", [digest(), without]);
        place_copy(base).unwrap();
        for (rva, with) in [
            (0x164_7940, fake_texture as *const ()),
            (0x1d4_7da0, fake_buffer as *const ()),
            (0x06e_baa0, fake_own_buffer as *const ()),
            (0x164_7200, fake_view_of_texture as *const ()),
            (0x1ce_8b90, fake_view_of_texture as *const ()),
            (0x0f7_d260, fake_view as *const ()),
            (0x06e_b740, fake_view as *const ()),
            (0x529_c130, fake_release as *const ()),
            (0x1b7_8860, fake_release as *const ()),
            (0x4fa_f600, fake_release as *const ()),
            (0x587_5ad0, fake_release as *const ()),
            (0x06b_9a20, fake_release as *const ()),
            (0x581_4820, nothing as *const ()),
            (MAKE_CONSTANTS, made_constants as *const ()),
            (0x4ee_01b0, layers_less_one as *const ()),
            (0x000_63f0, thread_number as *const ()),
            (0x07b_4d80, width as *const ()),
            (0x07b_4dc0, height as *const ()),
            (SIZE_OF_VIEW, view_size as *const ()),
        ] {
            stand_in(base, rva, with);
        }
        let look = LOOK.get().unwrap();
        let global = global_tables(look);
        look.write(BLOCK + ENABLED, 1u8);
        look.write(RECORDS_MAX, 0x4000u16);
        look.write(RECORDS, 0u64);
        let title = || std::slice::from_raw_parts((base + BLOCK) as *const u8, BLOCK_LEN).to_vec();
        let globals = || RESULTS.map(|at| look.read::<u32>(at));
        let living = || MADE_HERE.lock().unwrap().iter().filter(|(_, released)| *released == 0).count();
        let released_twice = || MADE_HERE.lock().unwrap().iter().any(|(_, released)| *released > 1);

        // The title leaves this one's address behind and releases it once more when it makes the next set.
        let forget = || look.write(BLOCK + 0x3a0, 0usize);

        // The title alone, as it would be without us.
        look.first(0x5c8_30f0);
        let (alone, alone_globals, alone_living) = (title(), globals(), living());
        look.first(DESTROY);
        forget();
        let left = living();
        assert!(!released_twice(), "by the title alone");
        println!("the title makes {alone_living} objects, {left} stay after it ends them, globals {alone_globals:x?}");

        CALLS.store(0, Ordering::Relaxed);
        create();
        assert!(ON.load(Ordering::Relaxed));
        let calls = CALLS.load(Ordering::Relaxed);
        let own = living() - left - alone_living;
        let pairs = pairs(look).unwrap();
        println!("the second set has {own} objects, {calls} calls for both, {} pairs of views", pairs.len());
        assert_eq!(globals(), alone_globals);
        // All that belongs to the probes is there twice, and nothing is in both sets.
        let (mut first, mut second) = (HashSet::new(), HashSet::new());
        for place in (0x390..0x630).chain(0x660..0x730).step_by(8) {
            let [a, b] = look.pointers(place);
            assert_eq!(a == 0, b == 0, "{place:x}");
            if a != 0 {
                first.insert(a);
                second.insert(b);
            }
        }
        assert!(first.is_disjoint(&second));
        for place in SHARED.into_iter().flat_map(|places| places.step_by(8)) {
            let [a, b] = look.pointers(place);
            assert_eq!(a, b, "{place:x}");
        }
        // The title's block is as without us, but for the addresses of its objects.
        let with = title();
        for at in (0..BLOCK_LEN).step_by(8).filter(|at| !within(&OWN, *at) && !within(&SHARED, *at)) {
            assert_eq!(with[at..at + 8], alone[at..at + 8], "{at:x}");
        }

        both_sets_are_recorded_alike(look);
        the_second_set_has_global_tables_of_its_own(look, &global);

        destroy();
        forget();
        assert!(!ON.load(Ordering::Relaxed));
        assert_eq!(living(), 2 * left);
        assert!(!released_twice());

        // Whichever call of the second set fails, the title's set stays whole and nothing is left over.
        let mut failed = 0;
        for fails in 1..=calls {
            CALLS.store(0, Ordering::Relaxed);
            look.first(0x5c8_30f0);
            let first_calls = CALLS.load(Ordering::Relaxed);
            look.first(DESTROY);
            forget();
            if fails <= first_calls {
                continue;
            }
            let before = living();
            CALLS.store(0, Ordering::Relaxed);
            FAILS_AT.store(fails, Ordering::Relaxed);
            create();
            FAILS_AT.store(0, Ordering::Relaxed);
            assert!(!ON.load(Ordering::Relaxed), "{fails}");
            assert_eq!(globals(), alone_globals);
            assert_eq!(living() - before, alone_living, "{fails}");
            destroy();
            forget();
            assert!(!released_twice(), "{fails}");
            failed += 1;
        }
        println!("{failed} calls failed, one at a time");
        assert!(failed > 100);

        // Ultra, no probes at all, and too few records: the title's set alone.
        look.write(RECORDS, 0x3f00u64 << 32);
        create();
        assert!(!ON.load(Ordering::Relaxed));
        destroy();
        forget();
        look.write(RECORDS, 0u64);
        look.write(BLOCK + ENABLED, 0u8);
        create();
        assert!(!ON.load(Ordering::Relaxed));
        look.write(BLOCK + ENABLED, 1u8);
        create();
        assert!(ON.load(Ordering::Relaxed));
        // The title may make its set again without ending the old one.
        create();
        assert!(ON.load(Ordering::Relaxed));
        destroy();
        assert!(!released_twice());
    }
}
