//! Forms of programs behind a live setting: `fog_smoothing`, `rt_local_shadows_smoothing`, `directional_shadows_smoothing` and
//! `rt_directional_shadows_outlines`. The tracers of lamp shadows have one under Ray Reconstruction. Each is a second pipeline beside the usual one, so a switch works while the title runs.

use std::sync::atomic::{AtomicBool, Ordering};

use larp_shader::emit::HostShader;
use windows::Win32::Graphics::Direct3D12::*;

use crate::pipeline::host::Stage;

/// Puts the half-size fog on the picture (`CS_ApplyCombinedDeferred`). Its form takes the average of the title's random reads.
const FOG: &str = "577248728544d74b";
static FOG_FORM: &[u8] = include_bytes!("../../../shaders/forms/577248728544d74b.fog.compute.dxil");

/// Filters ray-traced lamp shadows. Its form takes more samples.
const LAMPS: &str = "b1eb5db361c10621";

/// Reads the shadow maps of the sun. Its form reads in opposite pairs.
const SUN: &str = "191ecaed66eea3b1";

/// Trace the sun's shadows near and far. Their forms read the texture of leaves and fences.
const SUN_TRACERS: [&str; 5] =
    ["1250dc0656b3c091", "fb515ca95d694c18", "ffd9788ba9fec033", "693d1d787d4a22eb", "7ec122fc9eedf367"];

/// Where the fog form finds its views: register, root parameter, entry and shape or size.
const CBVS: [(u8, u8, u32); 2] = [(128, 0, 101), (129, 1, 7)];
const SRVS: [(u8, u8, u32); 4] = [(128, 1, 0), (129, 0, 6), (130, 0, 8), (131, 0, 9)];
const TABLE_SRVS: [(u8, u8, u32, u8); 12] = [
    (0, 0, 1, 11), (1, 0, 16, 11), (2, 1, 3, 2), (3, 1, 2, 2), (4, 1, 4, 2), (5, 0, 75, 7),
    (6, 0, 38, 4), (7, 0, 69, 2), (8, 0, 78, 4), (9, 0, 71, 0x82), (10, 1, 1, 2), (11, 1, 5, 2),
];
const TABLE_UAVS: [(u8, u8, u32, u8); 1] = [(0, 1, 6, 2)];

/// Trace lamp shadows. Their forms change the noise in every frame, which only Ray Reconstruction evens out.
const TRACERS: [&str; 5] =
    ["96ccb14ef981fd85", "0e64f14fae060d04", "002e93a6cc2aa355", "07c93bfb77fecebb", "dbdbf36298727135"];

/// What the settings ask for. Counts from the next time the program is bound.
pub static FOG_ON: AtomicBool = AtomicBool::new(true);
pub static LAMPS_ON: AtomicBool = AtomicBool::new(true);
pub static SUN_ON: AtomicBool = AtomicBool::new(true);
pub static LEAVES_ON: AtomicBool = AtomicBool::new(true);

/// The form of a pipeline, and what turns it on.
pub(crate) struct Smooth {
    pub(crate) pso: ID3D12PipelineState,
    setting: &'static AtomicBool,
}

impl Smooth {
    #[inline]
    pub(crate) fn on(&self) -> bool {
        self.setting.load(Ordering::Relaxed)
    }

    /// The form of the program `stage` runs, if it has one and runs as the form expects.
    pub(crate) fn of(stage: &Stage, root: &ID3D12RootSignature) -> Option<Self> {
        let hash = stage.shader.hash.as_str();
        let setting = match hash {
            FOG => &FOG_ON,
            LAMPS => &LAMPS_ON,
            SUN => &SUN_ON,
            _ if SUN_TRACERS.contains(&hash) => &LEAVES_ON,
            _ if TRACERS.contains(&hash) => &crate::rr::CLEANS,
            _ => return None,
        };
        let usual = !(stage.quad || stage.fallback || stage.lean);
        let Some(code) = usual.then(|| code(stage, hash)).flatten() else {
            tracing::warn!(hash, "smoothing: not available, the program is not the one its form stands for");
            return None;
        };
        let pso = pipeline(hash, code, root)?;
        tracing::info!(hash, on = setting.load(Ordering::Relaxed), "smoothing: ready");
        Some(Self { pso, setting })
    }
}

fn code(stage: &Stage, hash: &str) -> Option<&'static [u8]> {
    if hash != FOG {
        let code = stage.shader.dxil_bytes_for(false, false, false)?;
        let form = match hash {
            LAMPS => crate::shader_replace::smooth_lamps,
            SUN => crate::shader_replace::smooth_sun,
            _ if SUN_TRACERS.contains(&hash) => crate::shader_replace::sun_leaves,
            _ => crate::shader_replace::moving_noise,
        };
        return form(&code);
    }
    let translated = stage.translated();
    (!translated.replaced && fits(&translated.host)).then_some(FOG_FORM)
}

fn pipeline(hash: &str, code: &'static [u8], root: &ID3D12RootSignature) -> Option<ID3D12PipelineState> {
    let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
        // SAFETY: a borrowed pointer the description never releases.
        pRootSignature: unsafe { std::mem::transmute_copy(root) },
        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
        ..Default::default()
    };
    // SAFETY: the code and the root signature outlive the call.
    let pso = unsafe { crate::host::host()?.device.CreateComputePipelineState::<ID3D12PipelineState>(&desc) }
        .inspect_err(|error| tracing::warn!(hash, %error, "smoothing: not available, pipeline refused"))
        .ok()?;
    crate::host::name(&pso, || format!("{hash} smoothing"));
    Some(pso)
}

fn fits(host: &HostShader) -> bool {
    host.promoted_cbvs == CBVS
        && host.promoted_srvs.iter().map(|&(register, root, entry, _)| (register, root, entry)).eq(SRVS)
        && host.promoted_table_srvs == TABLE_SRVS
        && host.promoted_table_uavs == TABLE_UAVS
        && host.static_samplers.len() == 2
}
