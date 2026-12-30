//! Writes down what happens around the light of the probes, in the order the card gets it: the programs with all they
//! have bound, their indirect arguments and counters with the values, the queues, barriers and copies, and whoever
//! else touches the same memory. One `trace.txt` for each light recording, for [`FRAMES`] frames in a row.
//! Views that a program finds by a heap index it computes are not seen.
use std::fmt::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use super::super::{constant_range, hit};
use super::bound::{Source, from_memory, on_card};
use crate::barriers::around_buffer_reads;
use crate::descriptor::View;
use crate::host::{FastMap, HostList, QueueFence};
use crate::object::This;

/// The title's rays repeat after 32 frames. The rest covers lists that were already being recorded.
const FRAMES: u64 = 38;
/// Draws are far more than dispatches and repeat in each frame, so a few frames of them do.
const FRAMES_WITH_DRAWS: u64 = 3;
/// From the choice of the probes to the form that is read for each pixel. Memory they write is followed.
const PROBES: [u64; 25] = [
    ACTIVATE,
    0x39f0_e9ae_b156_a61c,
    0x3c68_9ab2_500f_de4d,
    0x75aa_1158_d144_3760,
    0xcb6a_dcc6_da26_13ff,
    0xaff1_2364_7773_4c5c,
    0x66d8_f8f6_a74f_eddb,
    0x306e_8053_bb5c_7b83,
    0x9ac4_b1d1_24bf_5473,
    0xf22a_76fc_b967_ee59,
    0x3adb_6fc8_6da1_1a5b,
    0x0f93_82de_7390_1605,
    0xf76a_be01_1ea6_78b3,
    0xca91_c139_2fd0_98a4,
    0xd5f6_125b_5272_3fc9,
    0xffdb_4344_5541_c981,
    0xa953_d5b9_3efe_8424,
    0xb48d_48f8_304e_5bd3,
    0x6bb4_93a3_9685_ddcc,
    0x51b2_cf55_e244_b3f5,
    0x8cb2_7ccf_2d50_c606,
    0x17e7_3620_4a05_a105,
    0xaf70_2fa3_ced4_e6be,
    0x76c3_5de1_c244_4e67,
    0x3506_a565_e0d3_a428,
];
/// These read the light of the probes for each pixel. They are written in full, but not what they write.
const READERS: [u64; 4] =
    [0x2dc3_64df_5d32_78b8, 0x940c_2635_dc13_12f4, 0x68c2_568a_d0d4_f2eb, 0x34fb_51b8_a031_2e82];
const ACTIVATE: u64 = 0xb538_852f_58c9_9307;
/// Buffers up to this size are saved with their values, such as counters and arguments.
const SMALL: u64 = 1024;
/// So much of constants, which are larger.
const OF_CONSTANTS: u64 = 256;
const VALUES: u64 = 32 << 20;
const MOST_EVENTS: usize = 600_000;
const MOST_TEXT: usize = 96 << 20;

static ON: AtomicBool = AtomicBool::new(false);
static DRAWS: AtomicBool = AtomicBool::new(false);
static FROM: AtomicU64 = AtomicU64::new(0);
static TAKEN: Mutex<Option<Taken>> = Mutex::new(None);

struct Taken {
    events: Vec<Event>,
    lost: u64,
    values: ID3D12Resource,
    used: u64,
    /// Small ranges the probes write. Another program that writes there is saved with the value too.
    small: Vec<(u64, u64)>,
}

/// Memory of the title, with the object it was named by. The object is 0 where a view names the memory alone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Place {
    pub object: usize,
    pub from: u64,
    pub bytes: u64,
    pub texture: bool,
}

impl Place {
    /// All of a buffer or texture.
    pub fn of(object: This) -> Self {
        let (from, bytes, texture) = crate::resource::memory_range(object).unwrap_or_default();
        Self { object: object as usize, from, bytes, texture }
    }

    pub fn memory(from: u64, bytes: u64) -> Self {
        Self { object: 0, from, bytes, texture: false }
    }

    /// `bytes` of the buffer `object` at `offset`.
    pub fn part(object: This, offset: u64, bytes: u64) -> Self {
        let all = Self::of(object);
        Self { from: all.from.saturating_add(offset), bytes: bytes.min(all.bytes.saturating_sub(offset)), ..all }
    }

    fn of_view(view: &View) -> Self {
        let object = match view {
            View::Shader(object, _) | View::Unordered(object, ..) => *object,
            _ => 0,
        };
        if let Some((from, bytes)) = constant_range(view) {
            return Self { object, from, bytes, texture: false };
        }
        match view {
            View::Shader(..) | View::Unordered(..) => Self::of(object as This),
            View::Placed(_, resource, words) => {
                let from = u64::from(words[10]) | u64::from(words[11]) << 32;
                Self { object, from, bytes: crate::resource::placed_bytes(resource).unwrap_or(0), texture: true }
            }
            _ => Self::default(),
        }
    }

    fn range(self) -> (u64, u64) {
        (self.from, self.from.saturating_add(self.bytes))
    }
}

pub(crate) struct Entry {
    /// `srv`, `uav` or `cbv`.
    pub kind: &'static str,
    pub register: u32,
    pub slot: u8,
    pub dwords: u32,
    /// None where the title's descriptor could not be read.
    pub view: Option<View>,
}

/// How much a program was asked to do.
pub(crate) enum Work<'a> {
    Direct([u32; 3]),
    /// The arguments and the counter, with the card's copy of each.
    Indirect { most: u32, stride: u32, reads: &'a [(Place, &'a ID3D12Resource, u64)] },
    Draw,
}

enum Value {
    None,
    Read(Vec<u8>),
    /// Where it lies in [`Taken::values`].
    Card { at: u64, bytes: u64 },
}

struct Bound {
    kind: &'static str,
    register: u32,
    slot: u8,
    dwords: u32,
    place: Place,
    words: Option<[u32; 10]>,
    known: bool,
    value: Value,
}

/// The fence behind the values of one program, once its list was sent.
type Behind = Arc<Mutex<Option<QueueFence>>>;

struct Program {
    names: Vec<u64>,
    asked: String,
    constants: Vec<(usize, Vec<u32>)>,
    bound: Vec<Bound>,
    behind: Option<Behind>,
}

pub(crate) enum Order {
    Global { sync: [u32; 2], access: [u32; 2] },
    Of { sync: [u32; 2], access: [u32; 2], layout: [u32; 2], flags: u32, place: Place },
    Alias { before: Place, after: Place },
}

enum What {
    Program(Program),
    /// A copy, or a clear where nothing is read.
    Copy { what: &'static str, to: Place, from: Option<Place> },
    Value { place: Place },
    Orders(Vec<Order>),
}

enum Event {
    /// On a list, known by its address. A list is recorded by one thread at a time.
    On(usize, What),
    Sent { frame: u64, queue: usize, lists: Vec<usize> },
    Signal { queue: usize, value: u64 },
    Waits { queue: usize, value: u64 },
}

/// Whether a trace runs.
#[inline]
pub(crate) fn on() -> bool {
    ON.load(Relaxed)
}

/// Whether draws belong to it now.
#[inline]
pub(crate) fn draws() -> bool {
    DRAWS.load(Relaxed)
}

fn taken() -> MutexGuard<'static, Option<Taken>> {
    TAKEN.lock().unwrap_or_else(|e| e.into_inner())
}

fn key(list: &HostList) -> usize {
    list.list.as_raw() as usize
}

fn add(event: Event) {
    if let Some(taken) = taken().as_mut() {
        if taken.events.len() < MOST_EVENTS {
            taken.events.push(event);
        } else {
            taken.lost += 1;
        }
    }
}

pub(super) fn start() {
    let Some(host) = crate::host::host() else { return };
    let (heap, state) = (D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST);
    match hit::make_buffer(&host.device, VALUES, heap, D3D12_RESOURCE_FLAG_NONE, state) {
        Ok(values) => {
            *taken() = Some(Taken { events: Vec::new(), lost: 0, values, used: 0, small: Vec::new() });
            FROM.store(crate::queue::presented(), Relaxed);
            DRAWS.store(true, Relaxed);
            ON.store(true, Relaxed);
        }
        Err(why) => tracing::warn!(why, "probe trace: not started"),
    }
}

/// Ends the trace, or the part with draws, once enough frames were shown. Frames count in a menu as well.
pub(super) fn follow() {
    let shown = crate::queue::presented().saturating_sub(FROM.load(Relaxed));
    if shown >= FRAMES_WITH_DRAWS {
        DRAWS.store(false, Relaxed);
    }
    if shown >= FRAMES {
        ON.store(false, Relaxed);
    }
}

fn overlap(a: (u64, u64), b: (u64, u64)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

/// Behind a program on `list`, with what it has bound and its render targets.
pub(crate) fn program(
    list: &HostList,
    names: impl Iterator<Item = u64>,
    work: Work<'_>,
    constants: impl Iterator<Item = (usize, Vec<u32>)>,
    entries: impl Iterator<Item = Entry>,
    targets: impl Iterator<Item = This>,
) {
    let names: Vec<u64> = names.collect();
    let probes = names.iter().any(|name| PROBES.contains(name));
    let full = probes || names.iter().any(|name| READERS.contains(name));
    let mut bound = Vec::new();
    let mut views = Vec::new();
    for Entry { kind, register, slot, dwords, view } in entries {
        let place = view.as_ref().map(Place::of_view).unwrap_or_default();
        if !full && (view.is_none() || kind == "cbv") {
            continue;
        }
        let words = match &view {
            Some(View::Shader(_, words) | View::Unordered(_, _, words)) if full => *words,
            Some(View::Placed(_, _, words)) if full => words[..10].try_into().ok(),
            _ => None,
        };
        bound.push(Bound { kind, register, slot, dwords, place, words, known: view.is_some(), value: Value::None });
        views.push(view.clone());
        if full && let Some(View::Unordered(_, counter, Some(words))) = view && counter != 0 {
            let offset = u64::from(words[6]) | u64::from(words[7]) << 32;
            let place = Place::part(counter as This, offset, 4);
            bound.push(Bound { kind: "counter", register, slot, dwords, place, words: None, known: true, value: Value::None });
            views.push(Some(View::Constant(place.from, 4)));
        }
    }
    for target in targets.filter(|target| !target.is_null()) {
        let place = Place::of(target);
        bound.push(Bound { kind: "target", register: 0, slot: 0, dwords: 0, place, words: None, known: true, value: Value::None });
        views.push(None);
    }
    let mut copies: Vec<(usize, ID3D12Resource, u64, u64)> = Vec::new();
    let small = if full { Vec::new() } else { taken().as_ref().map(|taken| taken.small.clone()).unwrap_or_default() };
    for (n, view) in views.iter().enumerate() {
        let Some(view) = view else { continue };
        let entry = &mut bound[n];
        let Place { from, bytes, texture, .. } = entry.place;
        let writes_small = || entry.kind == "uav" && small.iter().any(|&range| overlap(range, (from, from + bytes)));
        let constants = entry.kind == "cbv";
        if texture || from == 0 || bytes == 0 || !constants && bytes > SMALL || !full && !writes_small() {
            continue;
        }
        let wanted = if constants { bytes.min(OF_CONSTANTS) } else { bytes };
        match on_card(view, from, wanted) {
            Some((Source::Buffer { buffer, offset }, left)) => copies.push((n, buffer, offset, wanted.min(left) & !3)),
            _ => entry.value = from_memory(from, wanted).map_or(Value::None, Value::Read),
        }
    }
    let asked = match work {
        Work::Direct([x, y, z]) => format!("dispatch {x} {y} {z}"),
        Work::Draw => "draw".into(),
        Work::Indirect { most, stride, reads } => {
            for &(place, buffer, offset) in reads {
                if full {
                    copies.push((bound.len(), buffer.clone(), offset, place.bytes.min(SMALL) & !3));
                }
                bound.push(Bound {
                    kind: "arguments", register: 0, slot: 0, dwords: 0, place, words: None, known: true, value: Value::None,
                });
            }
            format!("indirect most {most} stride {stride}")
        }
    };
    if probes {
        let written = bound.iter().filter(|entry| matches!(entry.kind, "uav" | "counter" | "arguments"));
        let small = written.map(|entry| entry.place).filter(|place| !place.texture && (1..=SMALL).contains(&place.bytes));
        let small: Vec<_> = small.map(Place::range).collect();
        if let Some(taken) = taken().as_mut() {
            for range in small {
                if !taken.small.contains(&range) {
                    taken.small.push(range);
                }
            }
        }
    }
    let behind = save_values(list, &mut bound, copies);
    let constants = if full { constants.collect() } else { Vec::new() };
    add(Event::On(key(list), What::Program(Program { names, asked, constants, bound, behind })));
}

fn save_values(list: &HostList, bound: &mut [Bound], copies: Vec<(usize, ID3D12Resource, u64, u64)>) -> Option<Behind> {
    if copies.is_empty() {
        return None;
    }
    let (into, start) = {
        let mut taken = taken();
        let taken = taken.as_mut()?;
        let bytes: u64 = copies.iter().map(|copy| copy.3).sum();
        if taken.used + bytes > VALUES {
            return None;
        }
        taken.used += bytes;
        (taken.values.clone(), taken.used - bytes)
    };
    crate::barriers::flush(list);
    let mut sources: Vec<ID3D12Resource> = Vec::new();
    for (_, buffer, ..) in &copies {
        if !sources.contains(buffer) {
            sources.push(buffer.clone());
        }
    }
    around_buffer_reads(&list.list, sources.iter(), || {
        let mut at = start;
        for (n, buffer, offset, bytes) in &copies {
            // SAFETY: an open list, and ranges inside both buffers, which the list keeps.
            unsafe { list.list.CopyBufferRegion(&into, at, buffer, *offset, *bytes) };
            bound[*n].value = Value::Card { at, bytes: *bytes };
            at += bytes;
        }
    });
    sources.iter().for_each(|buffer| list.keep(buffer));
    list.keep(&into);
    list.mark_work();
    let behind = Behind::default();
    let known = behind.clone();
    list.after_signal(move |fence| *known.lock().unwrap_or_else(|e| e.into_inner()) = Some(fence));
    Some(behind)
}

#[cold]
pub(crate) fn copied(list: &HostList, what: &'static str, to: Place, from: Place) {
    add(Event::On(key(list), What::Copy { what, to, from: Some(from) }));
}

#[cold]
pub(crate) fn cleared(list: &HostList, what: &'static str, object: This) {
    add(Event::On(key(list), What::Copy { what, to: Place::of(object), from: None }));
}

/// A value the title has written at the end of the work before it.
#[cold]
pub(crate) fn value_written(list: &HostList, address: u64, bytes: u64) {
    add(Event::On(key(list), What::Value { place: Place::memory(address, bytes) }));
}

#[cold]
pub(crate) fn ordered(list: &HostList, orders: Vec<Order>) {
    if !orders.is_empty() {
        add(Event::On(key(list), What::Orders(orders)));
    }
}

/// Right before `lists` go to host queue `queue`, under the lock that keeps the order of submissions.
#[cold]
pub(crate) fn sent(queue: usize, lists: &[Option<ID3D12CommandList>]) {
    let lists = lists.iter().flatten().map(|list| list.as_raw() as usize).collect();
    add(Event::Sent { frame: crate::queue::presented(), queue, lists });
}

#[cold]
pub(crate) fn signalled(queue: usize, value: u64) {
    add(Event::Signal { queue, value });
}

/// Host queue `queue` waits until the other one has signalled `value`.
#[cold]
pub(crate) fn waits(queue: usize, value: u64) {
    add(Event::Waits { queue, value });
}

/// Ends the trace and writes it. The frames that had the probes in them, and all that were followed.
pub(super) fn save(into: &Path) -> Option<[u64; 2]> {
    ON.store(false, Relaxed);
    DRAWS.store(false, Relaxed);
    let taken = taken().take()?;
    let ready = |behind: &Behind| behind.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(QueueFence::is_complete);
    let waited = std::time::Instant::now();
    while waited.elapsed().as_secs() < 3 && !taken.events.iter().all(|event| match event {
        Event::On(_, What::Program(program)) => program.behind.as_ref().is_none_or(ready),
        _ => true,
    }) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let values = read_values(&taken);
    let value = |program: &Program, value: &Value| match value {
        Value::Read(bytes) => Some(bytes.clone()),
        Value::Card { at, bytes } if program.behind.as_ref().is_some_and(ready) => {
            values.get(*at as usize..(at + bytes) as usize).map(<[u8]>::to_vec)
        }
        _ => None,
    };
    let (text, with_probes) = text(&taken.events, taken.lost, value);
    if let Err(error) = std::fs::write(into.join("trace.txt"), text) {
        tracing::warn!(%error, "probe trace: not written");
        return None;
    }
    let shown = crate::queue::presented().saturating_sub(FROM.load(Relaxed)).min(FRAMES);
    Some([with_probes, shown])
}

fn read_values(taken: &Taken) -> Vec<u8> {
    let mut at = std::ptr::null_mut();
    let range = D3D12_RANGE { Begin: 0, End: taken.used as usize };
    // SAFETY: a readback buffer of at least `used` bytes. Values whose fence is not reached are not looked at.
    unsafe {
        if taken.used == 0 || taken.values.Map(0, Some(&range), Some(&mut at)).is_err() {
            return Vec::new();
        }
        let values = std::slice::from_raw_parts(at.cast::<u8>(), taken.used as usize).to_vec();
        taken.values.Unmap(0, Some(&D3D12_RANGE::default()));
        values
    }
}

/// Ranges without gaps or overlaps, in order.
#[derive(Default)]
struct Ranges(Vec<(u64, u64)>);

impl Ranges {
    fn new(mut all: Vec<(u64, u64)>) -> Self {
        all.retain(|range| range.0 != 0 && range.0 < range.1);
        all.sort_unstable();
        let mut merged: Vec<(u64, u64)> = Vec::new();
        for range in all {
            match merged.last_mut() {
                Some(last) if range.0 <= last.1 => last.1 = last.1.max(range.1),
                _ => merged.push(range),
            }
        }
        Self(merged)
    }

    fn touch(&self, place: Place) -> bool {
        let range = place.range();
        let after = self.0.partition_point(|known| known.1 <= range.0);
        self.0.get(after).is_some_and(|&known| overlap(known, range))
    }
}

/// What the probes write and read, and the places by which they name what they write.
struct Followed {
    written: Ranges,
    read: Ranges,
    names: std::collections::BTreeMap<(u64, u64), Place>,
    longest: u64,
}

impl Followed {
    fn new(events: &[Event]) -> Self {
        let (mut written, mut read) = (Vec::new(), Vec::new());
        let (mut names, mut longest) = (std::collections::BTreeMap::new(), 0);
        for event in events {
            let Event::On(_, What::Program(program)) = event else { continue };
            if !program.names.iter().any(|name| PROBES.contains(name)) {
                continue;
            }
            for Bound { kind, place, .. } in &program.bound {
                match *kind {
                    "uav" | "counter" | "arguments" => {
                        written.push(place.range());
                        names.insert(place.range(), *place);
                        longest = longest.max(place.bytes);
                    }
                    "srv" => read.push(place.range()),
                    _ => {}
                }
            }
        }
        Self { written: Ranges::new(written), read: Ranges::new(read), names, longest }
    }

    /// Whether `place` is memory the probes write, named in a way of its own: as the other kind, as another object or
    /// with other limits.
    fn alias(&self, place: Place) -> bool {
        let range = place.range();
        self.written.touch(place)
            && self.names.range((range.0.saturating_sub(self.longest), 0)..(range.1, 0))
                .any(|(&known, by)| overlap(known, range) && (known != range || by.texture != place.texture))
    }
}

fn put_place(out: &mut String, place: Place, followed: &Followed) {
    let Place { object, from, bytes, texture } = place;
    let kind = if texture { "texture" } else { "buffer" };
    let _ = write!(out, "{kind} {from:x} bytes {bytes} object {object:x}");
    if followed.alias(place) {
        out.push_str(" ALIAS");
    }
}

fn put_words(out: &mut String, bytes: &[u8]) {
    for word in bytes.as_chunks::<4>().0 {
        let _ = write!(out, " {:x}", u32::from_le_bytes(*word));
    }
}

/// The trace as text, and the number of frames that chose probes.
fn text(events: &[Event], lost: u64, value: impl Fn(&Program, &Value) -> Option<Vec<u8>>) -> (String, u64) {
    let followed = Followed::new(events);
    let mut out = String::from(
        "# Programs, copies and barriers in the order of their queue. `full` programs have all they bind, the others only \
         what lies in memory the probes use. ALIAS: memory the probes write, under another name or with other limits.\n\
         # Values are those behind the program, in hexadecimal words. `same` is the last one of that place.\n",
    );
    let mut waiting: FastMap<usize, Vec<&What>> = FastMap::default();
    let mut last: FastMap<(u64, u64), Vec<u8>> = FastMap::default();
    let (mut frames, mut left_out) = (std::collections::BTreeSet::new(), 0);
    for event in events {
        match event {
            Event::On(list, what) => waiting.entry(*list).or_default().push(what),
            Event::Signal { queue, value } => _ = writeln!(out, "signal queue {queue} value {value}"),
            Event::Waits { queue, value } => _ = writeln!(out, "wait queue {queue} for {value} of the other"),
            Event::Sent { frame, queue, lists } => {
                let _ = writeln!(out, "sent queue {queue} frame {frame} lists {}", lists.len());
                for (n, list) in lists.iter().enumerate() {
                    let whats = waiting.remove(list).unwrap_or_default();
                    if out.len() > MOST_TEXT {
                        left_out += whats.len();
                        continue;
                    }
                    let is_probes = |what: &&What| matches!(what, What::Program(program) if program.names.iter().any(|name| PROBES.contains(name)));
                    if whats.iter().any(|what| matches!(what, What::Program(program) if program.names.contains(&ACTIVATE))) {
                        frames.insert(*frame);
                    }
                    let probes = whats.iter().any(is_probes);
                    let mut of_list = String::new();
                    for what in whats {
                        put(&mut of_list, what, probes, &followed, &mut last, &value);
                    }
                    if !of_list.is_empty() {
                        let _ = write!(out, " list {n} {list:x}\n{of_list}");
                    }
                }
            }
        }
    }
    let never: usize = waiting.values().map(Vec::len).sum();
    let _ = writeln!(out, "# {} frames with probes. {never} commands on lists that were not sent, {left_out} left out, {lost} lost.", frames.len());
    (out, frames.len() as u64)
}

fn put(
    out: &mut String,
    what: &What,
    all_orders: bool,
    followed: &Followed,
    last: &mut FastMap<(u64, u64), Vec<u8>>,
    value: &impl Fn(&Program, &Value) -> Option<Vec<u8>>,
) {
    let written = |place: Place| followed.written.touch(place);
    let used = |place: Place| written(place) || followed.read.touch(place);
    match what {
        What::Program(program) => {
            let full = program.names.iter().any(|name| PROBES.contains(name) || READERS.contains(name));
            let draw = program.asked == "draw";
            let shown = |entry: &&Bound| {
                let writes = matches!(entry.kind, "uav" | "target") && !draw;
                full || if writes { used(entry.place) } else { written(entry.place) }
            };
            if !full && !program.bound.iter().any(|entry| shown(&entry)) {
                return;
            }
            out.push_str("  program");
            program.names.iter().for_each(|name| _ = write!(out, " {name:016x}"));
            let _ = writeln!(out, " {}{}", program.asked, if full { " full" } else { "" });
            for (slot, words) in &program.constants {
                let _ = write!(out, "   constants {slot}");
                words.iter().for_each(|word| _ = write!(out, " {word:x}"));
                out.push('\n');
            }
            for entry in program.bound.iter().filter(shown) {
                let Bound { kind, register, slot, dwords, .. } = entry;
                let _ = write!(out, "   {kind} {register} table {slot} {dwords} ");
                if !entry.known {
                    out.push_str("not readable\n");
                    continue;
                }
                put_place(out, entry.place, followed);
                if let Some(words) = &entry.words {
                    out.push_str(" view");
                    words.iter().for_each(|word| _ = write!(out, " {word:x}"));
                }
                if let Some(bytes) = value(program, &entry.value) {
                    let place = (entry.place.from, bytes.len() as u64);
                    if last.get(&place) == Some(&bytes) {
                        out.push_str(" value same");
                    } else {
                        out.push_str(" value");
                        put_words(out, &bytes);
                        last.insert(place, bytes);
                    }
                } else if !matches!(entry.value, Value::None) {
                    out.push_str(" value not known");
                }
                out.push('\n');
            }
        }
        What::Copy { what, to, from } => {
            if used(*to) || from.is_some_and(written) {
                let _ = write!(out, "  {what} to ");
                put_place(out, *to, followed);
                if let Some(from) = from {
                    out.push_str(" from ");
                    put_place(out, *from, followed);
                }
                out.push('\n');
            }
        }
        What::Value { place } => {
            if used(*place) {
                out.push_str("  value written to ");
                put_place(out, *place, followed);
                out.push('\n');
            }
        }
        What::Orders(orders) => {
            for order in orders {
                match order {
                    Order::Global { sync, access } if all_orders => {
                        let _ = writeln!(out, "  barrier sync {sync:x?} access {access:x?}");
                    }
                    Order::Of { sync, access, layout, flags, place } if all_orders || written(*place) => {
                        let _ = write!(out, "  barrier sync {sync:x?} access {access:x?} layout {layout:?} flags {flags:x} on ");
                        put_place(out, *place, followed);
                        out.push('\n');
                    }
                    Order::Alias { before, after } if all_orders || written(*before) || written(*after) => {
                        out.push_str("  aliasing barrier before ");
                        put_place(out, *before, followed);
                        out.push_str(" after ");
                        put_place(out, *after, followed);
                        out.push('\n');
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COUNTER: (u64, u64) = (0x1000, 16);

    fn bound(kind: &'static str, from: u64, bytes: u64, texture: bool, value: Option<u32>) -> Bound {
        let value = value.map_or(Value::None, |value| Value::Read(value.to_le_bytes().to_vec()));
        let place = Place { object: 0, from, bytes, texture };
        Bound { kind, register: 0, slot: 1, dwords: 0, place, words: None, known: true, value }
    }

    fn ran(list: usize, name: u64, bound: Vec<Bound>) -> Event {
        let program = Program { names: vec![name], asked: "dispatch 1 1 1".into(), constants: Vec::new(), bound, behind: None };
        Event::On(list, What::Program(program))
    }

    fn sent(queue: usize, lists: &[usize]) -> Event {
        Event::Sent { frame: 5, queue, lists: lists.to_vec() }
    }

    fn written(events: &[Event]) -> String {
        text(events, 0, |_, value| match value {
            Value::Read(bytes) => Some(bytes.clone()),
            _ => None,
        }).0
    }

    #[test]
    fn programs_stand_in_the_order_they_were_sent_in() {
        let uses = || vec![bound("uav", COUNTER.0, COUNTER.1, false, None)];
        // List 2 is recorded first and sent last. List 1 is used twice.
        let events = [
            ran(2, PROBES[2], uses()), ran(1, PROBES[0], uses()), sent(0, &[1]), Event::Signal { queue: 0, value: 9 },
            ran(1, PROBES[1], uses()), Event::Waits { queue: 1, value: 9 }, sent(1, &[1, 2]), ran(3, PROBES[3], uses()),
        ];
        let text = written(&events);
        let places = [PROBES[0], PROBES[1], PROBES[2]].map(|name| text.find(&format!("{name:016x}")).unwrap());
        assert!(places.is_sorted(), "{text}");
        assert!(!text.contains(&format!("{:016x}", PROBES[3])) && text.contains("1 commands on lists that were not sent"));
        assert!(text.find("signal queue 0 value 9").unwrap() < text.find("wait queue 1 for 9").unwrap());
    }

    #[test]
    fn other_programs_show_only_what_touches_the_probes() {
        let events = [
            ran(1, PROBES[0], vec![
                bound("uav", COUNTER.0, COUNTER.1, false, Some(7)), bound("srv", 0x9000, 64, false, None),
            ]),
            // Clears the counter and has something of its own bound.
            ran(1, 0xc1ea, vec![bound("uav", COUNTER.0, COUNTER.1, false, Some(0)), bound("uav", 0x5000, 16, false, None)]),
            ran(1, 0xbad, vec![bound("srv", 0x9000, 64, false, None), bound("uav", 0x5000, 16, false, None)]),
            // Fills what the probes only read.
            ran(1, 0xf111, vec![bound("uav", 0x9000, 64, false, None)]),
            // A texture in the same memory, one byte into it.
            ran(1, 0xa11a5, vec![bound("uav", COUNTER.0 + 15, 4096, true, None)]),
            sent(0, &[1]),
        ];
        let text = written(&events);
        assert!(text.contains("00000000000c1ea dispatch") && text.contains("value 0\n"), "{text}");
        assert!(text.contains("0000000f111") && !text.contains("0000000000bad") && !text.contains(" 5000 "), "{text}");
        let aliases: Vec<_> = text.lines().filter(|line| line.ends_with("ALIAS")).collect();
        assert_eq!(aliases, ["   uav 0 table 1 0 texture 100f bytes 4096 object 0 ALIAS"], "{text}");
    }

    #[test]
    fn barriers_and_copies_elsewhere_are_left_out() {
        let of = |from| Order::Of { sync: [1; 2], access: [0; 2], layout: [0; 2], flags: 0, place: Place::memory(from, 16) };
        let global = || Order::Global { sync: [1, 1], access: [0, 0] };
        let copy = |to, from| What::Copy { what: "copy", to: Place::memory(to, 16), from: Some(Place::memory(from, 16)) };
        let events = [
            ran(1, PROBES[0], vec![bound("uav", COUNTER.0, COUNTER.1, false, None)]),
            Event::On(1, What::Orders(vec![global(), of(0x7000)])),
            Event::On(2, What::Orders(vec![global(), of(0x7000), of(COUNTER.0)])),
            Event::On(2, copy(COUNTER.0, 0x7000)),
            Event::On(2, copy(0x8000, 0x7000)),
            sent(0, &[1, 2]),
        ];
        let text = written(&events);
        let with_probes = text.split(" list 1 ").next().unwrap();
        assert_eq!(with_probes.matches("  barrier").count(), 2, "{text}");
        assert_eq!((text.matches("  barrier").count(), text.matches("  copy").count()), (3, 1), "{text}");
    }

    #[test]
    fn a_value_is_written_out_only_where_it_changes() {
        let counts = |value| ran(1, PROBES[0], vec![bound("uav", COUNTER.0, COUNTER.1, false, Some(value))]);
        let text = written(&[counts(7), counts(7), counts(8), sent(0, &[1])]);
        let values: Vec<_> = text.lines().filter_map(|line| line.split_once(" value ")).map(|(_, value)| value).collect();
        assert_eq!(values, ["7", "same", "8"]);
    }

    /// A program that writes a counter.
    fn writer(device: &ID3D12Device) -> (ID3D12RootSignature, ID3D12PipelineState) {
        let source = r#"
            cbuffer Set : register(b0) { uint count; };
            RWByteAddressBuffer counter : register(u0);
            [RootSignature("RootConstants(num32BitConstants=1, b0), UAV(u0)")]
            [numthreads(1, 1, 1)]
            void main() { counter.Store(0, count); }
        "#;
        let code = crate::host::compile(source, windows::core::s!("main"), windows::core::s!("cs_5_1")).unwrap();
        // SAFETY: a compiled program that holds its root signature, and descriptions that live through the calls.
        unsafe {
            let root: ID3D12RootSignature = device.CreateRootSignature(0, &code).unwrap();
            let mut desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::ManuallyDrop::new(Some(root.clone())),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            };
            let pass = device.CreateComputePipelineState(&desc).unwrap();
            std::mem::ManuallyDrop::drop(&mut desc.pRootSignature);
            (root, pass)
        }
    }

    /// Made-up passes on the card. One counts, another program clears the counter, one counts again, and a texture
    /// takes the same memory.
    #[test]
    #[ignore = "requires D3D12"]
    fn a_counter_clear_and_an_alias_are_caught_on_the_card() {
        let host = crate::host::host().unwrap();
        let layout = std::alloc::Layout::from_size_align(1 << 16, 1 << 16).unwrap();
        // SAFETY: a layout with a size. The memory is kept, as the program's copy of it stays registered.
        let memory = unsafe { std::alloc::alloc_zeroed(layout) } as u64;
        let copy = crate::shadow::find(memory, 256).unwrap();
        let (root, pass) = writer(&host.device);
        let mut words = [0u32; 16];
        (words[0], words[1], words[4], words[5]) = (0, 1, 4, 4);
        (words[10], words[11]) = (memory as u32, (memory >> 32) as u32);
        let mut buffer = [0u32; 14];
        buffer[0] = 1;
        let counter = || View::Placed(true, buffer, words);

        start();
        assert!(on());
        let list = host.new_list().unwrap();
        let entry = |view| Entry { kind: "uav", register: 0, slot: 1, dwords: 0, view: Some(view) };
        for (name, count) in [(PROBES[0], 7), (0xc1ea, 0), (PROBES[4], 5)] {
            // SAFETY: an open list, and a buffer that the test keeps.
            unsafe {
                list.list.SetComputeRootSignature(&root);
                list.list.SetPipelineState(&pass);
                list.list.SetComputeRoot32BitConstant(0, count, 0);
                list.list.SetComputeRootUnorderedAccessView(1, copy.buffer.GetGPUVirtualAddress() + copy.offset(memory));
                list.list.Dispatch(1, 1, 1);
            }
            list.mark_work();
            program(&list, [name].into_iter(), Work::Direct([1; 3]), std::iter::empty(), [entry(counter())].into_iter(), std::iter::empty());
        }
        // A 64x64 texture of 4 bytes a pixel.
        let mut texture = [0u32; 14];
        (texture[0], texture[4], texture[6], texture[7], texture[8], texture[9]) = (3, 64, 64, 1 | 1 << 16, 28, 1);
        let taken_over = View::Placed(true, texture, words);
        program(&list, [0xa11a5].into_iter(), Work::Direct([1; 3]), std::iter::empty(), [entry(taken_over)].into_iter(), std::iter::empty());
        list.close();
        host.wait_for_test(&[&list]);
        list.release();

        let folder = std::env::temp_dir().join(format!("larp-probe-trace-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let [with_probes, _] = save(&folder).unwrap();
        let text = std::fs::read_to_string(folder.join("trace.txt")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(with_probes, 1, "{text}");
        let values: Vec<_> = text.lines().filter_map(|line| line.split_once(" value ")).map(|(_, value)| &value[..1]).collect();
        // The signal behind the list has a value of the fence as well.
        assert_eq!(values[..3], ["7", "0", "5"], "{text}");
        assert!(text.contains("000000000000c1ea dispatch"), "{text}");
        assert!(text.lines().any(|line| line.contains(" texture ") && line.ends_with("ALIAS")), "{text}");
    }
}
