//! Saves what the title's programs for bounced light, occlusion and shadow masks read or write, to run them again
//! offline. The bytes are copied right behind each dispatch, without a shader.
//! Each dispatch gets a `.bin` with the bytes and a `.txt` that says what lies where.
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use windows::Win32::Graphics::Direct3D12::*;

use super::super::energy::WordReadback;
use super::{FIRST_FRAMES, LATER_STEP, Press};
use super::super::{Part as First, binding_of, constant_range, hit, part};
use crate::barriers::{ACCESS_COPY_SOURCE, LAYOUT_UNDEFINED, around, around_buffer_reads, holds, record_textures7};
use crate::descriptor::View;
use crate::host::HostList;
use crate::object::This;

/// The history of bounced light for each pixel. All it has bound is saved.
const HISTORY: u64 = 0x34fb_51b8_a031_2e82;
/// The light of the probes for each pixel. Of this one the buffers it reads are saved, which hold the probes.
const GATHER: u64 = 0x2dc3_64df_5d32_78b8;
/// Of these only what they write is saved, with their constants.
const OUTPUTS_OF: [u64; 28] = [
    // Occlusion with its main direction: found on the screen, then filtered.
    0x1171_43a2_78e9_a631,
    0x6edb_bef1_8c70_bf09,
    0xfd6b_ee80_8eca_9976,
    0x488b_12f5_81b3_7bfc,
    0x3811_b073_4e38_9cd6,
    0x3e55_d5ea_47db_cfb1,
    0xc256_ba4a_5ae0_7ebe,
    0x58ea_f4a1_7110_2e0a,
    // Sun shadows, with the traced ones in them.
    0x191e_caed_66ee_a3b1,
    0x65de_113e_23fa_4fdd,
    0x240c_b516_c1af_0bc3,
    0x31d7_0320_7b51_549a,
    0x1d44_a723_bdeb_bf27,
    // Lamp shadows, first as traced and then smoothed.
    0x4e81_6e1e_f600_ddcf,
    0x07c9_3bfb_77fe_cebb,
    0x002e_93a6_cc2a_a355,
    0x0e64_f14f_ae06_0d04,
    0x96cc_b14e_f981_fd85,
    0xdbdb_f362_9872_7135,
    0x559d_9f01_84e1_5fe3,
    0xeb9a_057a_81d1_8c42,
    0xe6ac_855a_4cdd_b16d,
    0xb1eb_5db3_61c1_0621,
    0xc078_2359_1d4c_66c0,
    0xa7ea_75e2_653e_54d1,
    // Fog and clouds at half size, put together with the frames before. The last number says how sure a point is.
    0xdb96_7f7b_25eb_a39a,
    0xe1a4_af1d_3785_a7ab,
    0x982f_3ccc_d5c0_4294,
];
/// How the light of the probes comes about. Only in a light recording.
const PROBES: [u64; 4] = [
    // How many frames of old light a probe may use.
    0x51b2_cf55_e244_b3f5,
    // What the rays brought, put into the probes. Then the filter with the history, then the form that `GATHER` reads.
    INJECT,
    0x8cb2_7ccf_2d50_c606,
    0x17e7_3620_4a05_a105,
];
/// The one of [`PROBES`] that reads the ray hits, about 7 MB.
const INJECT: u64 = 0x6bb4_93a3_9685_ddcc;
/// The finished lamp shadows, 14 MB a frame. A light recording takes them in every fourth frame.
const LAMPS: u64 = 0xb1eb_5db3_61c1_0621;
/// The ray hits are saved for these first ones and for the one 32 frames behind, where the title's rays repeat.
const HIT_FRAMES: u32 = 4;
const HITS_AGAIN: u32 = HIT_FRAMES - 1 + 32;
/// Occlusion with its main direction, which `GATHER` reads.
const OCCLUSION: u64 = OUTPUTS_OF[0];
/// The table with what belongs to a program alone. The other one is shared by all and holds the scene.
const OWN_TABLE: u8 = 1;
/// Places in [`HISTORY`]'s own table: new and finished bounced light, new and finished reflections, the frames kept.
const LIGHT_OF_HISTORY: [u32; 5] = [120, 184, 88, 192, 136];
/// Its constants, the normals, the kind of surface, and the limit of the history.
const SURFACE_OF_HISTORY: [u32; 6] = [0, 16, 48, 56, 216, 224];
const PROGRAMS: usize = 2 + OUTPUTS_OF.len() + PROBES.len();
/// A view may run a program too, such as a mirror.
const MOST_IN_A_FRAME: u32 = 2;
/// For all files of a press together. A light recording has more pictures beside them.
const MOST_OF_A_PRESS: u64 = 1300 << 20;
const MOST_OF_A_LIGHT_PRESS: u64 = 1200 << 20;
/// More of one buffer is left out.
const MOST_OF_A_BUFFER: u64 = 16 << 20;
/// Larger entries of [`PROBES`] are left out. A probe has 64 directions, so theirs are smaller than a picture.
const MOST_FOR_PROBES: u64 = 3 << 20;
const MOST_FOR_INJECT: u64 = 8 << 20;
const PLACED: u64 = D3D12_TEXTURE_DATA_PLACEMENT_ALIGNMENT as u64;

static RECORDING: AtomicBool = AtomicBool::new(false);
static UNTIL: AtomicU64 = AtomicU64::new(0);
static TAKEN: Mutex<Taken> = Mutex::new(Taken::none(Press::Reflections));
/// Bytes asked for in this press.
static BYTES: AtomicU64 = AtomicU64::new(0);
/// Dispatches whose copies are on a list, and files written.
static ASKED: AtomicU32 = AtomicU32::new(0);
static SAVED: AtomicU32 = AtomicU32::new(0);
static INTO: Mutex<PathBuf> = Mutex::new(PathBuf::new());

/// What this frame and this press have saved already.
struct Taken {
    press: Press,
    frame: u64,
    programs: [u32; PROGRAMS],
    of_press: [u32; PROGRAMS],
}

impl Taken {
    const fn none(press: Press) -> Self {
        Self { press, frame: 0, programs: [0; PROGRAMS], of_press: [0; PROGRAMS] }
    }

    /// The number of this dispatch in its frame and in the press, or none if the frame has enough of them.
    fn take(&mut self, frame: u64, at: usize) -> Option<(u32, u32)> {
        if self.frame != frame {
            self.frame = frame;
            self.programs = [0; PROGRAMS];
        }
        if self.programs[at] >= MOST_IN_A_FRAME {
            return None;
        }
        self.programs[at] += 1;
        self.of_press[at] += 1;
        Some((self.programs[at] - 1, self.of_press[at] - 1))
    }
}

#[inline]
pub(crate) fn recording() -> bool {
    RECORDING.load(Relaxed)
}

fn position(program: u64) -> Option<usize> {
    [HISTORY, GATHER].iter().chain(&OUTPUTS_OF).chain(&PROBES).position(|&known| known == program)
}

/// Whether the dispatch with this number in the press is saved.
fn chosen(press: Press, program: u64, number: u32) -> bool {
    let first = number < FIRST_FRAMES;
    match program {
        _ if press != Press::Light => !PROBES.contains(&program),
        GATHER => true,
        HISTORY => first || number.is_multiple_of(LATER_STEP),
        LAMPS => number.is_multiple_of(LATER_STEP),
        OCCLUSION => first,
        INJECT => number < HIT_FRAMES || number == HITS_AGAIN,
        _ => PROBES.contains(&program),
    }
}

/// A light recording takes all of [`HISTORY`] once, which has the depth to tell the frame by.
fn wanted(press: Press, program: u64, number: u32, entry: &Entry) -> bool {
    let own = entry.slot == OWN_TABLE;
    match program {
        HISTORY if press != Press::Light || number == 0 => true,
        HISTORY => {
            let surface = number < FIRST_FRAMES && SURFACE_OF_HISTORY.contains(&entry.dwords);
            own && (surface || LIGHT_OF_HISTORY.contains(&entry.dwords))
        }
        GATHER => constant_range(&entry.view).is_some(),
        // The scene is 5 MB and hardly changes. The buffers of the others are small, so they follow every frame.
        INJECT => own || number < HIT_FRAMES,
        _ if PROBES.contains(&program) => constant_range(&entry.view).is_some() || own && number < FIRST_FRAMES,
        _ => entry.kind != "srv",
    }
}

pub(crate) fn watched(program: u64) -> bool {
    position(program).is_some()
}

pub(super) fn start(into: &Path, press: Press) {
    *INTO.lock().unwrap_or_else(|e| e.into_inner()) = into.to_owned();
    SAVED.store(0, Relaxed);
    ASKED.store(0, Relaxed);
    BYTES.store(0, Relaxed);
    *TAKEN.lock().unwrap_or_else(|e| e.into_inner()) = Taken::none(press);
    UNTIL.store(crate::queue::presented() + u64::from(press.frames()), Relaxed);
    RECORDING.store(true, Relaxed);
}

pub(super) fn stop() {
    RECORDING.store(false, Relaxed);
}

/// Files saved, and files asked for.
pub(super) fn progress() -> [u32; 2] {
    [SAVED.load(Relaxed), ASKED.load(Relaxed)]
}

/// One entry the program has bound.
pub(crate) struct Entry {
    /// `srv`, `uav` or `cbv`.
    pub kind: &'static str,
    pub register: u32,
    /// The root slot, and where in its table the entry lies.
    pub slot: u8,
    pub dwords: u32,
    pub view: View,
}

pub(super) enum Source {
    Texture { texture: ID3D12Resource, layout: u32, footprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT },
    Buffer { buffer: ID3D12Resource, offset: u64 },
    /// Already read, for constants the processor wrote.
    Bytes(Vec<u8>),
}

struct Part {
    at: u64,
    bytes: u64,
    source: Source,
}

struct Plan {
    text: String,
    parts: Vec<Part>,
    end: u64,
    /// Entries with more bytes are left out.
    most_of_an_entry: u64,
    /// Kept alive until the card has run the list.
    held: Vec<Arc<crate::resource::HostTexture>>,
}

impl Plan {
    fn new(most_of_an_entry: u64) -> Self {
        Self { text: String::new(), parts: Vec::new(), end: 0, most_of_an_entry, held: Vec::new() }
    }

    fn add(&mut self, bytes: u64, source: Source) -> u64 {
        let at = self.end;
        self.end = (at + bytes).next_multiple_of(PLACED);
        self.parts.push(Part { at, bytes, source });
        at
    }

    fn entry(&mut self, list: &HostList, entry: &Entry) {
        let Entry { kind, register, slot, dwords, view } = entry;
        let _ = write!(self.text, "{kind} {register} table {slot} {dwords} ");
        let added = if constant_range(view).is_some() { self.buffer(view) } else { self.title_texture(list, view) };
        if let Err(why) = added {
            let _ = writeln!(self.text, "missing: {why}");
        }
    }

    fn title_texture(&mut self, list: &HostList, view: &View) -> Result<(), &'static str> {
        let (title, words, unordered) = match view {
            View::Shader(resource, words) => (*resource as This, words.as_ref(), false),
            View::Unordered(resource, _, words) => (*resource as This, words.as_ref(), true),
            _ => return Err("no view of a texture"),
        };
        if part(unordered, words) == First::Other {
            return Err("a view of a smaller level or another slice");
        }
        let copy = crate::resource::host_copy_made(title).ok_or("no texture")?;
        let layout = match list.layout_behind(&copy, binding_of(title, unordered, words)) {
            Some(layout) if layout != LAYOUT_UNDEFINED => layout,
            _ => return Err("its layout is not known"),
        };
        self.texture(&copy.texture, layout, words.map_or(0, |words| words[0]))?;
        self.held.push(copy);
        Ok(())
    }

    fn texture(&mut self, texture: &ID3D12Resource, layout: u32, view_format: u32) -> Result<(), &'static str> {
        let host = crate::host::host().ok_or("no device")?;
        // SAFETY: a live texture.
        let desc = unsafe { texture.GetDesc() };
        if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || desc.SampleDesc.Count != 1 {
            return Err("not a plain 2D texture");
        }
        let (mut footprint, mut bytes) = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(), 0);
        // SAFETY: outputs for one subresource of a valid description.
        unsafe { host.device.GetCopyableFootprints(&desc, 0, 1, self.end, Some(&mut footprint), None, None, Some(&mut bytes)) };
        if bytes == 0 || bytes == u64::MAX {
            return Err("it cannot be copied");
        }
        if bytes > self.most_of_an_entry {
            return Err("a texture too large for this program");
        }
        let copied = footprint.Footprint;
        let at = self.add(bytes, Source::Texture { texture: texture.clone(), layout, footprint });
        let _ = writeln!(
            self.text, "texture at {at} bytes {bytes} size {} {} pitch {} format {} view {view_format} layout {layout}",
            copied.Width, copied.Height, copied.RowPitch, copied.Format.0,
        );
        Ok(())
    }

    fn buffer(&mut self, view: &View) -> Result<(), &'static str> {
        let (address, all) = constant_range(view).filter(|&(address, bytes)| address != 0 && bytes != 0).ok_or("an empty view")?;
        if all > self.most_of_an_entry {
            return Err("a buffer too large for this program");
        }
        let mut bytes = all.min(MOST_OF_A_BUFFER);
        let source = match on_card(view, address, bytes) {
            Some((source, left)) => {
                bytes = bytes.min(left);
                source
            }
            None => Source::Bytes(from_memory(address, bytes).ok_or("its memory cannot be read")?),
        };
        let place = if matches!(source, Source::Bytes(_)) { "memory" } else { "buffer" };
        let at = self.add(bytes, source);
        let _ = writeln!(self.text, "{place} at {at} bytes {bytes} of {all}");
        Ok(())
    }

    /// Copies everything on `list` and has it written to `file`.
    fn save(self, list: &HostList, file: PathBuf, most_of_the_press: u64) -> Result<(), &'static str> {
        let host = crate::host::host().ok_or("no device")?;
        let words = u32::try_from(self.end / 4).map_err(|_| "too much for one file")?;
        if words == 0 {
            return Err("nothing is bound");
        }
        if BYTES.fetch_add(self.end, Relaxed) + self.end > most_of_the_press {
            BYTES.fetch_sub(self.end, Relaxed);
            return Err("the recording is large enough");
        }
        let into = hit::make_buffer(
            &host.device, self.end, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST,
        )?;
        crate::barriers::flush(list);
        for part in &self.parts {
            if let Source::Texture { texture, layout, footprint } = &part.source {
                copy_texture(list, texture, *layout, &into, footprint);
            }
        }
        let buffers = self.parts.iter().filter_map(|part| match &part.source {
            Source::Buffer { buffer, offset } => Some((buffer, *offset, part)),
            _ => None,
        });
        around_buffer_reads(&list.list, buffers.clone().map(|(buffer, ..)| buffer), || {
            for (buffer, offset, part) in buffers.clone() {
                // SAFETY: both ranges lie inside their buffers, and the list keeps both.
                unsafe { list.list.CopyBufferRegion(&into, part.at, buffer, offset, part.bytes) };
                list.keep(buffer);
            }
        });
        list.mark_work();
        list.hold(Box::new(self.held));
        let read = self.parts.into_iter().filter_map(|part| match part.source {
            Source::Bytes(bytes) => Some((part.at as usize, bytes)),
            _ => None,
        });
        write_behind(WordReadback::behind(list, into, words), read.collect(), self.text, file);
        Ok(())
    }
}

/// The card's own copy of a buffer, and how much of it lies behind `address`. Constants the processor
/// wrote reach the card another way, so they are read from memory.
pub(super) fn on_card(view: &View, address: u64, bytes: u64) -> Option<(Source, u64)> {
    let copy = match view {
        View::Constant(..) => {
            let (from, to) = (address as usize, (address + bytes) as usize);
            let card_wrote = crate::regions::touches_taken(from, bytes as usize)
                || crate::host::late() && crate::host::flights_write(from, to);
            card_wrote.then(|| crate::shadow::find(address, bytes))??
        }
        view => crate::descriptor::host::try_buffer_copy(view).ok()??.0.shared(),
    };
    Some((Source::Buffer { buffer: copy.buffer.clone(), offset: copy.offset_in(address)? }, copy.left(address)))
}

pub(super) fn from_memory(address: u64, bytes: u64) -> Option<Vec<u8>> {
    if crate::regions::touches_taken(address as usize, bytes as usize) {
        return None;
    }
    let mut read = vec![0; bytes as usize];
    crate::host::read_into(address as *const u8, &mut read).then_some(read)
}

fn copy_texture(
    list: &HostList,
    texture: &ID3D12Resource,
    layout: u32,
    into: &ID3D12Resource,
    footprint: &D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
) {
    let bracket = (!holds(layout, ACCESS_COPY_SOURCE)).then(|| around(texture, [0; 6], layout, ACCESS_COPY_SOURCE));
    if let Some([enter, _]) = &bracket {
        record_textures7(&list.list7, std::slice::from_ref(enter));
    }
    // SAFETY: borrowed interfaces that live through the call.
    let borrowed = |resource: &ID3D12Resource| std::mem::ManuallyDrop::new(Some(unsafe { std::mem::transmute_copy(resource) }));
    let to = D3D12_TEXTURE_COPY_LOCATION {
        pResource: borrowed(into),
        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: *footprint },
    };
    let from = D3D12_TEXTURE_COPY_LOCATION {
        pResource: borrowed(texture),
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    // SAFETY: the footprint is the texture's own, inside the buffer.
    unsafe { list.list.CopyTextureRegion(&to, 0, 0, 0, &from, None) };
    if let Some([_, back]) = &bracket {
        record_textures7(&list.list7, std::slice::from_ref(back));
    }
}

/// Behind a dispatch of `program`, inside [`crate::rrraw::behind_program`].
pub(crate) fn save(list: &HostList, program: u64, entries: impl Iterator<Item = Entry>) {
    let frame = crate::queue::presented();
    let Some(at) = position(program) else { return };
    if frame >= UNTIL.load(Relaxed) {
        return;
    }
    let mut taken = TAKEN.lock().unwrap_or_else(|e| e.into_inner());
    let press = taken.press;
    let Some((place, number)) = taken.take(frame, at) else { return };
    drop(taken);
    if !chosen(press, program, number) {
        return;
    }
    let file = INTO.lock().unwrap_or_else(|e| e.into_inner()).join(format!("light-{program:016x}-{frame}-{place}.bin"));
    let mut plan = Plan::new(match program {
        INJECT => MOST_FOR_INJECT,
        _ if PROBES.contains(&program) => MOST_FOR_PROBES,
        _ => u64::MAX,
    });
    let most = if press == Press::Light { MOST_OF_A_LIGHT_PRESS } else { MOST_OF_A_PRESS };
    let _ = writeln!(plan.text, "program {program:016x} frame {frame} place {place}");
    // SAFETY: an open list.
    let saved = if unsafe { list.list.GetType() } == D3D12_COMMAND_LIST_TYPE_DIRECT {
        entries.filter(|entry| wanted(press, program, number, entry)).for_each(|entry| plan.entry(list, &entry));
        plan.save(list, file, most)
    } else {
        Err("the program ran on a compute list")
    };
    match saved {
        Ok(()) => {
            ASKED.fetch_add(1, Relaxed);
        }
        Err(why) => {
            tracing::warn!(why, program = format_args!("{program:016x}"), "bounced light recorder: a dispatch was not saved");
        }
    }
}

fn write_behind(saved: WordReadback, read: Vec<(usize, Vec<u8>)>, text: String, file: PathBuf) {
    super::when_done(saved, move |words| {
        let mut bytes: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        for (at, part) in read {
            bytes[at..at + part.len()].copy_from_slice(&part);
        }
        std::fs::write(file.with_extension("txt"), text)?;
        std::fs::write(&file, bytes)?;
        SAVED.fetch_add(1, Relaxed);
        Ok(())
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::barriers::{LAYOUT_SHADER_RESOURCE, LAYOUT_UNORDERED_ACCESS};
    use windows::Win32::Graphics::Dxgi::Common::*;

    fn entry(kind: &'static str, slot: u8, dwords: u32) -> Entry {
        Entry { kind, register: 0, slot, dwords, view: View::Shader(0, None) }
    }

    #[test]
    fn a_plain_recording_takes_what_it_took_before() {
        let taken = |program, entry: &Entry| chosen(Press::Reflections, program, 3) && wanted(Press::Reflections, program, 3, entry);
        let (read, written) = (entry("srv", 1, 40), entry("uav", 1, 300));
        assert!(taken(HISTORY, &read) && taken(HISTORY, &written));
        for program in OUTPUTS_OF {
            assert!(!taken(program, &read) && taken(program, &written));
        }
        assert!(PROBES.iter().all(|&program| !chosen(Press::Reflections, program, 0)));
    }

    #[test]
    fn a_light_recording_follows_the_probes_reflections_and_lamps_to_the_end() {
        let numbers = |program| (0..64).filter(|&number| chosen(Press::Light, program, number)).count();
        assert_eq!([GATHER, HISTORY, OCCLUSION, INJECT, LAMPS].map(numbers), [64, 22, 8, 5, 16]);
        assert!(chosen(Press::Light, INJECT, 3) && chosen(Press::Light, INJECT, 35) && !chosen(Press::Light, INJECT, 4));
        assert_eq!([PROBES[0], PROBES[2], PROBES[3]].map(numbers), [64; 3]);
        assert_eq!(numbers(0x191e_caed_66ee_a3b1), 0);
        let of_history = |number, slot, dwords| wanted(Press::Light, HISTORY, number, &entry("srv", slot, dwords));
        // The first one has the depth from the shared table, the later ones only the light.
        assert_eq!([0, 1, 16].map(|number| of_history(number, 0, 688)), [true, false, false]);
        assert_eq!([0, 1, 16].map(|number| of_history(number, OWN_TABLE, 16)), [true, true, false]);
        for place in LIGHT_OF_HISTORY {
            assert_eq!([0, 1, 16].map(|number| of_history(number, OWN_TABLE, place)), [true; 3]);
        }
        assert!(!of_history(1, 0, 184));
        // Behind the first frames the small buffers go on, without the pictures of the probes.
        let buffer = Entry { view: View::Constant(4096, 64), ..entry("srv", OWN_TABLE, 16) };
        let texture = entry("srv", OWN_TABLE, 48);
        let of_filter = |number, entry| wanted(Press::Light, PROBES[2], number, entry);
        assert_eq!([7, 8, 63].map(|number| of_filter(number, &buffer)), [true; 3]);
        assert_eq!([7, 8, 63].map(|number| of_filter(number, &texture)), [true, false, false]);
    }

    #[test]
    fn dispatches_are_counted_by_frame_and_by_press() {
        let mut taken = Taken::none(Press::Light);
        assert_eq!([7, 7, 7, 8].map(|frame| taken.take(frame, 1)), [Some((0, 0)), Some((1, 1)), None, Some((0, 2))]);
        assert_eq!(taken.take(8, 0), Some((0, 0)));
    }

    #[test]
    #[ignore = "requires D3D12"]
    fn an_entry_over_the_limit_is_named_and_left_out() {
        let host = crate::host::host().unwrap();
        let mut fixture = crate::rrraw::energy::tests::Fixture::on_device(host.device.clone());
        let texture = fixture.texture([64, 64], DXGI_FORMAT_R32_FLOAT, 4, &[0; 64 * 64 * 4], crate::rrraw::energy::GUIDES_READ, false);
        fixture.run();
        let mut plan = Plan::new(16383);
        assert_eq!(plan.texture(&texture, LAYOUT_SHADER_RESOURCE, 0), Err("a texture too large for this program"));
        assert_eq!((plan.parts.len(), plan.end), (0, 0));
        plan.most_of_an_entry = 16384;
        assert_eq!(plan.texture(&texture, LAYOUT_SHADER_RESOURCE, 0), Ok(()));
    }

    #[test]
    #[ignore = "requires D3D12"]
    fn the_recorded_bytes_are_the_bound_ones() {
        let host = crate::host::host().unwrap();
        let mut fixture = crate::rrraw::energy::tests::Fixture::on_device(host.device.clone());
        let size = [37u32, 11];
        let pixels = |seed: u32, step: u32| (0..size[0] * size[1] * step).map(|i| (i * 7 + seed) as u8).collect::<Vec<_>>();
        let (light, count, depth) = (pixels(3, 4), pixels(90, 1), pixels(5, 4));
        let read = crate::rrraw::energy::GUIDES_READ;
        let light_texture = fixture.texture(size, DXGI_FORMAT_R9G9B9E5_SHAREDEXP, 4, &light, read, false);
        let count_texture = fixture.texture(size, DXGI_FORMAT_R8_UINT, 1, &count, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, true);
        let depth_texture = fixture.texture(size, DXGI_FORMAT_R32_FLOAT, 4, &depth, read, false);
        fixture.run();
        let probes: Vec<u8> = (0..4096u32).map(|i| (i * 13) as u8).collect();
        let buffer = hit::make_buffer(
            &host.device, 4096, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_GENERIC_READ,
        ).unwrap();
        // SAFETY: an upload buffer of that size.
        unsafe {
            let mut to = std::ptr::null_mut();
            buffer.Map(0, None, Some(&mut to)).unwrap();
            std::ptr::copy_nonoverlapping(probes.as_ptr(), to.cast(), probes.len());
            buffer.Unmap(0, None);
        }

        let mut plan = Plan::new(u64::MAX);
        plan.texture(&light_texture, LAYOUT_SHADER_RESOURCE, 0).unwrap();
        plan.texture(&count_texture, LAYOUT_UNORDERED_ACCESS, 0).unwrap();
        plan.texture(&depth_texture, LAYOUT_SHADER_RESOURCE, 0).unwrap();
        plan.add(1000, Source::Buffer { buffer: buffer.clone(), offset: 100 });
        plan.add(5, Source::Bytes(vec![9, 8, 7, 6, 5]));
        let places: Vec<(u64, u64)> = plan.parts.iter().map(|part| (part.at, part.bytes)).collect();
        let pitches: Vec<u32> = plan.parts.iter().filter_map(|part| match &part.source {
            Source::Texture { footprint, .. } => Some(footprint.Footprint.RowPitch),
            _ => None,
        }).collect();

        let folder = std::env::temp_dir().join(format!("larp-light-record-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("one.bin");
        let list = host.new_list().unwrap();
        plan.save(&list, file.clone(), MOST_OF_A_PRESS).unwrap();
        let before = SAVED.load(Relaxed);
        list.close();
        host.wait_for_test(&[&list]);
        list.release();
        for _ in 0..500 {
            if SAVED.load(Relaxed) > before {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let saved = std::fs::read(&file).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();

        for (n, (data, texel)) in [(&light, 4), (&count, 1), (&depth, 4)].into_iter().enumerate() {
            let row = size[0] as usize * texel;
            for y in 0..size[1] as usize {
                let at = places[n].0 as usize + y * pitches[n] as usize;
                assert_eq!(saved[at..at + row], data[y * row..(y + 1) * row], "texture {n}, row {y}");
            }
        }
        assert_eq!(saved[places[3].0 as usize..][..1000], probes[100..1100]);
        assert_eq!(saved[places[4].0 as usize..][..5], [9, 8, 7, 6, 5]);
    }
}
