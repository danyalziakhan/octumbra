//! Saves what raw reflections and Ray Reconstruction get in eight frames, and the finished picture, to test with
//! real values offline. Only with `LARP_RR_RAW_RECORD=<folder>`. Each press of Scroll Lock fills a folder of its own
//! in it. [`bound`] adds what the programs for bounced light have bound.
//! With Shift it takes two frames without those, and the textures ([`textures`]).
//! [`speeds`] adds how fast the title thinks its objects move.
//! Pause follows bounced light over 64 frames, as its slow changes do not show in eight. [`trace`] adds how its
//! programs follow each other.
pub(crate) mod bound;
pub mod speeds;
mod textures;
pub(crate) mod trace;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::ID3D12Resource;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::energy::{
    ComputePass, OutputState, PACKING, ReadView, WordBuffers, WordReadback, WriteView, cached_pass, groups,
};
use crate::host::HostList;

/// Frames of a light recording that are saved with their surfaces.
const FIRST_FRAMES: u32 = 8;
/// Behind those, one frame in so many. The light of the probes repeats after 32, so this has to divide 32.
const LATER_STEP: u32 = 4;

/// What a press records.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Reflections,
    Textures,
    Light,
}

impl Press {
    fn frames(self) -> u32 {
        match self {
            Self::Reflections => 8,
            Self::Textures => 2,
            Self::Light => 64,
        }
    }

    /// What a press may write. Frames of 1472x832 take 94 MB each, and `bound` stops at a limit of its own.
    fn room(self) -> u64 {
        match self {
            Self::Reflections | Self::Light => 2200 << 20,
            Self::Textures => 600 << 20,
        }
    }

    /// Whether the frame at `place` is saved with its surfaces, and whether with the finished picture. A frame with
    /// the picture alone also gets the one that Ray Reconstruction starts from, which the surfaces contain.
    fn saves(self, place: u32) -> (bool, bool) {
        let first = place < FIRST_FRAMES;
        match self {
            Self::Light => (first, first || place.is_multiple_of(LATER_STEP)),
            _ => (true, true),
        }
    }

    /// The files of all frames, without those of [`bound`]. Raw reflections are missing where they are off, and
    /// then nothing waits for them.
    fn files(self, energy_left: u32) -> u32 {
        let of_frame = |place| match self.saves(place) {
            (true, _) => 3,
            (false, true) => 2,
            _ => 0,
        };
        let files: u32 = (0..self.frames()).map(of_frame).sum();
        let with_energy = self != Self::Light && energy_left != self.frames();
        files + if with_energy { self.frames() } else { 0 }
    }
}

const SHOWN: std::time::Duration = std::time::Duration::from_secs(4);
const LONGEST: std::time::Duration = std::time::Duration::from_secs(15);
/// A light recording starts this long after the key, so that the camera and the exposure have settled.
const SETTLE: std::time::Duration = std::time::Duration::from_secs(2);
const ENERGY_WORDS: u32 = 5;
const GUIDE_WORDS: u32 = 8;
const MOTION_WORDS: u32 = 3;
const PICTURE_WORDS: u32 = 2;
static ENERGY_LEFT: AtomicU32 = AtomicU32::new(0);
static FRAMES_LEFT: AtomicU32 = AtomicU32::new(0);
static PRESS: Mutex<(Press, PathBuf)> = Mutex::new((Press::Reflections, PathBuf::new()));
static SAVED: AtomicU32 = AtomicU32::new(0);

fn folder() -> Option<&'static Path> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let folder = PathBuf::from(std::env::var_os("LARP_RR_RAW_RECORD")?);
            if let Err(error) = std::fs::create_dir_all(&folder) {
                tracing::warn!(%error, "raw reflection recorder: the folder could not be made");
                return None;
            }
            let into = folder.clone();
            std::thread::Builder::new().name("rr-record-key".into()).spawn(move || watch_key(&into)).ok()?;
            tracing::info!("raw reflection recorder: waiting for Scroll Lock or Pause");
            let how = "Press Scroll Lock at the spot, with Shift for the textures. Pause records bounced light.";
            tell("Reflection recorder ready", how.into());
            Some(folder)
        })
        .as_deref()
}

fn tell(headline: &str, detail: String) {
    crate::overlay::show_notice(larp_overlay::Notice::Progress {
        headline: headline.into(),
        detail: Some(detail),
        done: None,
        warning: None,
    });
}

/// A new folder for one press, named by the first number that is free.
fn new_folder(folder: &Path) -> std::io::Result<(u32, PathBuf)> {
    let (number, new) = (1..).map(|n: u32| (n, folder.join(n.to_string()))).find(|(_, new)| !new.exists()).unwrap();
    std::fs::create_dir(&new)?;
    Ok((number, new))
}

/// Free bytes on the drive of `folder`, if Windows says.
fn free_bytes(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let (mut free, none) = (0, std::ptr::null_mut());
    // SAFETY: a path that ends in a zero, and one live output.
    let known = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, none, none)
    };
    (known != 0).then_some(free)
}

fn too_little_room(free: Option<u64>, needed: u64) -> Option<String> {
    let free = free.filter(|&free| free < needed)?;
    Some(format!("The drive needs {} MB free and has {} MB.", needed >> 20, free >> 20))
}

fn record_press(folder: &Path, press: Press) {
    let (frames, with_textures) = (press.frames(), press == Press::Textures);
    if let Some(why) = too_little_room(free_bytes(folder), press.room()) {
        tracing::warn!(why, "raw reflection recorder: nothing recorded");
        return tell("Nothing recorded", why);
    }
    let (number, into) = match new_folder(folder) {
        Ok(new) => new,
        Err(error) => {
            tracing::warn!(%error, "raw reflection recorder: the folder could not be made");
            return tell("Nothing recorded", "The folder could not be made.".into());
        }
    };
    if press == Press::Light {
        tell("Recording starts in 2 seconds", "Stand still.".into());
        std::thread::sleep(SETTLE);
    }
    if !with_textures {
        bound::start(&into, press);
        speeds::start();
    }
    if press == Press::Light {
        trace::start();
    }
    *PRESS.lock().unwrap_or_else(|e| e.into_inner()) = (press, into.clone());
    SAVED.store(0, Relaxed);
    ENERGY_LEFT.store(if press == Press::Light { 0 } else { frames }, Relaxed);
    FRAMES_LEFT.store(frames, Relaxed);
    let and_textures = if with_textures { " and the textures" } else { "" };
    tell("Recording reflections", format!("{frames} frames{and_textures}. Stand still."));
    let start = std::time::Instant::now();
    let light = || if with_textures { [0, 0] } else { bound::progress() };
    let waits = || {
        let [light, all] = light();
        SAVED.load(Relaxed) < press.files(ENERGY_LEFT.load(Relaxed)) || light < all
    };
    let first = crate::queue::presented();
    while (waits() || trace::on()) && start.elapsed() < LONGEST {
        trace::follow();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let shown = crate::queue::presented() - first;
    bound::stop();
    let [light, all_light] = light();
    let (saved, all) = (SAVED.load(Relaxed), press.files(ENERGY_LEFT.swap(0, Relaxed)));
    let left = FRAMES_LEFT.swap(0, Relaxed);
    let mut detail = format!("{} of {} files saved in folder {number}.", saved + light, all + all_light);
    if with_textures {
        detail += &textures::save(&into);
    } else {
        speeds::save(&into);
    }
    if let Some([with_probes, followed]) = trace::save(&into) {
        detail += &format!(" Programs of {with_probes} of {followed} frames written down.");
    }
    if left > 0 && shown > u64::from(frames) {
        let done = frames - left;
        tracing::warn!(done, frames, shown, "raw reflection recorder: frames without the world, such as in a menu");
        detail += &format!(" After frame {done} the world was not drawn, such as in a menu.");
    }
    tell(headline(saved, all), detail);
}

fn watch_key(folder: &Path) {
    std::thread::sleep(SHOWN);
    crate::overlay::hide_alert();
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_PAUSE, VK_SCROLL, VK_SHIFT};
    let mut was_down = false;
    loop {
        // SAFETY: a plain query.
        let held = |key| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
        let pause = held(VK_PAUSE);
        let down = held(VK_SCROLL) || pause;
        if down && !was_down {
            let press = if pause {
                Press::Light
            } else if held(VK_SHIFT) {
                Press::Textures
            } else {
                Press::Reflections
            };
            record_press(folder, press);
            std::thread::sleep(SHOWN);
            crate::overlay::hide_alert();
        }
        was_down = down;
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn headline(saved: u32, all: u32) -> &'static str {
    match saved {
        0 => "Nothing recorded",
        n if n < all => "Reflections recorded in part",
        _ => "Reflections recorded",
    }
}

/// One frame of a recording. The files it names carry the picture's number and the place of the frame.
pub(crate) struct Frame {
    folder: PathBuf,
    presented: u64,
    place: u32,
    surfaces: bool,
    picture: bool,
}

impl Frame {
    fn take(left: &AtomicU32) -> Option<Self> {
        folder()?;
        let left = left.try_update(Relaxed, Relaxed, |n| n.checked_sub(1)).ok()?;
        let (press, folder) = PRESS.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let place = press.frames().saturating_sub(left);
        let (surfaces, picture) = press.saves(place);
        Some(Self { folder, presented: crate::queue::presented(), place, surfaces, picture })
    }

    fn file(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}-{}-{}.bin", self.presented, self.place))
    }
}

/// The frame to save the inputs and the picture of Ray Reconstruction for, while a recording runs.
pub(crate) fn begin() -> Option<Frame> {
    Frame::take(&FRAMES_LEFT)
}

// The first row holds the settings, then follow the pixels of each row.
const ENERGY: &str = r#"
cbuffer Set : register(b0) { uint4 a; uint4 b; uint inv_rate; uint width; uint height; uint half_rays; };
Texture2D<float4> samples : register(t0);
Texture2D<uint> rays : register(t1);
Texture2D<float4> material : register(t2);
Texture2D<float4> exposure : register(t3);
ByteAddressBuffer scales_buf : register(t4);
ByteAddressBuffer frame_buf : register(t5);
RWTexture2D<uint> lit : register(u0);
RWBuffer<uint> saved : register(u1);
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    RAW_GATE
    if (all(id.xy == 0u)) {
        saved[0] = width; saved[1] = height; saved[2] = a.x; saved[3] = asuint(exposure[uint2(0, 0)].r);
        saved[4] = (a.x & 1u) != 0u ? scales_buf.Load(0u) : a.y;
        saved[5] = (a.x & 1u) != 0u ? scales_buf.Load(4u) : a.z;
        saved[6] = (a.x & 2u) != 0u ? frame_buf.Load(0x190u) : a.w;
        saved[7] = (a.x & 2u) != 0u ? frame_buf.Load(0x90u) : b.x;
        saved[8] = (a.x & 2u) != 0u ? frame_buf.Load(0x74u) : b.y;
        saved[9] = (a.x & 2u) != 0u ? frame_buf.Load(0x78u) : 0u;
        saved[10] = (a.x & 2u) != 0u ? frame_buf.Load(0x7cu) : 0u;
        saved[11] = inv_rate; saved[12] = half_rays;
    }
    if (id.x >= width || id.y >= height) return;
    uint at = ((id.y + 1u) * width + id.x) * 5u;
    uint3 c = f32tof16(samples[id.xy].rgb);
    uint4 m = uint4(round(saturate(material[id.xy]) * 255.0));
    saved[at] = c.r | (c.g << 16);
    saved[at + 1u] = c.b;
    saved[at + 2u] = rays[half_rays != 0u ? id.xy >> 1 : id.xy];
    saved[at + 3u] = m.r | (m.g << 8) | (m.b << 16) | (m.a << 24);
    saved[at + 4u] = lit[id.xy];
}
"#;

const GUIDES: &str = r#"
cbuffer Set : register(b0) { uint width; uint height; uint jitter_x; uint jitter_y; uint pre_exposure; };
Texture2D<float4> color : register(t0);
Texture2D<float4> albedo : register(t1);
Texture2D<float4> specular : register(t2);
Texture2D<float4> normals : register(t3);
Texture2D<float> hit : register(t4);
Texture2D<float> bias : register(t5);
RWBuffer<uint> saved : register(u0);
uint2 two_words(float4 v) { uint4 h = f32tof16(v); return h.xz | (h.yw << 16); }
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    RAW_GATE
    if (all(id.xy == 0u)) {
        saved[0] = width; saved[1] = height; saved[2] = jitter_x; saved[3] = jitter_y; saved[4] = pre_exposure;
    }
    if (id.x >= width || id.y >= height) return;
    uint at = ((id.y + 1u) * width + id.x) * 8u;
    uint2 c = two_words(color[id.xy]), s = two_words(specular[id.xy]), n = two_words(normals[id.xy]);
    uint4 a = uint4(round(saturate(albedo[id.xy]) * 255.0));
    saved[at] = c.x; saved[at + 1u] = c.y;
    saved[at + 2u] = s.x; saved[at + 3u] = s.y;
    saved[at + 4u] = n.x; saved[at + 5u] = n.y;
    saved[at + 6u] = a.r | (a.g << 8) | (a.b << 16);
    saved[at + 7u] = f32tof16(hit[id.xy]) | (f32tof16(bias[id.xy]) << 16);
}
"#;

// Motion as the title stores it, with its scale, and the depth. Both matrices are zero where they are not known.
const MOTION: &str = r#"
cbuffer Set : register(b0) { uint4 size; uint4 more; uint4 v0; uint4 v1; uint4 v2; uint4 v3; uint4 c0; uint4 c1; uint4 c2; uint4 c3; };
Texture2D<float2> motion : register(t0);
Texture2D<float> depth : register(t1);
RWBuffer<uint> saved : register(u0);
void four(uint at, uint4 v) { saved[at] = v.x; saved[at + 1u] = v.y; saved[at + 2u] = v.z; saved[at + 3u] = v.w; }
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    RAW_GATE
    if (all(id.xy == 0u)) {
        four(0u, size); four(4u, more);
        four(8u, v0); four(12u, v1); four(16u, v2); four(20u, v3);
        four(24u, c0); four(28u, c1); four(32u, c2); four(36u, c3);
    }
    if (id.x >= size.x || id.y >= size.y) return;
    uint at = ((id.y + 1u) * size.x + id.x) * 3u;
    uint2 m = asuint(motion[id.xy]);
    saved[at] = m.x; saved[at + 1u] = m.y;
    saved[at + 2u] = asuint(depth[id.xy]);
}
"#;

const PICTURE: &str = r#"
cbuffer Set : register(b0) { uint width; uint height; };
RWTexture2D<float4> picture : register(u0);
RWBuffer<uint> saved : register(u1);
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    RAW_GATE
    if (all(id.xy == 0u)) { saved[0] = width; saved[1] = height; }
    if (id.x >= width || id.y >= height) return;
    uint at = ((id.y + 1u) * width + id.x) * 2u;
    uint4 h = f32tof16(picture[id.xy]);
    saved[at] = h.x | (h.y << 16); saved[at + 1u] = h.z | (h.w << 16);
}
"#;

// The same layout as `PICTURE`, from a texture that is only read.
const INPUT: &str = r#"
cbuffer Set : register(b0) { uint width; uint height; };
Texture2D<float4> color : register(t0);
RWBuffer<uint> saved : register(u0);
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    RAW_GATE
    if (all(id.xy == 0u)) { saved[0] = width; saved[1] = height; }
    if (id.x >= width || id.y >= height) return;
    uint at = ((id.y + 1u) * width + id.x) * 2u;
    uint4 h = f32tof16(color[id.xy]);
    saved[at] = h.x | (h.y << 16); saved[at + 1u] = h.z | (h.w << 16);
}
"#;

fn energy_pass() -> Result<&'static ComputePass, &'static str> {
    static PASS: OnceLock<Result<ComputePass, &'static str>> = OnceLock::new();
    let root = "RootConstants(num32BitConstants=12, b0), DescriptorTable(SRV(t0, numDescriptors=6), UAV(u0, numDescriptors=2))";
    cached_pass(&PASS, root, PACKING, ENERGY)
}

fn guides_pass() -> Result<&'static ComputePass, &'static str> {
    static PASS: OnceLock<Result<ComputePass, &'static str>> = OnceLock::new();
    let root = "RootConstants(num32BitConstants=5, b0), DescriptorTable(SRV(t0, numDescriptors=6), UAV(u0))";
    cached_pass(&PASS, root, PACKING, GUIDES)
}

fn motion_pass() -> Result<&'static ComputePass, &'static str> {
    static PASS: OnceLock<Result<ComputePass, &'static str>> = OnceLock::new();
    let root = "RootConstants(num32BitConstants=40, b0), DescriptorTable(SRV(t0, numDescriptors=2), UAV(u0))";
    cached_pass(&PASS, root, PACKING, MOTION)
}

fn picture_pass() -> Result<&'static ComputePass, &'static str> {
    static PASS: OnceLock<Result<ComputePass, &'static str>> = OnceLock::new();
    let root = "RootConstants(num32BitConstants=2, b0), DescriptorTable(UAV(u0, numDescriptors=2))";
    cached_pass(&PASS, root, PACKING, PICTURE)
}

fn input_pass() -> Result<&'static ComputePass, &'static str> {
    static PASS: OnceLock<Result<ComputePass, &'static str>> = OnceLock::new();
    let root = "RootConstants(num32BitConstants=2, b0), DescriptorTable(SRV(t0), UAV(u0))";
    cached_pass(&PASS, root, PACKING, INPUT)
}

/// After the energy pass, on its list, with what it read and wrote.
pub(super) fn energy(list: &HostList, reads: &[ReadView<'_>; 6], lit: WriteView<'_>, words: &[u32; 12]) {
    let Some(frame) = Frame::take(&ENERGY_LEFT) else { return };
    let extent = [words[9], words[10]];
    save(energy_pass(), frame.file("energy"), list, extent, ENERGY_WORDS, reads, Some(lit), words);
}

/// Right before Ray Reconstruction, with the textures it is about to read.
pub(crate) fn guides(
    frame: &Frame,
    list: &HostList,
    extent: [u32; 2],
    [color, albedo, specular, normals]: [&ID3D12Resource; 4],
    [hit, bias]: [Option<&ID3D12Resource>; 2],
    jitter: [f32; 2],
    pre_exposure: f32,
) {
    if !frame.surfaces {
        if frame.picture {
            input(frame, list, extent, color);
        }
        return;
    }
    let optional = |texture: Option<_>| {
        texture.map_or_else(|| ReadView::optional_texture(None, DXGI_FORMAT_R32_FLOAT), typed_view)
    };
    let reads = [typed_view(color), typed_view(albedo), typed_view(specular), typed_view(normals), optional(hit), optional(bias)];
    let words = [extent[0], extent[1], jitter[0].to_bits(), jitter[1].to_bits(), pre_exposure.to_bits()];
    save(guides_pass(), frame.file("guides"), list, extent, GUIDE_WORDS, &reads, None, &words);
}

/// The picture that Ray Reconstruction starts from, without the surfaces.
fn input(frame: &Frame, list: &HostList, extent: [u32; 2], color: &ID3D12Resource) {
    save(input_pass(), frame.file("input"), list, extent, PICTURE_WORDS, &[typed_view(color)], None, &extent);
}

fn typed(format: DXGI_FORMAT) -> DXGI_FORMAT {
    match format {
        DXGI_FORMAT_R16G16B16A16_TYPELESS => DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R16G16_TYPELESS => DXGI_FORMAT_R16G16_FLOAT,
        DXGI_FORMAT_R32G32_TYPELESS => DXGI_FORMAT_R32G32_FLOAT,
        DXGI_FORMAT_R32_TYPELESS => DXGI_FORMAT_R32_FLOAT,
        other => other,
    }
}

fn typed_view(texture: &ID3D12Resource) -> ReadView<'_> {
    // SAFETY: a live resource.
    ReadView::texture(texture, typed(unsafe { texture.GetDesc() }.Format))
}

/// With the guides: the title's motion and depth, and the camera that Ray Reconstruction gets.
pub(crate) fn motion(
    frame: &Frame,
    list: &HostList,
    extent: [u32; 2],
    [motion, depth]: [&ID3D12Resource; 2],
    [scale, jitter]: [[f32; 2]; 2],
    reset: bool,
    camera: [Option<[[f32; 4]; 4]>; 2],
) {
    if !frame.surfaces {
        return;
    }
    let depth = match super::distance::depth_view(depth, extent) {
        Ok(depth) => depth,
        Err(why) => return tracing::warn!(why, "raw reflection recorder: no motion recorded"),
    };
    let reads = [typed_view(motion), depth];
    let mut words = [0u32; 40];
    words[..2].copy_from_slice(&extent);
    words[2..4].copy_from_slice(&scale.map(f32::to_bits));
    words[4..6].copy_from_slice(&jitter.map(f32::to_bits));
    words[6] = u32::from(reset);
    for (word, value) in words[8..].iter_mut().zip(camera.map(Option::unwrap_or_default).as_flattened().as_flattened()) {
        *word = value.to_bits();
    }
    save(motion_pass(), frame.file("motion"), list, extent, MOTION_WORDS, &reads, None, &words);
}

/// The picture Ray Reconstruction just wrote, before sharpening. It is still in its unordered access state.
pub(crate) fn picture(frame: &Frame, list: &HostList, extent: [u32; 2], picture: &ID3D12Resource) {
    if !frame.picture {
        return;
    }
    // SAFETY: a live resource.
    let written = WriteView::of_any_format(picture, typed(unsafe { picture.GetDesc() }.Format));
    save(picture_pass(), frame.file("picture"), list, extent, PICTURE_WORDS, &[], Some(written), &extent);
}

fn save(
    pass: Result<&'static ComputePass, &'static str>,
    file: PathBuf,
    list: &HostList,
    extent: [u32; 2],
    pixel: u32,
    reads: &[ReadView<'_>],
    lit: Option<WriteView<'_>>,
    words: &[u32],
) {
    let saved = pass.and_then(|pass| {
        let buffers = WordBuffers::new(pass.device(), [extent[0] * pixel, extent[1] + 1])?;
        let writes: Vec<_> = lit.into_iter().chain([buffers.view()]).collect();
        pass.record(list, reads, &writes, words, groups(extent, 8), OutputState::Uav)?;
        drop(writes);
        Ok(buffers.finish(list, 0))
    });
    match saved {
        Ok(saved) => write_behind(saved, file),
        Err(why) => tracing::warn!(why, "raw reflection recorder: nothing recorded"),
    }
}

fn write_behind(saved: WordReadback, file: PathBuf) {
    when_done(saved, move |words| {
        let bytes: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        std::fs::write(&file, bytes)?;
        SAVED.fetch_add(1, Relaxed);
        tracing::info!(file = %file.display(), "raw reflection recorder: saved");
        Ok(())
    });
}

/// Hands the words to `write` on a thread of its own once the card is done.
fn when_done(saved: WordReadback, write: impl FnOnce(Vec<u32>) -> std::io::Result<()> + Send + 'static) {
    let wait = move || {
        for _ in 0..500 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            match saved.poll_words() {
                Ok(None) => {}
                Ok(Some(words)) => {
                    if let Err(error) = write(words) {
                        tracing::warn!(%error, "raw reflection recorder: the file was not written");
                    }
                    return;
                }
                Err(why) => return tracing::warn!(why, "raw reflection recorder: a frame was lost"),
            }
        }
        tracing::warn!("raw reflection recorder: the card did not finish a frame in time");
    };
    if let Err(error) = std::thread::Builder::new().name("rr-record".into()).spawn(wait) {
        tracing::warn!(%error, "raw reflection recorder: no thread to write with");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rrraw::energy::GUIDES_READ;

    #[test]
    fn each_press_gets_a_folder_of_its_own() {
        let folder = std::env::temp_dir().join(format!("larp-rr-record-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let made = [new_folder(&folder).unwrap(), new_folder(&folder).unwrap()];
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(made, [(1, folder.join("1")), (2, folder.join("2"))]);
    }

    #[test]
    fn frames_with_the_same_picture_number_get_files_of_their_own() {
        let frame = |place| Frame { folder: PathBuf::new(), presented: 5929, place, surfaces: true, picture: true };
        assert_ne!(frame(2).file("energy"), frame(3).file("energy"));
    }

    #[test]
    fn without_raw_reflections_nothing_waits_for_their_files() {
        let of_eight = |left| Press::Reflections.files(left);
        assert_eq!([of_eight(8), of_eight(7), of_eight(0)], [24, 32, 32]);
        assert_eq!([Press::Textures.files(2), Press::Textures.files(0)], [6, 8]);
        assert_eq!(headline(24, of_eight(8)), "Reflections recorded");
    }

    #[test]
    fn a_light_recording_holds_eight_whole_frames_and_then_every_fourth_picture() {
        let saved: Vec<_> = (0..Press::Light.frames()).map(|place| Press::Light.saves(place)).collect();
        assert!(saved[..8].iter().all(|&saves| saves == (true, true)));
        let later: Vec<_> = (8..64).filter(|&place| saved[place].1).collect();
        assert_eq!(later, (8..64).step_by(4).collect::<Vec<_>>());
        assert!(saved[8..].iter().all(|&(surfaces, _)| !surfaces));
        // Guides, motion and picture of the first ones, then the picture before and after Ray Reconstruction.
        assert_eq!(Press::Light.files(0), 3 * 8 + 2 * 14);
        assert_eq!(32 % LATER_STEP, 0);
    }

    #[test]
    fn a_full_drive_is_refused_with_both_figures() {
        let why = too_little_room(Some(500 << 20), Press::Textures.room()).unwrap();
        assert_eq!(why, "The drive needs 600 MB free and has 500 MB.");
        let room = Press::Light.room();
        assert_eq!(too_little_room(Some(room), room), None);
        assert_eq!(too_little_room(None, room), None);
        assert!(free_bytes(&std::env::temp_dir()).is_some_and(|free| free > 0));
        assert_eq!(free_bytes(Path::new("no-such-folder/at-all")), None);
    }

    #[test]
    #[ignore = "requires D3D12"]
    fn the_recorded_motion_and_picture_are_the_textures() {
        let host = crate::host::host().unwrap();
        let mut fixture = crate::rrraw::energy::tests::Fixture::on_device(host.device.clone());
        let extent = [20u32, 9];
        let pixels = extent[0] * extent[1];
        let floats = |from: f32, step: usize| (0..pixels as usize * step).flat_map(|i| (from + i as f32).to_le_bytes()).collect::<Vec<_>>();
        let motion = fixture.texture(extent, DXGI_FORMAT_R32G32_FLOAT, 8, &floats(-7.0, 2), GUIDES_READ, false);
        let depth = fixture.texture(extent, DXGI_FORMAT_R32_FLOAT, 4, &floats(1000.0, 1), GUIDES_READ, false);
        let halves: Vec<u8> = (0..pixels * 4).flat_map(|i| (0x3c00 + i as u16).to_le_bytes()).collect();
        let shown = fixture.texture(
            extent, DXGI_FORMAT_R16G16B16A16_FLOAT, 8, &halves,
            windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_UNORDERED_ACCESS, true,
        );
        let before = fixture.texture(extent, DXGI_FORMAT_R16G16B16A16_FLOAT, 8, &halves, GUIDES_READ, false);
        fixture.run();
        let folder = std::env::temp_dir().join(format!("larp-rr-record-card-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let frame = Frame { folder: folder.clone(), presented: 1, place: 0, surfaces: true, picture: true };
        let matrix = |from: f32| std::array::from_fn(|r| std::array::from_fn(|c| from + (r * 4 + c) as f32));
        let list = host.new_list().unwrap();
        super::motion(&frame, &list, extent, [&motion, &depth], [[2.0, 3.0], [0.25, -0.25]], true, [Some(matrix(100.0)), Some(matrix(200.0))]);
        super::picture(&frame, &list, extent, &shown);
        super::input(&frame, &list, extent, &before);
        list.close();
        host.wait_for_test(&[&list]);
        list.release();
        let words = |name: &str| {
            let file = frame.file(name);
            for _ in 0..500 {
                if std::fs::metadata(&file).is_ok_and(|m| m.len() > 0) {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    return std::fs::read(&file).unwrap().chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect::<Vec<_>>();
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            panic!("{name} was not written");
        };
        let (motion, picture) = (words("motion"), words("picture"));
        assert_eq!(words("input"), picture);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(motion.len() as u32, (pixels + extent[0]) * MOTION_WORDS);
        assert_eq!(motion[..2], extent);
        assert_eq!(motion[2..8], [2.0f32.to_bits(), 3.0f32.to_bits(), 0.25f32.to_bits(), (-0.25f32).to_bits(), 1, 0]);
        for (i, word) in motion[8..40].iter().enumerate() {
            assert_eq!(f32::from_bits(*word), if i < 16 { 100.0 + i as f32 } else { 184.0 + i as f32 });
        }
        for (i, pixel) in motion[(extent[0] * MOTION_WORDS) as usize..].chunks_exact(3).enumerate() {
            assert_eq!([0, 1, 2].map(|k| f32::from_bits(pixel[k])), [-7.0 + 2.0 * i as f32, -6.0 + 2.0 * i as f32, 1000.0 + i as f32]);
        }
        assert_eq!(picture.len() as u32, (pixels + extent[0]) * PICTURE_WORDS);
        assert_eq!(picture[..2], extent);
        for (i, word) in picture[(extent[0] * PICTURE_WORDS) as usize..].iter().enumerate() {
            let low = 0x3c00 + 2 * i as u32;
            assert_eq!(*word, low | (low + 1) << 16);
        }
    }

    #[test]
    #[ignore = "requires D3D12"]
    fn the_recorded_guides_are_the_textures() {
        let host = crate::host::host().unwrap();
        let mut fixture = crate::rrraw::energy::tests::Fixture::on_device(host.device.clone());
        let extent = [20u32, 9];
        let mut texture = |format, texel: &[u8]| {
            let data = texel.repeat((extent[0] * extent[1]) as usize);
            fixture.texture(extent, format, texel.len(), &data, GUIDES_READ, false)
        };
        let halves = |v: [u16; 4]| v.into_iter().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        let four = DXGI_FORMAT_R16G16B16A16_FLOAT;
        let color = texture(four, &halves([0x3c00, 0x4000, 0x4200, 0x3c00]));
        let specular = texture(four, &halves([0x3400, 0x3800, 0x3a00, 0x3c00]));
        let normals = texture(four, &halves([0, 0xbc00, 0, 0x3800]));
        let albedo = texture(DXGI_FORMAT_R8G8B8A8_UNORM, &[1, 2, 3, 255]);
        let hit = texture(DXGI_FORMAT_R32_FLOAT, &2f32.to_le_bytes());
        fixture.run();
        let list = host.new_list().unwrap();
        let view = |t, format| ReadView::texture(t, format);
        let reads = [
            view(&color, four), view(&albedo, DXGI_FORMAT_R8G8B8A8_UNORM), view(&specular, four), view(&normals, four),
            view(&hit, DXGI_FORMAT_R32_FLOAT), ReadView::optional_texture(None, DXGI_FORMAT_R32_FLOAT),
        ];
        let pass = guides_pass().unwrap();
        let buffers = WordBuffers::new(pass.device(), [extent[0] * GUIDE_WORDS, extent[1] + 1]).unwrap();
        pass.record(&list, &reads, &[buffers.view()], &[extent[0], extent[1], 7, 8, 9], groups(extent, 8), OutputState::Uav).unwrap();
        let readback = buffers.finish(&list, 0);
        list.close();
        host.wait_for_test(&[&list]);
        list.release();
        let words = readback.words().unwrap();
        assert_eq!(words.len(), (extent[0] * GUIDE_WORDS * (extent[1] + 1)) as usize);
        assert_eq!(words[..5], [20, 9, 7, 8, 9]);
        for pixel in words[(extent[0] * GUIDE_WORDS) as usize..].chunks_exact(8) {
            assert_eq!(pixel, [0x4000_3c00, 0x3c00_4200, 0x3800_3400, 0x3c00_3a00, 0xbc00_0000, 0x3800_0000, 0x0003_0201, 0x4000]);
        }
    }
}
