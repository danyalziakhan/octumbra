//! The corners of the triangle a ray hit, read from the ray tracing structure itself.
//! On NVIDIA most structures then need no copy of their triangles' positions (`crate::rt`).
//! A copy stays where the structure would give other bits ([`same_bits`]).
//!
//! The six programs that need the corners have a form that asks for them with NVAPI's operation 98.
//! The driver recognizes it by a UAV that is never written, at [`REGISTER`] of [`SPACE`].
//! The bottom levels are sized and built through NVAPI, with a flag that allows the read.
//!
//! Adapted from Vodka Continued #737 (Sinkleberg), after sh4rron/vcrr 72e89aa6d0 (GPL-3.0-or-later).
//! Function numbers and layouts are those of NVIDIA's `nvapi.h` (MIT).

use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};

use smallvec::SmallVec;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_R16G16_FLOAT, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R32G32B32_FLOAT, DXGI_FORMAT_UNKNOWN,
};
use windows::core::Interface;

/// Where the forms declare the UAV that marks NVAPI's operations.
pub(crate) const REGISTER: u32 = 127;
pub(crate) const SPACE: u32 = 99;

const SET_SLOT: u32 = 0x43d8_67c0;
const IS_SUPPORTED: u32 = 0x3dfa_cec8;
const PREBUILD: u32 = 0x8d02_5b77;
const BUILD: u32 = 0xe24e_ad45;

const COMMITTED_TRIANGLE_POSITIONS: u32 = 98;
/// `NVAPI_D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_ALLOW_DATA_ACCESS_EX`.
const ALLOW_DATA_ACCESS: u32 = 1 << 9;

type Inputs = D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS;
type Prebuild = D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO;
type PostBuild = D3D12_RAYTRACING_ACCELERATION_STRUCTURE_POSTBUILD_INFO_DESC;

/// `NVAPI_D3D12_RAYTRACING_GEOMETRY_DESC_EX` of triangles. The rest of its union is not used.
#[repr(C)]
struct GeometryEx {
    kind: u32,
    flags: u32,
    triangles: D3D12_RAYTRACING_GEOMETRY_TRIANGLES_DESC,
    rest: [u64; 24],
}

#[repr(C)]
struct InputsEx {
    kind: u32,
    flags: u32,
    count: u32,
    layout: u32,
    stride: u32,
    geometries: *const GeometryEx,
}

#[repr(C)]
struct BuildEx {
    dest: u64,
    inputs: InputsEx,
    source: u64,
    scratch: u64,
}

#[repr(C)]
struct PrebuildParams {
    version: u32,
    inputs: *const InputsEx,
    info: *mut Prebuild,
}

#[repr(C)]
struct BuildParams {
    version: u32,
    build: *const BuildEx,
    posts: u32,
    post: *const PostBuild,
}

const _: () = assert!(size_of::<GeometryEx>() == 248 && size_of::<InputsEx>() == 32 && size_of::<BuildEx>() == 56);

/// NVAPI's version of a parameter block: its size and the block's revision, 1 for each here.
const fn version<T>() -> u32 {
    size_of::<T>() as u32 | 1 << 16
}

struct Api {
    set_slot: unsafe extern "C" fn(*mut c_void, u32, u32) -> i32,
    prebuild: unsafe extern "C" fn(*mut c_void, *mut PrebuildParams) -> i32,
    build: unsafe extern "C" fn(*mut c_void, *const BuildParams) -> i32,
}

/// Whether hits are read from the structures. Decided once, when the card is known, so that
/// structures, programs and pool always agree. Never on in an offline translation.
pub(crate) fn on() -> bool {
    api().is_some()
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    // A program chosen before the card was known reads the copies, so then they are needed for good.
    static EARLY: AtomicBool = AtomicBool::new(false);
    let Some(device) = crate::host::made_device() else {
        EARLY.store(true, Ordering::Relaxed);
        return None;
    };
    API.get_or_init(|| {
        if !crate::vendor::nvidia() {
            return None;
        }
        let api = if EARLY.load(Ordering::Relaxed) {
            Err("a program was chosen before the card was known".to_owned())
        } else {
            load(device).and_then(|api| crate::shader_replace::corner_forms_usable().map(|()| api))
        };
        match api {
            Ok(api) => {
                tracing::info!("host ray tracing: hit triangles are read from the structures where these hold the same positions");
                Some(api)
            }
            Err(why) => {
                tracing::info!(%why, "host ray tracing: hit triangles are read from a copy of the positions");
                None
            }
        }
    })
    .as_ref()
}

fn load(device: &ID3D12Device) -> Result<Api, String> {
    let query = crate::reflex::interface()?;
    let find = |id: u32| {
        // SAFETY: NVAPI's export takes any number.
        let f = unsafe { query(id) };
        if f.is_null() { Err(format!("NVAPI has no function {id:#x}")) } else { Ok(f) }
    };
    // SAFETY: each is NVAPI's function of that number, with its signature from NVAPI's header.
    let (supported, api) = unsafe {
        (
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, u32, *mut bool) -> i32>(find(IS_SUPPORTED)?),
            Api {
                set_slot: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, u32, u32) -> i32>(find(SET_SLOT)?),
                prebuild: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, *mut PrebuildParams) -> i32>(
                    find(PREBUILD)?,
                ),
                build: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, *const BuildParams) -> i32>(find(BUILD)?),
            },
        )
    };
    let mut yes = false;
    // SAFETY: a live device and a place for the answer.
    let status = unsafe { supported(device.as_raw(), COMMITTED_TRIANGLE_POSITIONS, &mut yes) };
    if status != 0 || !yes {
        return Err(format!("the driver cannot read a hit triangle (status {status})"));
    }
    // A driver without the flag refuses it here, before any structure is made.
    let triangle = D3D12_RAYTRACING_GEOMETRY_DESC {
        Type: D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES,
        Flags: D3D12_RAYTRACING_GEOMETRY_FLAG_NONE,
        Anonymous: D3D12_RAYTRACING_GEOMETRY_DESC_0 {
            Triangles: D3D12_RAYTRACING_GEOMETRY_TRIANGLES_DESC {
                IndexFormat: DXGI_FORMAT_UNKNOWN,
                VertexFormat: DXGI_FORMAT_R32G32B32_FLOAT,
                VertexCount: 3,
                VertexBuffer: D3D12_GPU_VIRTUAL_ADDRESS_AND_STRIDE { StartAddress: 256, StrideInBytes: 12 },
                ..Default::default()
            },
        },
    };
    let sized = api.sizes(device, D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_NONE, &[triangle])?;
    if sized.ResultDataMaxSizeInBytes == 0 {
        return Err("the driver gives no size for a readable structure".to_owned());
    }
    Ok(api)
}

/// Whether the structure holds the very positions the console's builder makes from such vertices.
/// By test on the card: floats and halves that are at most moved. The driver rounds a normalized
/// format, a scale and a rotation in another way than the console, whose way the copies follow.
pub(crate) fn same_bits(format: DXGI_FORMAT, transform: Option<&[u32; 12]>) -> bool {
    matches!(format, DXGI_FORMAT_R32G32B32_FLOAT | DXGI_FORMAT_R16G16B16A16_FLOAT | DXGI_FORMAT_R16G16_FLOAT)
        && transform.is_none_or(|t| {
            let turn = [t[0], t[1], t[2], t[4], t[5], t[6], t[8], t[9], t[10]].map(f32::from_bits);
            turn == [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
        })
}

type Geometries = SmallVec<[GeometryEx; 4]>;

fn geometries_ex(geometries: &[D3D12_RAYTRACING_GEOMETRY_DESC]) -> Geometries {
    geometries
        .iter()
        .map(|g| GeometryEx {
            kind: g.Type.0 as u32,
            flags: g.Flags.0 as u32,
            // SAFETY: the layer describes triangles only (`crate::rt::describe`).
            triangles: unsafe { g.Anonymous.Triangles },
            rest: [0; 24],
        })
        .collect()
}

fn inputs_ex(flags: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS, geometries: &Geometries) -> InputsEx {
    InputsEx {
        kind: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL.0 as u32,
        flags: flags.0 as u32 | ALLOW_DATA_ACCESS,
        count: geometries.len() as u32,
        layout: D3D12_ELEMENTS_LAYOUT_ARRAY.0 as u32,
        stride: size_of::<GeometryEx>() as u32,
        geometries: geometries.as_ptr(),
    }
}

impl Api {
    fn sizes(
        &self,
        device: &ID3D12Device,
        flags: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS,
        geometries: &[D3D12_RAYTRACING_GEOMETRY_DESC],
    ) -> Result<Prebuild, String> {
        let geometries = geometries_ex(geometries);
        let inputs = inputs_ex(flags, &geometries);
        let mut info = Prebuild::default();
        let mut params = PrebuildParams { version: version::<PrebuildParams>(), inputs: &inputs, info: &mut info };
        // SAFETY: a live device, and parameters that live through the call.
        match unsafe { (self.prebuild)(device.as_raw(), &mut params) } {
            0 => Ok(info),
            status => Err(format!("a readable structure has no size (status {status})")),
        }
    }
}

/// The sizes of a readable bottom level. All 0 where the driver gives none: then none is built.
/// `None` where the plain call answers.
pub(crate) fn sizes(device: &ID3D12Device, inputs: &Inputs, geometries: &[D3D12_RAYTRACING_GEOMETRY_DESC]) -> Option<Prebuild> {
    let api = api().filter(|_| !geometries.is_empty())?;
    Some(api.sizes(device, inputs.Flags, geometries).unwrap_or_else(|why| {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| tracing::warn!(%why, "host ray tracing: a structure is left out"));
        Prebuild::default()
    }))
}

static ANY_REFUSED: AtomicBool = AtomicBool::new(false);
/// The geometry signatures of the builds NVAPI refused.
static REFUSED: Mutex<Vec<u64>> = Mutex::new(Vec::new());

pub(crate) fn note_refused(signature: u64) {
    let mut refused = REFUSED.lock().unwrap_or_else(|e| e.into_inner());
    if !refused.contains(&signature) {
        refused.push(signature);
    }
    ANY_REFUSED.store(true, Ordering::Release);
}

/// Whether a structure of this geometry may have been recorded empty. An update of an empty one is not valid.
pub(crate) fn refused(signature: u64) -> bool {
    ANY_REFUSED.load(Ordering::Acquire) && REFUSED.lock().unwrap_or_else(|e| e.into_inner()).contains(&signature)
}

/// Records the build of a readable bottom level. False where the plain call records it.
/// A build NVAPI refuses is recorded empty: no ray hits it, so no program reads what is not there.
///
/// # Safety
/// As `BuildRaytracingAccelerationStructure`. `geometries` are those of `desc`.
pub(crate) unsafe fn build(
    list: &ID3D12GraphicsCommandList4,
    desc: &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC,
    geometries: &[D3D12_RAYTRACING_GEOMETRY_DESC],
    signature: u64,
    post: Option<&PostBuild>,
) -> bool {
    let Some(api) = api().filter(|_| !geometries.is_empty()) else { return false };
    let geometries = geometries_ex(geometries);
    let build = BuildEx {
        dest: desc.DestAccelerationStructureData,
        inputs: inputs_ex(desc.Inputs.Flags, &geometries),
        source: desc.SourceAccelerationStructureData,
        scratch: desc.ScratchAccelerationStructureData,
    };
    let params = BuildParams {
        version: version::<BuildParams>(),
        build: &build,
        posts: u32::from(post.is_some()),
        post: post.map_or(std::ptr::null(), std::ptr::from_ref),
    };
    // SAFETY: an open list by the caller, and parameters that live through the call.
    let status = unsafe { (api.build)(list.as_raw(), &params) };
    if status != 0 {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| tracing::warn!(status, "host ray tracing: a structure could not be built and stays empty"));
        note_refused(signature);
        let empty = emptied(desc);
        // SAFETY: as the caller's. No geometry is read, and the result is smaller than the one sized.
        unsafe { list.BuildRaytracingAccelerationStructure(&empty, post.map(std::slice::from_ref)) };
    }
    true
}

/// `desc` as a full build without geometry, at the same place.
fn emptied(desc: &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC) -> D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC {
    let mut empty = *desc;
    empty.Inputs.NumDescs = 0;
    empty.Inputs.Flags.0 &= !D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PERFORM_UPDATE.0;
    empty.SourceAccelerationStructureData = 0;
    empty
}

/// Runs `make` with the marking UAV announced for the pipelines this thread creates.
pub(crate) fn with_slot<T>(make: impl FnOnce() -> windows::core::Result<T>) -> windows::core::Result<T> {
    struct Reset<'a>(&'a Api, &'a ID3D12Device);
    impl Drop for Reset<'_> {
        fn drop(&mut self) {
            // SAFETY: a live device. The largest register switches the slot off.
            unsafe { (self.0.set_slot)(self.1.as_raw(), u32::MAX, 0) };
        }
    }
    let (Some(api), Some(device)) = (api(), crate::host::made_device()) else { return make() };
    // SAFETY: a live device.
    if unsafe { (api.set_slot)(device.as_raw(), REGISTER, SPACE) } != 0 {
        return Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL));
    }
    let _reset = Reset(api, device);
    make()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_floats_that_are_at_most_moved_are_read_from_the_structure() {
        let t = |m: [f32; 12]| m.map(f32::to_bits);
        let moved = t([1.0, 0.0, -0.0, 7.5, 0.0, 1.0, 0.0, -3.0, 0.0, 0.0, 1.0, 1e6]);
        let scaled = t([1.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        let turned = t([0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        for format in [DXGI_FORMAT_R32G32B32_FLOAT, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R16G16_FLOAT] {
            assert!(same_bits(format, None) && same_bits(format, Some(&moved)));
            assert!(!same_bits(format, Some(&scaled)) && !same_bits(format, Some(&turned)));
        }
        // The normalized formats of tier 1.1.
        for format in [11, 13, 24, 28, 31, 35, 37, 49, 51] {
            assert!(!same_bits(DXGI_FORMAT(format), None), "{format}");
        }
    }

    #[test]
    fn a_refused_build_becomes_a_full_empty_one_at_the_same_place() {
        let desc = D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC {
            DestAccelerationStructureData: 0x1000,
            Inputs: Inputs {
                Type: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL,
                Flags: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_ALLOW_UPDATE
                    | D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PERFORM_UPDATE,
                NumDescs: 3,
                DescsLayout: D3D12_ELEMENTS_LAYOUT_ARRAY,
                ..Default::default()
            },
            SourceAccelerationStructureData: 0x1000,
            ScratchAccelerationStructureData: 0x2000,
        };
        let empty = emptied(&desc);
        assert_eq!((empty.Inputs.NumDescs, empty.SourceAccelerationStructureData), (0, 0));
        assert_eq!(empty.Inputs.Flags, D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_ALLOW_UPDATE);
        assert_eq!((empty.DestAccelerationStructureData, empty.ScratchAccelerationStructureData), (0x1000, 0x2000));
    }

    #[test]
    fn nvapi_gets_every_triangle_field_and_the_flags_of_the_title() {
        let mut geometry = D3D12_RAYTRACING_GEOMETRY_DESC {
            Type: D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES,
            Flags: D3D12_RAYTRACING_GEOMETRY_FLAG_OPAQUE,
            Anonymous: D3D12_RAYTRACING_GEOMETRY_DESC_0 { Triangles: Default::default() },
        };
        let words: [u32; 14] = std::array::from_fn(|i| 0x100 + i as u32);
        // SAFETY: a triangle description is 56 bytes of plain numbers after the type and the flags.
        unsafe { std::ptr::copy_nonoverlapping(words.as_ptr().cast::<u8>().add(8), (&raw mut geometry.Anonymous).cast(), 48) };
        let geometries = geometries_ex(&[geometry, geometry]);
        let inputs = inputs_ex(D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_ALLOW_COMPACTION, &geometries);
        assert_eq!((inputs.count, inputs.stride, inputs.flags), (2, 248, 0x202));
        // SAFETY: the second entry, read as its words.
        let second = unsafe { *std::ptr::from_ref(&geometries[1]).cast::<[u32; 14]>() };
        assert_eq!(second[..2], [0, 1]);
        assert_eq!(second[2..], words[2..]);
    }
}
