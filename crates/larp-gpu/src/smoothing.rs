//! `fog_smoothing` and `lamp_shadow_smoothing`: forms of two programs that leave less grain.
//! Each is a second pipeline beside the usual one, so the settings work while the title runs.

use std::sync::atomic::{AtomicBool, Ordering};

use larp_shader::emit::HostShader;
use windows::Win32::Graphics::Direct3D12::*;

use crate::pipeline::host::Stage;

/// Puts the half-size fog on the picture (`CS_ApplyCombinedDeferred`). Its form takes the average of the title's random reads.
const FOG: &str = "577248728544d74b";
static FOG_FORM: &[u8] = include_bytes!("../../../shaders/forms/577248728544d74b.fog.compute.dxil");

/// Filters ray-traced lamp shadows. Its form takes more samples.
const LAMPS: &str = "b1eb5db361c10621";

/// Where the fog form finds its views: register, root parameter, entry and shape or size.
const CBVS: [(u8, u8, u32); 2] = [(128, 0, 101), (129, 1, 7)];
const SRVS: [(u8, u8, u32); 4] = [(128, 1, 0), (129, 0, 6), (130, 0, 8), (131, 0, 9)];
const TABLE_SRVS: [(u8, u8, u32, u8); 12] = [
    (0, 0, 1, 11), (1, 0, 16, 11), (2, 1, 3, 2), (3, 1, 2, 2), (4, 1, 4, 2), (5, 0, 75, 7),
    (6, 0, 38, 4), (7, 0, 69, 2), (8, 0, 78, 4), (9, 0, 71, 0x82), (10, 1, 1, 2), (11, 1, 5, 2),
];
const TABLE_UAVS: [(u8, u8, u32, u8); 1] = [(0, 1, 6, 2)];

/// What the settings ask for. Counts from the next time the program is bound.
pub static FOG_ON: AtomicBool = AtomicBool::new(true);
pub static LAMPS_ON: AtomicBool = AtomicBool::new(true);

/// The form of a pipeline, and its setting.
pub(crate) struct Smooth {
    pub(crate) pso: ID3D12PipelineState,
    setting: &'static AtomicBool,
}

impl Smooth {
    #[inline]
    pub(crate) fn on(&self) -> bool {
        self.setting.load(Ordering::Relaxed)
    }

    /// The form of the program `stage` runs, if it is one of the two and runs as the form expects.
    pub(crate) fn of(stage: &Stage, root: &ID3D12RootSignature) -> Option<Self> {
        let hash = stage.shader.hash.as_str();
        let setting = match hash {
            FOG => &FOG_ON,
            LAMPS => &LAMPS_ON,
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
    if hash == LAMPS {
        return crate::shader_replace::smooth_lamps(&stage.shader.dxil_bytes_for(false, false, false)?);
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
