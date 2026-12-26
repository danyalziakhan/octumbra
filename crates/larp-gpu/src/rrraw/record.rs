//! Saves what raw reflections and Ray Reconstruction get in eight frames, to test with real values
//! offline. Only with `LARP_RR_RAW_RECORD=<folder>`, at each press of Scroll Lock or Pause.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::ID3D12Resource;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::energy::{
    ComputePass, OutputState, PACKING, ReadView, WordBuffers, WordReadback, WriteView, cached_pass, groups,
};
use crate::host::HostList;

const FRAMES: u32 = 8;
const ENERGY_WORDS: u32 = 5;
const GUIDE_WORDS: u32 = 8;
static ENERGY_LEFT: AtomicU32 = AtomicU32::new(0);
static GUIDES_LEFT: AtomicU32 = AtomicU32::new(0);

fn folder() -> Option<&'static Path> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let folder = PathBuf::from(std::env::var_os("LARP_RR_RAW_RECORD")?);
            if let Err(error) = std::fs::create_dir_all(&folder) {
                tracing::warn!(%error, "raw reflection recorder: the folder could not be made");
                return None;
            }
            std::thread::Builder::new().name("rr-record-key".into()).spawn(watch_key).ok()?;
            tracing::info!("raw reflection recorder: waiting for Scroll Lock or Pause");
            Some(folder)
        })
        .as_deref()
}

fn watch_key() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_PAUSE, VK_SCROLL};
    let mut was_down = false;
    loop {
        // SAFETY: plain queries.
        let down = [VK_SCROLL, VK_PAUSE].into_iter().any(|key| unsafe { GetAsyncKeyState(i32::from(key)) } < 0);
        if down && !was_down {
            ENERGY_LEFT.store(FRAMES, Relaxed);
            GUIDES_LEFT.store(FRAMES, Relaxed);
        }
        was_down = down;
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn take(left: &AtomicU32) -> Option<&'static Path> {
    let folder = folder()?;
    left.try_update(Relaxed, Relaxed, |n| n.checked_sub(1)).ok()?;
    Some(folder)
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

/// After the energy pass, on its list, with what it read and wrote.
pub(super) fn energy(list: &HostList, reads: &[ReadView<'_>; 6], lit: WriteView<'_>, words: &[u32; 12]) {
    let Some(folder) = take(&ENERGY_LEFT) else { return };
    let extent = [words[9], words[10]];
    save(energy_pass(), folder, "energy", list, extent, ENERGY_WORDS, reads, Some(lit), words);
}

/// Right before Ray Reconstruction, with the textures it is about to read.
pub(crate) fn guides(
    list: &HostList,
    extent: [u32; 2],
    [color, albedo, specular, normals]: [&ID3D12Resource; 4],
    [hit, bias]: [Option<&ID3D12Resource>; 2],
    jitter: [f32; 2],
    pre_exposure: f32,
) {
    let Some(folder) = take(&GUIDES_LEFT) else { return };
    // SAFETY: live resources.
    let format = |texture: &ID3D12Resource| match unsafe { texture.GetDesc() }.Format {
        DXGI_FORMAT_R16G16B16A16_TYPELESS => DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R32_TYPELESS => DXGI_FORMAT_R32_FLOAT,
        other => other,
    };
    let view = |texture| ReadView::texture(texture, format(texture));
    let optional = |texture: Option<_>| {
        texture.map_or_else(|| ReadView::optional_texture(None, DXGI_FORMAT_R32_FLOAT), view)
    };
    let reads = [view(color), view(albedo), view(specular), view(normals), optional(hit), optional(bias)];
    let words = [extent[0], extent[1], jitter[0].to_bits(), jitter[1].to_bits(), pre_exposure.to_bits()];
    save(guides_pass(), folder, "guides", list, extent, GUIDE_WORDS, &reads, None, &words);
}

fn save(
    pass: Result<&'static ComputePass, &'static str>,
    folder: &Path,
    name: &str,
    list: &HostList,
    extent: [u32; 2],
    pixel: u32,
    reads: &[ReadView<'_>],
    lit: Option<WriteView<'_>>,
    words: &[u32],
) {
    let file = folder.join(format!("{name}-{}.bin", crate::queue::presented()));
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
    let write = move || {
        for _ in 0..500 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            match saved.poll_words() {
                Ok(None) => {}
                Ok(Some(words)) => {
                    let bytes: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
                    match std::fs::write(&file, bytes) {
                        Ok(()) => tracing::info!(file = %file.display(), "raw reflection recorder: saved"),
                        Err(error) => tracing::warn!(%error, "raw reflection recorder: the file was not written"),
                    }
                    return;
                }
                Err(why) => return tracing::warn!(why, "raw reflection recorder: a frame was lost"),
            }
        }
        tracing::warn!("raw reflection recorder: the card did not finish a frame in time");
    };
    if let Err(error) = std::thread::Builder::new().name("rr-record".into()).spawn(write) {
        tracing::warn!(%error, "raw reflection recorder: no thread to write with");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rrraw::energy::GUIDES_READ;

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
