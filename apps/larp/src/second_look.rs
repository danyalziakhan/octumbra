//! The title's light probes, traced a second time each frame with a second set of memory, half a cycle of 32 frames
//! behind the first. `larp_gpu::second_look` reads both sets.
//!
//! The title's probe functions keep all their static data in one block. They are copied, and the copies work on a block of
//! ours where that data belongs to the probes. So the second set has its own memory, constants, counters, history and
//! barriers, all by the title's code. Data that other effects write stays shared. The title's set is never touched.
//!
//! Programs also find the probes through the title's global tables, which it fills once a frame with its own set. The
//! copies bind tables of ours in their place, see [`bind_table`].
//!
//! Offsets are for title version 1.0.2.1.

use std::cell::Cell;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use larp_loader::callhook::replace_call;
use larp_loader::{CodeCopy, CopyError, Named, copy_code, near_data};

/// The functions that place, trace, sort, light and filter the probes, and those that make and pick their memory.
const CODE: [Range<usize>; 4] =
    [CREATE..0x1ee_a9d3, 0x202_e670..0x202_e7d0, 0x356_5e60..0x357_28dc, 0x53c_8ed0..0x53c_8f04];
/// Of that code, with and without the correction of the buffer sizes that `level_leftovers` makes.
const DIGESTS: [u64; 2] = [0xe170_0feb_cbd9_835e, 0xdfe7_f50e_c49c_6a8c];
const CREATE: usize = 0x1ee_7bc0;
const DESTROY: usize = 0x356_5fb0;
const DESTROY_END: usize = 0x356_6be0;

/// The static data of the probes.
const BLOCK: usize = 0x876_a000;
const BLOCK_LEN: usize = 0x1000;
/// Set while the title traces probes.
const ENABLED: usize = 0x0d8;
const VALID: usize = 0x180;
/// The title's frame counter, 0 to 31. It picks the place of each probe in its cell.
const COUNTER: usize = 0x1c0;
const CONSTANTS: usize = 0x750;
/// What the probes alone use: the counter, their textures and buffers, and their constant buffer.
const OWN: [Range<usize>; 4] = [COUNTER..COUNTER + 4, 0x390..0x630, 0x660..0x730, CONSTANTS..0x790];
/// Textures and buffers that the same code makes and that other effects use too.
const SHARED: [Range<usize>; 3] = [0x1c8..0x390, 0x630..0x660, 0x730..0x740];
/// The size of the grid, written by the function that makes the memory.
const SIZES: [Range<usize>; 2] = [0x12c..0x12d, 0x150..0x179];

/// Places in [`OWN`] of textures and of buffers. The other places there hold views of them.
const TEXTURES: [usize; 10] = [0x3b0, 0x3b8, 0x430, 0x450, 0x458, 0x4c0, 0x4d8, 0x600, 0x610, 0x620];
const BUFFERS: [usize; 37] = [
    0x390, 0x3a0, 0x470, 0x478, 0x490, 0x498, 0x4b0, 0x4e8, 0x4f8, 0x508, 0x520, 0x528, 0x540, 0x548, 0x560, 0x570, 0x580,
    0x590, 0x5a0, 0x5b0, 0x5c0, 0x5c8, 0x5e0, 0x5f0, 0x660, 0x670, 0x680, 0x690, 0x6a0, 0x6b0, 0x6c0, 0x6d0, 0x6e0, 0x6f0,
    0x700, 0x710, 0x720,
];
/// Never written.
const UNUSED: usize = 0x518;

/// Globals that the creating function writes. It reads [`KEPT_SIZE`] first.
const RESULTS: [usize; 5] = [0x6b4_dc84, KEPT_SIZE, LAYERS, 0x6b4_dce8, 0x6b4_dcfc];
const KEPT_SIZE: usize = 0x6b4_dc88;
/// Layers of probes: 4 at High, 1 at Ultra. Ultra has small cells and does not swing.
const LAYERS: usize = 0x6b4_dce0;

const SIZE_OF_VIEW: usize = 0x504_c1b0;
const SET_UP_CONSTANTS: usize = 0x501_f480;
const CONSTANTS_TABLE: usize = 0x61e_0360;
const MAKE_CONSTANTS: usize = 0x0b6_9420;
/// The state records of all resources: how many are in use (bits 32 to 47), and how many there are.
const RECORDS: usize = 0x75d_59b0;
const RECORDS_MAX: usize = 0xa94_3ab8;
/// The set takes about 70. The title stops when none is left.
const RECORDS_SPARE: u64 = 1024;

/// Binds a global table by its number, and binds a table object.
const BIND: usize = 0x52d_22e0;
const BIND_OBJECT: usize = 0x4fa_8620;
/// The title's table objects, two for each number, and which of the two this frame uses.
const OBJECTS: usize = 0x765_0d90;
const HALF: usize = 0x765_1188;
/// The global tables through which programs find the probes: all steps, the sorting, and the materials that rays hit.
const GLOBAL: [usize; 3] = [46, 52, 53];
/// The one of them that holds no probes itself.
const SORTING: usize = 52;
/// Tables of ours for each. A frame fills the next one, so none is written while an earlier frame's list still reads it.
const FRAMES: usize = 4;
/// The title's heap for lasting views, and what takes room there. It gives null when the heap is full.
const VIEW_HEAP: usize = 0x75e_7378;
const TAKE_VIEWS: usize = 0x156_c220;

/// The calls that are answered here: each site and what it calls.
const SITES: [(usize, usize, extern "win64" fn()); 8] = [
    (0x260_5a32, DESTROY, destroy),
    (0x15b_4b7b, 0x356_6be0, constants),
    (0x15b_571c, 0x357_17f0, place),
    (0x357_1a47, 0x356_b6b0, trace),
    (0x15b_62dc, 0x357_1aa0, sort),
    (0x15b_62f5, 0x357_2850, light),
    (0x15b_6333, 0x356_ec40, finish),
    // Last: without it there is never a second set, so a refused site before it turns the whole off.
    (0x0cc_5141, 0x5c8_30f0, create),
];
/// The part of [`place`] that is the probes'. The rest marks tiles for both sets.
const PLACE: usize = 0x356_8230;

struct Look {
    copy: CodeCopy,
    /// Our block, laid out as the title's.
    block: usize,
}

static LOOK: OnceLock<Look> = OnceLock::new();
/// There is a second set. Changes only where the title makes or ends its own, with no list being recorded.
static ON: AtomicBool = AtomicBool::new(false);

type Call = extern "win64" fn();

fn within(ranges: &[Range<usize>], at: usize) -> bool {
    ranges.iter().any(|range| range.contains(&at))
}

/// Whether the copied code at `by` works on our block at this place. The functions that make and end the memory leave no
/// trace in the title's block, so shared places and sizes are ours there too.
fn ours(by: usize, place: usize) -> bool {
    let sets_up = (CREATE..CODE[0].end).contains(&by) || (DESTROY..DESTROY_END).contains(&by);
    within(&OWN, place) || sets_up && (within(&SHARED, place) || within(&SIZES, place))
}

fn aim(named: &Named, block: usize) -> Result<Option<usize>, CopyError> {
    if named.code {
        if named.to == BIND {
            #[cfg(test)]
            use tests::octumbra_test_bind as bind_table;
            return Ok(Some(bind_table as *const () as usize));
        }
        let creates = (CREATE..CODE[0].end).contains(&named.by);
        return Ok(MADE.iter().find(|(function, _)| creates && *function == named.to).map(|(_, answer)| *answer as usize));
    }
    if !(BLOCK..BLOCK + BLOCK_LEN).contains(&named.to) {
        return Ok(None);
    }
    let place = named.to - BLOCK;
    let first = ours(named.by, place);
    if first != ours(named.by, place + named.bytes.max(1) - 1) {
        return Err(CopyError::Instruction(named.by));
    }
    Ok(first.then_some(block + place))
}

/// Puts the second set in.
///
/// # Safety
/// `base` is the mapped image of title version 1.0.2.1, and no title thread runs yet.
pub(crate) unsafe fn install(base: usize) {
    // SAFETY: by contract.
    match unsafe { place_copy(base) } {
        Ok(()) => tracing::info!("second look: in place, waits for the title's probes"),
        Err(error) => tracing::warn!("second look: off, {error}"),
    }
}

unsafe fn place_copy(base: usize) -> Result<(), String> {
    let block = near_data(base, BLOCK_LEN).map_err(|error| error.to_string())?;
    // SAFETY: the image by contract. Our block has the layout of the title's.
    let copy = |digest| unsafe { copy_code(base, &CODE, digest, |named| aim(named, block)) };
    let copy = copy(DIGESTS[0]).or_else(|_| copy(DIGESTS[1])).map_err(|error| error.to_string())?;
    if LOOK.set(Look { copy, block }).is_err() {
        return Err("it is in place already".to_owned());
    }
    for (site, target, answer) in SITES {
        // SAFETY: a call without arguments. With no second set the answer only passes it on.
        unsafe { replace_call(base + site, base + target, answer as *const () as usize) }.map_err(|e| e.to_string())?;
    }
    Ok(())
}

impl Look {
    fn title(&self, rva: usize) -> usize {
        self.copy.base() + rva
    }

    /// Runs the title's own function.
    fn first(&self, rva: usize) {
        // SAFETY: a function of the title's without arguments, called where the title calls it.
        unsafe { std::mem::transmute::<usize, Call>(self.title(rva))() }
    }

    /// Runs its copy over the second set. The list then has the title's global table bound again, as its own step left it.
    fn second(&self, rva: usize) {
        if let Some(at) = self.copy.at(rva) {
            BOUND.set(None);
            // SAFETY: the copy of such a function.
            unsafe { std::mem::transmute::<usize, Call>(at)() }
            if let Some((list, number)) = BOUND.take() {
                self.bind(list, number);
            }
        }
    }

    fn bind(&self, list: usize, number: u32) {
        // SAFETY: the title's function, with the arguments its caller gave.
        unsafe { std::mem::transmute::<usize, extern "win64" fn(usize, u32)>(self.title(BIND))(list, number) }
    }

    /// The layout and the memory of the title's global table that this frame uses.
    unsafe fn global(&self, number: usize) -> Option<(usize, usize)> {
        // SAFETY: the title's array of objects. Each has its layout at +8, with the root parameter in the low bits, and
        // its memory at +0x10.
        unsafe {
            let object: usize = self.read(OBJECTS + 16 * number + 8 * (self.read::<u32>(HALF) as usize & 1));
            (object != 0).then(|| (((object + 8) as *const usize).read(), ((object + 0x10) as *const usize).read()))
        }
    }

    unsafe fn read<T: Copy>(&self, rva: usize) -> T {
        // SAFETY: the caller names the title's static data.
        unsafe { (self.title(rva) as *const T).read_volatile() }
    }

    unsafe fn write<T>(&self, rva: usize, value: T) {
        // SAFETY: as above.
        unsafe { (self.title(rva) as *mut T).write_volatile(value) }
    }

    /// The pointer at a place, for the title's set and for ours.
    fn pointers(&self, place: usize) -> [usize; 2] {
        // SAFETY: aligned pointers in both blocks.
        unsafe { [self.read(BLOCK + place), ((self.block + place) as *const usize).read()] }
    }
}

/// Runs a step of the title's and then the same step for the second set.
fn step(target: usize) {
    let Some(look) = LOOK.get() else { return };
    look.first(target);
    if ON.load(Ordering::Acquire) {
        look.second(target);
    }
}

extern "win64" fn constants() {
    let Some(look) = LOOK.get() else { return };
    look.first(0x356_6be0);
    if ON.load(Ordering::Acquire) {
        FRAME.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the counters of both blocks. Only the copy of this step reads ours.
        unsafe {
            let counter: u32 = look.read(BLOCK + COUNTER);
            ((look.block + COUNTER) as *mut u32).write_volatile(half_a_cycle_on(counter));
        }
        look.second(0x356_6be0);
        show(look);
    }
}

thread_local! {
    /// The list and the global table that the running copy bound last.
    static BOUND: Cell<Option<(usize, u32)>> = const { Cell::new(None) };
}

/// Our tables, as objects that [`BIND_OBJECT`] takes.
static TABLES: OnceLock<[[[usize; 3]; FRAMES]; GLOBAL.len()]> = OnceLock::new();
/// For each: the frame, the title's table it was filled from, and which of ours is in use.
static FILLED: Mutex<[(u32, usize, usize); GLOBAL.len()]> = Mutex::new([(0, 0, 0); GLOBAL.len()]);
/// Set for good when a table of ours has none of the second set's views.
static REFUSED: AtomicBool = AtomicBool::new(false);
/// Counted by [`constants`], the first step of a frame.
static FRAME: AtomicU32 = AtomicU32::new(0);

/// In place of [`BIND`] in the copies. A table of ours has all that the title's has, but the second set for the first.
extern "win64" fn bind_table(list: usize, number: u32) {
    let Some(look) = LOOK.get() else { return };
    look.bind(list, number);
    BOUND.set(Some((list, number)));
    let Some(which) = GLOBAL.iter().position(|global| *global == number as usize) else { return };
    let Some(tables) = TABLES.get() else { return };
    // SAFETY: the title has just filled this table, and it stays as it is for the rest of the frame.
    unsafe {
        let Some((layout, memory)) = look.global(number as usize) else { return };
        let mut filled = FILLED.lock().unwrap_or_else(|e| e.into_inner());
        let (frame, from, used) = &mut filled[which];
        let now = FRAME.load(Ordering::Relaxed);
        if (*frame, *from) != (now, memory) {
            let next = (*used + 1) % FRAMES;
            let Some(own) = larp_gpu::second_look::fill_table(tables[which][next][2] as u64, memory as u64, layout as u64 & !3)
            else {
                return;
            };
            (*frame, *from, *used) = (now, memory, next);
            // Without its own views the second set would shoot its rays with the title's directions, which gives colored
            // light. The gathers go back to the title's set alone.
            if own == 0 && number as usize != SORTING && !REFUSED.swap(true, Ordering::Relaxed) {
                larp_gpu::second_look::withdraw();
                tracing::warn!(number, "second look: off, a global table holds none of its views");
            }
            static SAID: AtomicU32 = AtomicU32::new(0);
            if SAID.fetch_or(1 << which, Ordering::Relaxed) >> which & 1 == 0 {
                tracing::info!(number, own, "second look: a global table of its own is in use");
            }
        }
        std::mem::transmute::<usize, extern "win64" fn(usize, u32, *const [usize; 3])>(look.title(BIND_OBJECT))(
            list,
            (layout & 3) as u32,
            &tables[which][*used],
        );
    }
}

/// Makes [`TABLES`], once. They stay, as the title's do.
unsafe fn make_tables(look: &Look) -> Result<(), &'static str> {
    if TABLES.get().is_some() {
        return Ok(());
    }
    let mut tables = [[[0; 3]; FRAMES]; GLOBAL.len()];
    // SAFETY: the title made its tables and this heap at its start. The heap has its next free place at +8 and its end
    // at +16.
    unsafe {
        let mut layouts = [(0, 0); GLOBAL.len()];
        for (layout, number) in layouts.iter_mut().zip(GLOBAL) {
            let (at, _) = look.global(number).ok_or("the title has no such global table")?;
            *layout = (at, usize::from((((at & !3) + 8) as *const u16).read_unaligned()));
        }
        // Each table starts on 128 bytes. The title keeps as much again.
        let needed: usize = layouts.iter().map(|(_, slots)| FRAMES * (32 * slots + 128)).sum();
        let free = look.read::<usize>(VIEW_HEAP + 16).saturating_sub(look.read(VIEW_HEAP + 8));
        if free < 2 * needed {
            tracing::warn!(free, needed, "second look: no room for its tables");
            return Err("the title's view heap has no room for its tables");
        }
        for (tables, (layout, slots)) in tables.iter_mut().zip(layouts) {
            for table in tables {
                let mut memory = 0usize;
                std::mem::transmute::<usize, extern "win64" fn(usize, *mut usize, usize, usize)>(look.title(TAKE_VIEWS))(
                    look.title(VIEW_HEAP),
                    &mut memory,
                    slots,
                    128,
                );
                if memory == 0 {
                    return Err("the title's view heap is full");
                }
                *table = [0, layout, memory];
            }
        }
        let added: Vec<_> = tables.iter().flatten().map(|[_, layout, memory]| (*memory as u64, *layout as u64 & !3)).collect();
        if !larp_gpu::tablefill::add_tables(&added) {
            return Err("its tables were there before");
        }
        tracing::info!(free, needed, "second look: its global tables were made");
    }
    TABLES.set(tables).map_err(|_| "its tables were there before")
}

fn half_a_cycle_on(counter: u32) -> u32 {
    (counter + 16) % 32
}

extern "win64" fn place() {
    let Some(look) = LOOK.get() else { return };
    look.first(0x357_17f0);
    // SAFETY: two flags of the title's, which it asks in the same way.
    let traces = unsafe { look.read::<u8>(BLOCK + ENABLED) == 1 && look.read::<u8>(BLOCK + VALID) == 1 };
    if traces && ON.load(Ordering::Acquire) {
        look.second(PLACE);
    }
}

/// The title binds its table before the call and not in it. Without ours the second set would leave out the rays that the
/// title's set has finished, and old memory would count as their light.
extern "win64" fn trace() {
    let Some(look) = LOOK.get() else { return };
    look.first(0x356_b6b0);
    if ON.load(Ordering::Acquire) {
        // SAFETY: the list of a thread that records, which this one is.
        let list = unsafe { ((crate::hooks::title_tls_block() + 0x12a8) as *const usize).read() };
        bind_table(list, GLOBAL[0] as u32);
        look.second(0x356_b6b0);
        look.bind(list, GLOBAL[0] as u32);
    }
}

extern "win64" fn sort() {
    step(0x357_1aa0);
}

extern "win64" fn light() {
    step(0x357_2850);
}

/// Makes the finished light readable. The gathers follow.
extern "win64" fn finish() {
    step(0x356_ec40);
}

extern "win64" fn create() {
    let Some(look) = LOOK.get() else { return };
    end(look);
    let mut before = [0u8; BLOCK_LEN];
    // SAFETY: the title's block and one of its globals. Only this thread changes them here.
    let kept: u32 = unsafe {
        std::ptr::copy_nonoverlapping(look.title(BLOCK) as *const u8, before.as_mut_ptr(), BLOCK_LEN);
        look.read(KEPT_SIZE)
    };
    look.first(0x5c8_30f0);
    // SAFETY: the title made its set just now, on this thread.
    match unsafe { make(look, &before, kept) } {
        Ok(()) => {
            WAITED.store(0, Ordering::Relaxed);
            ON.store(true, Ordering::Release);
            tracing::info!("second look: on, a second set of light probes was made");
        }
        Err(why) => tracing::warn!("second look: off until the title makes its probes again, {why}"),
    }
}

extern "win64" fn destroy() {
    let Some(look) = LOOK.get() else { return };
    end(look);
    look.first(DESTROY);
}

fn end(look: &Look) {
    if ON.swap(false, Ordering::AcqRel) {
        larp_gpu::second_look::withdraw();
        release(look);
    }
}

/// Makes the second set. On an error what was made of it is gone again.
unsafe fn make(look: &Look, before: &[u8; BLOCK_LEN], kept: u32) -> Result<(), &'static str> {
    // SAFETY: globals of the title's, read on the thread that writes them.
    let (enabled, layers, records, most) = unsafe {
        (
            look.read::<u8>(BLOCK + ENABLED),
            look.read::<u32>(LAYERS),
            look.read::<u64>(RECORDS) >> 32 & 0xffff,
            u64::from(look.read::<u16>(RECORDS_MAX)),
        )
    };
    if enabled != 1 {
        return Err("the title traces no probes");
    }
    if !(2..=4).contains(&layers) {
        return Err("this level of global illumination has other probes");
    }
    if records + RECORDS_SPARE > most {
        return Err("the title has too few resource records left");
    }
    // SAFETY: the title's tables are made at its start, long before its probes.
    unsafe { make_tables(look)? };

    // SAFETY: our block, which no other code uses while the set is off. The title's functions get what the title gives them.
    unsafe {
        let title = |place: usize| (look.title(BLOCK) + place) as *const u8;
        let ours = |place: usize| (look.block + place) as *mut u8;
        std::ptr::copy_nonoverlapping(before.as_ptr(), ours(0), BLOCK_LEN);
        OWN.into_iter().for_each(|places| std::ptr::write_bytes(ours(places.start), 0, places.len()));
        for places in SHARED {
            std::ptr::copy_nonoverlapping(title(places.start), ours(places.start), places.len());
        }
        let constants = look.block + CONSTANTS;
        std::mem::transmute::<usize, extern "win64" fn(usize)>(look.title(SET_UP_CONSTANTS))(constants);
        ((constants + 0x38) as *mut usize).write(0);
        (constants as *mut usize).write(look.title(CONSTANTS_TABLE));
        let content = [0u8; 0x220];
        let first = [content.as_ptr() as usize, content.len(), 0, 0, 0];
        let constants_made = std::mem::transmute::<usize, extern "win64" fn(usize, u32, u32, u8, *const usize, u32, u8) -> bool>(
            look.title(MAKE_CONSTANTS),
        )(constants, 0x22, 0x10, 1, first.as_ptr(), 0x104, 0);

        let results: [u32; RESULTS.len()] = RESULTS.map(|at| look.read(at));
        look.write(KEPT_SIZE, kept);
        let size = std::mem::transmute::<usize, extern "win64" fn() -> usize>(look.title(SIZE_OF_VIEW))();
        let whole = constants_made && look.copy.at(CREATE).is_some_and(|create| octumbra_guarded(create, size, SAVED.as_ptr()) == 1);
        let same = RESULTS.map(|at| look.read::<u32>(at)) == results;
        RESULTS.into_iter().zip(results).for_each(|(at, value)| look.write(at, value));

        let equal = |ranges: &[Range<usize>]| ranges.iter().cloned().flatten().all(|at| ours(at).read() == title(at).read());
        let refused = if !whole {
            Some("the title could not make the memory")
        } else if !same || !equal(&SIZES) || !equal(&SHARED) {
            Some("the second set came out unlike the first")
        } else {
            None
        };
        let made = std::mem::take(&mut *MADE_NOW.lock().unwrap_or_else(|e| e.into_inner()));
        if let Some(why) = refused {
            // The last ones may not have reached their places yet. Views come after what they show, so they go first.
            let placed: Vec<usize> = (0..BLOCK_LEN).step_by(8).map(|place| (ours(place) as *const usize).read()).collect();
            for (object, end) in made.into_iter().rev().filter(|(object, _)| !placed.contains(object)) {
                std::mem::transmute::<usize, extern "win64" fn(usize)>(look.title(end))(object);
            }
            release(look);
            return Err(why);
        }
    }
    Ok(())
}

/// Ends what the second set holds, by the title's own function.
fn release(look: &Look) {
    // SAFETY: our block. Shared places are emptied first, so only what the second set made is released.
    unsafe {
        for place in SHARED.into_iter().flat_map(|places| places.step_by(8)) {
            let [first, second] = look.pointers(place);
            if first == second {
                ((look.block + place) as *mut usize).write(0);
            }
        }
        look.second(DESTROY);
        std::ptr::write_bytes(look.block as *mut u8, 0, BLOCK_LEN);
    }
}

/// Names the views of both sets to the gathers. The title writes its own views only once its pool of memory is laid out,
/// some time after it made them, so this looks once a frame and follows what it finds.
fn show(look: &Look) {
    if REFUSED.load(Ordering::Relaxed) {
        return;
    }
    // SAFETY: both sets are there while this one is on, and the title ends them with no list being recorded.
    let shown = unsafe {
        pairs(look).and_then(|pairs| {
            larp_gpu::second_look::publish(&pairs).map_err(|(at, why)| (pairs[at].0, why))
        })
    };
    match shown {
        Ok(false) => {}
        Ok(true) => {
            let frames = WAITED.swap(0, Ordering::Relaxed);
            tracing::info!(frames, "second look: the views of both sets are known");
        }
        Err((place, why)) => {
            if WAITED.fetch_add(1, Ordering::Relaxed) == WAIT_SAID {
                tracing::warn!("second look: still not in use, the view at {place:#x} {why}");
            }
        }
    }
}

/// Frames in which the views did not match yet.
static WAITED: AtomicU32 = AtomicU32::new(0);
/// After so many the log says why.
const WAIT_SAID: u32 = 600;

/// The place of each view and its descriptors in both sets, side by side. Else the first place that does not match.
unsafe fn pairs(look: &Look) -> Result<Vec<(usize, u64, u64)>, (usize, &'static str)> {
    let mut pairs = Vec::new();
    // SAFETY: the places hold the title's objects. A texture has its resource at +8. A resource has its default view at
    // +0x28. A view has its resource at +8 and its descriptor at +0x18.
    unsafe {
        let field = |object: usize, at: usize| ((object + at) as *const usize).read();
        let mut resources = [Vec::new(), Vec::new()];
        let mut views = Vec::new();
        for (place, texture) in TEXTURES.map(|place| (place, true)).into_iter().chain(BUFFERS.into_iter().map(|place| (place, false))) {
            let objects = look.pointers(place);
            if objects.contains(&0) {
                if objects == [0, 0] {
                    continue;
                }
                return Err((place, "is in one set only"));
            }
            let made = objects.map(|object| if texture { field(object, 8) } else { object });
            if made.contains(&0) || made[0] == made[1] {
                return Err((place, "has no memory of its own"));
            }
            views.push((place, made.map(|resource| field(resource, 0x28))));
            (0..2).for_each(|set| resources[set].push(made[set]));
        }
        for place in [0x390..0x630, 0x660..0x730].into_iter().flatten().step_by(8) {
            if !TEXTURES.contains(&place) && !BUFFERS.contains(&place) && place != UNUSED {
                views.push((place, look.pointers(place)));
            }
        }
        for (place, view) in views {
            if view == [0, 0] {
                continue;
            }
            if view.contains(&0) {
                return Err((place, "is in one set only"));
            }
            if (0..2).any(|set| !resources[set].contains(&field(view[set], 8))) {
                return Err((place, "shows other memory than its set's"));
            }
            let [first, second] = view.map(|view| field(view, 0x18) as u64);
            if first == 0 || second == 0 {
                return Err((place, "has no descriptor"));
            }
            pairs.push((place, first, second));
        }
    }
    Ok(pairs)
}

/// Where [`octumbra_guarded`] can go back to: its stack and shadow stack.
static SAVED: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

std::arch::global_asm!(
    // Calls rcx with rdx. 1 when it comes back, 0 when `octumbra_give_up` ended it. r8 keeps the way back.
    ".globl octumbra_guarded",
    ".def octumbra_guarded; .scl 2; .type 32; .endef",
    ".seh_proc octumbra_guarded",
    "octumbra_guarded:",
    "push rbx", ".seh_pushreg rbx",
    "push rbp", ".seh_pushreg rbp",
    "push rsi", ".seh_pushreg rsi",
    "push rdi", ".seh_pushreg rdi",
    "push r12", ".seh_pushreg r12",
    "push r13", ".seh_pushreg r13",
    "push r14", ".seh_pushreg r14",
    "push r15", ".seh_pushreg r15",
    "sub rsp, 0xc8", ".seh_stackalloc 0xc8",
    "movaps [rsp + 0x20], xmm6", ".seh_savexmm xmm6, 0x20",
    "movaps [rsp + 0x30], xmm7", ".seh_savexmm xmm7, 0x30",
    "movaps [rsp + 0x40], xmm8", ".seh_savexmm xmm8, 0x40",
    "movaps [rsp + 0x50], xmm9", ".seh_savexmm xmm9, 0x50",
    "movaps [rsp + 0x60], xmm10", ".seh_savexmm xmm10, 0x60",
    "movaps [rsp + 0x70], xmm11", ".seh_savexmm xmm11, 0x70",
    "movaps [rsp + 0x80], xmm12", ".seh_savexmm xmm12, 0x80",
    "movaps [rsp + 0x90], xmm13", ".seh_savexmm xmm13, 0x90",
    "movaps [rsp + 0xa0], xmm14", ".seh_savexmm xmm14, 0xa0",
    "movaps [rsp + 0xb0], xmm15", ".seh_savexmm xmm15, 0xb0",
    ".seh_endprologue",
    "mov [r8], rsp",
    "xor eax, eax",
    "rdsspq rax",
    "mov [r8 + 8], rax",
    "mov rax, rcx",
    "mov rcx, rdx",
    "call rax",
    "mov eax, 1",
    "2:",
    "movaps xmm6, [rsp + 0x20]",
    "movaps xmm7, [rsp + 0x30]",
    "movaps xmm8, [rsp + 0x40]",
    "movaps xmm9, [rsp + 0x50]",
    "movaps xmm10, [rsp + 0x60]",
    "movaps xmm11, [rsp + 0x70]",
    "movaps xmm12, [rsp + 0x80]",
    "movaps xmm13, [rsp + 0x90]",
    "movaps xmm14, [rsp + 0xa0]",
    "movaps xmm15, [rsp + 0xb0]",
    "add rsp, 0xc8",
    "pop r15",
    "pop r14",
    "pop r13",
    "pop r12",
    "pop rdi",
    "pop rsi",
    "pop rbp",
    "pop rbx",
    "ret",
    ".seh_endproc",
    // Leaves all calls since. The shadow stack gives them up as well, where there is one.
    ".globl octumbra_give_up",
    "octumbra_give_up:",
    "xor eax, eax",
    "rdsspq rax",
    "test rax, rax",
    "jz 3f",
    "mov rdx, [rcx + 8]",
    "sub rdx, rax",
    "shr rdx, 3",
    "incsspq rdx",
    "3:",
    "mov rsp, [rcx]",
    "xor eax, eax",
    "jmp 2b",
);

unsafe extern "win64" {
    fn octumbra_guarded(function: usize, argument: usize, saved: *const AtomicUsize) -> u32;
    fn octumbra_give_up(saved: *const AtomicUsize) -> !;
}

/// What the copied creating function gets for its calls. A place that is filled already is shared, so what stands there is
/// kept. All other memory is the second set's own, outside of the title's shared pool (lifetime 0).
const MADE: [(usize, *const ()); 7] = [
    (0x164_7940, texture as *const ()),
    (0x1d4_7da0, buffer as *const ()),
    (0x06e_baa0, own_buffer as *const ()),
    (0x164_7200, texture_view as *const ()),
    (0x0f7_d260, resource_view as *const ()),
    (0x1ce_8b90, other_view as *const ()),
    (0x06e_b740, buffer_view as *const ()),
];

/// Functions of the title's that release a texture, a buffer and the two kinds of views.
const END_TEXTURE: usize = 0x587_5ad0;
const END_BUFFER: usize = 0x4fa_f600;
const END_VIEW: usize = 0x1b7_8860;
const END_OTHER_VIEW: usize = 0x06b_9a20;

/// What the second set made, with the function that releases it.
static MADE_NOW: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

/// What `make` makes of the title's function at `rva`, unless something stands there. Gives the whole set up on a null.
unsafe fn made(existing: usize, rva: usize, end: usize, make: impl FnOnce(usize) -> usize) -> usize {
    if existing != 0 {
        return existing;
    }
    let made = LOOK.get().map_or(0, |look| make(look.title(rva)));
    if made == 0 {
        // SAFETY: only the copied creating function calls this, and it runs under `octumbra_guarded`. No frame between
        // holds anything to drop.
        unsafe { octumbra_give_up(SAVED.as_ptr()) }
    }
    MADE_NOW.lock().unwrap_or_else(|e| e.into_inner()).push((made, end));
    made
}

type A = usize;

unsafe extern "win64" fn texture(_: A, b: A, existing: A, d: A, e: A, f: A, g: A, h: A) -> A {
    // SAFETY: the title's function, with the arguments its caller gave.
    unsafe {
        made(existing, 0x164_7940, END_TEXTURE, |at| {
            std::mem::transmute::<A, extern "win64" fn(A, A, A, A, A, A, A, A) -> A>(at)(0, b, 0, d, e, f, g, h)
        })
    }
}

unsafe extern "win64" fn buffer(_: A, b: A, c: A, d: A, e: A, f: A, existing: A) -> A {
    // SAFETY: as above.
    unsafe {
        made(existing, 0x1d4_7da0, END_BUFFER, |at| {
            std::mem::transmute::<A, extern "win64" fn(A, A, A, A, A, A, A) -> A>(at)(0, b, c, d, e, f, 0)
        })
    }
}

#[allow(clippy::too_many_arguments)]
unsafe extern "win64" fn own_buffer(a: A, b: A, c: A, d: A, e: A, f: A, g: A, h: A, existing: A) -> A {
    // SAFETY: as above.
    unsafe {
        made(existing, 0x06e_baa0, END_BUFFER, |at| {
            std::mem::transmute::<A, extern "win64" fn(A, A, A, A, A, A, A, A, A) -> A>(at)(a, b, c, d, e, f, g, h, 0)
        })
    }
}

unsafe fn view(rva: usize, end: usize, object: A, description: A, existing: A) -> A {
    // SAFETY: as above.
    unsafe {
        made(existing, rva, end, |at| {
            std::mem::transmute::<A, extern "win64" fn(A, A, A) -> A>(at)(object, description, 0)
        })
    }
}

unsafe extern "win64" fn texture_view(object: A, description: A, existing: A) -> A {
    // SAFETY: as above.
    unsafe { view(0x164_7200, END_VIEW, object, description, existing) }
}

unsafe extern "win64" fn resource_view(object: A, description: A, existing: A) -> A {
    // SAFETY: as above.
    unsafe { view(0x0f7_d260, END_OTHER_VIEW, object, description, existing) }
}

unsafe extern "win64" fn other_view(object: A, description: A, existing: A) -> A {
    // SAFETY: as above.
    unsafe { view(0x1ce_8b90, END_OTHER_VIEW, object, description, existing) }
}

unsafe extern "win64" fn buffer_view(object: A, description: A, existing: A) -> A {
    // SAFETY: as above.
    unsafe { view(0x06e_b740, END_VIEW, object, description, existing) }
}

#[cfg(test)]
mod tests;
