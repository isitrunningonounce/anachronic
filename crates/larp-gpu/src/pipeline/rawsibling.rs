//! The raw reflection sibling of a compute pipeline (port from LMB `RawSibling`).
//!
//! A program the translator has raw rewrites for gets a second pipeline state
//! built from `Shader::rr_raw_translated`, with the same root signature. The
//! stock one stays bound unless the raw token asks for the sibling.

use std::sync::OnceLock;

use larp_shader::emit::host::PipelineDesc;
use windows::Win32::Graphics::Direct3D12::*;

use super::host::Stage;
use crate::rrraw::state::{Refusal, SiblingResult, Token};

const KEEP_SLOTS: usize = 4;

struct Slot {
    key: u16,
    made: OnceLock<Option<ID3D12PipelineState>>,
    /// The sibling is a PSO of its own: its first bind is serialized apart from the stock
    /// one's, which has its own [`FirstBind`] in the host pipeline (#2624).
    first_bind: super::host::FirstBind,
}

pub(crate) struct RawSibling {
    program: u64,
    device: ID3D12Device,
    name: Box<dyn Fn(&[u8]) -> String + Send + Sync>,
    slots: [OnceLock<Slot>; KEEP_SLOTS],
    pub(crate) deferred: bool,
}

fn key_of(program: u64, keep: u16) -> u16 {
    if program == crate::rrraw::state::CULL { keep } else { 0 }
}

impl RawSibling {
    pub(crate) fn new(
        program: u64,
        stage: &Stage,
        device: &ID3D12Device,
        root: &ID3D12RootSignature,
        name: Box<dyn Fn(&[u8]) -> String + Send + Sync>,
    ) -> Self {
        let deferred = false; // VODKA GAP: LMB defers while the blob cache is read-only
        let sibling = Self { program, device: device.clone(), name, slots: Default::default(), deferred };
        sibling.make(stage, root, crate::rrraw::state::boot_keep());
        sibling
    }

    pub(crate) fn program(&self) -> u64 {
        self.program
    }

    /// The sibling state a bind with `token` should use, if one was made.
    #[inline]
    pub(crate) fn bound(&self, token: Token) -> Option<&ID3D12PipelineState> {
        self.bound_with(token).map(|(pso, _)| pso)
    }

    /// [`RawSibling::bound`], with the guard of that state's first bind.
    #[inline]
    pub(crate) fn bound_with(&self, token: Token) -> Option<(&ID3D12PipelineState, &super::host::FirstBind)> {
        if !token.raw {
            return None;
        }
        let key = key_of(self.program, token.knobs.keep);
        let slot = self.slots.iter().filter_map(OnceLock::get).find(|s| s.key == key)?;
        Some((slot.made.get()?.as_ref()?, &slot.first_bind))
    }

    pub(crate) fn make(&self, stage: &Stage, root: &ID3D12RootSignature, keep: u16) {
        let key = key_of(self.program, keep);
        let Some(slot) = self
            .slots
            .iter()
            .map(|s| s.get_or_init(|| Slot { key, made: OnceLock::new(), first_bind: Default::default() }))
            .find(|s| s.key == key)
        else {
            crate::rrraw::state::note_sibling(self.program, keep, Err(Refusal::NoSlot));
            return;
        };
        let mut published: Option<SiblingResult> = None;
        slot.made.get_or_init(|| {
            let made = sibling_pso(self.program, stage, &self.device, root, &*self.name, keep);
            published = Some(made.as_ref().map(|_| ()).map_err(|r| *r));
            made.ok()
        });
        if let Some(result) = published {
            crate::rrraw::state::note_sibling(self.program, keep, result);
        }
    }
}

/// The ABI of two translations of one program must match, as the stock root
/// signature and bind plan are reused for the sibling.
fn abi_difference(a: &larp_shader::emit::HostShader, b: &larp_shader::emit::HostShader) -> Option<&'static str> {
    type Field = (&'static str, fn(&larp_shader::emit::HostShader, &larp_shader::emit::HostShader) -> bool);
    const FIELDS: &[Field] = &[
        ("stage", |a, b| a.stage == b.stage),
        ("user_data", |a, b| a.user_data == b.user_data),
        ("root_cbvs", |a, b| a.root_cbvs == b.root_cbvs),
        ("root_srvs", |a, b| a.root_srvs == b.root_srvs),
        ("root_uavs", |a, b| a.root_uavs == b.root_uavs),
        ("samplers", |a, b| a.samplers == b.samplers),
    ];
    FIELDS.iter().find(|(_, same)| !same(a, b)).map(|(n, _)| *n)
}

/// Whether the material mask pass keeps the title's noise under raw reflections (`LARP_RR_RAW_MASK_NOISE=0`: the
/// hard cut of before). The pass takes the ray from a pixel whose roughness and view term is above a per-pixel
/// noise; the raw rewrite took it only where the term reaches 1, so worn paint and leather broke into flakes with a
/// hard edge. Darner had the same rewrite and took it out for the same reason (luoshengjin, `1a963c152`).
fn mask_noise() -> bool {
    static KEPT: OnceLock<bool> = OnceLock::new();
    *KEPT.get_or_init(|| std::env::var("LARP_RR_RAW_MASK_NOISE").as_deref() != Ok("0"))
}

fn sibling_pso(
    program: u64,
    stage: &Stage,
    device: &ID3D12Device,
    root: &ID3D12RootSignature,
    name: &dyn Fn(&[u8]) -> String,
    keep: u16,
) -> Result<ID3D12PipelineState, Refusal> {
    let hash = &stage.shader.hash;
    let stock = stage.translated();
    if stage.quad || stage.fallback || stage.lean || stock.replaced {
        return Err(Refusal::BoundOther);
    }
    let stock_code = stage.shader.dxil_bytes(false, false);
    let code: Vec<u8> = if program == crate::rrraw::state::MATERIAL && mask_noise() {
        // The title's own program, as a state of its own: the raw frame still counts its sibling.
        stock_code.as_deref().map_or_else(|| stock.host.dxil.clone(), |bytes| bytes.to_vec())
    } else {
        let other;
        let variant = if keep == crate::rrraw::state::boot_keep() {
            stage.shader.rr_raw_translated()
        } else {
            other = stage.shader.rr_raw_translated_for(keep);
            other.as_ref()
        }
        .ok_or(Refusal::NoDxil)?;
        if let Some(field) = abi_difference(&stock.host, &variant.host) {
            return Err(Refusal::Abi(field));
        }
        // VODKA keeps a translation's DXIL in a sheddable slot (`Translated::store_dxil`), not in `host`.
        let code: Vec<u8> = variant
            .dxil
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map_or_else(|| variant.host.dxil.clone(), |bytes| bytes.to_vec());
        if stock_code.as_deref().map_or(stock.host.dxil == code, |bytes| *bytes == *code) {
            return Err(Refusal::SameAsStock);
        }
        code
    };
    if code.is_empty() {
        return Err(Refusal::NoDxil);
    }
    let desc = || D3D12_COMPUTE_PIPELINE_STATE_DESC {
        // SAFETY: a borrowed pointer the description never releases.
        pRootSignature: unsafe { std::mem::transmute_copy(root) },
        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
        ..Default::default()
    };
    let pso_name = name(&code);
    let made = super::blobs::pipeline(&pso_name, "compute", |attempt| {
        // SAFETY: the description and bytecode outlive the call.
        unsafe {
            let mut d = desc();
            if let Some(c) = attempt.cached {
                d.CachedPSO = D3D12_CACHED_PIPELINE_STATE { pCachedBlob: c.as_ptr().cast(), CachedBlobSizeInBytes: c.len() };
            }
            attempt.create(PipelineDesc::Compute(device, &d))
        }
    });
    match made {
        Ok(pso) => {
            crate::host::name(&pso, || format!("{hash} rr raw {keep:03x}"));
            Ok(pso)
        }
        Err(error) => {
            tracing::warn!(%hash, keep, %error, "rr raw variant: refused, the stock program stays bound");
            Err(Refusal::PsoRefused)
        }
    }
}
