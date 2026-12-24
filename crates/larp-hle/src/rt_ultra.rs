//! RT Ultra: sharper ray-traced reflections, full-resolution reflections and a finer global
//! illumination, by the title's own ray-tracing tables (the `rt_ultra` option).
//!
//! Ported from larp-rt-ultra v2.0.0 (sov87, GPL-3.0-or-later, `rust/rt_clarity.rs` and
//! `rt_ultra_addon.cpp`), which does the same as a ReShade add-on. Differences: the option is
//! read once, at the start, and with it off no hook is placed and nothing is written, so "off"
//! is the title as it is.
//!
//! Every address is of one build (PE time stamp 0x6AF783D4, BLAKE3 b99f876b...);
//! [`install`] compares the tables' shipped values before it writes anything.

use std::sync::atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering::*};

/// The build the addresses are of, by the start of its BLAKE3 hash.
pub const BUILD: &str = "b99f876b";
/// `sr_frame_update()`, once a frame on the render thread.
pub const FRAME_UPDATE: usize = 0x0022_AEE0;
/// `sr_init_reset(i64)`, at each frame reset.
pub const INIT_RESET: usize = 0x01EE_A9E0;
/// `SR_Destroy()`.
pub const DESTROY: usize = 0x0358_D170;

// The quality 2 row of the title's table (0x06B4D960).
const Q2_SSR_STEPS: usize = 0x06B4_D9A0;
const Q2_ATLAS: usize = 0x06B4_DA50;
/// The quality 3 row's probe atlas (natively 32). At 32 interior mirrors blow out neon pink and
/// blue (render phase 43): held at 16 unless `LARP_RT_PROBE_ATLAS_32=1`. From larp-more-better
/// 0.7.0 (`rtultra.rs` `write_q3_row`, GPL-3.0-or-later).
const Q3_ATLAS: usize = 0x06B4_DB50;

fn probe_atlas_32() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("LARP_RT_PROBE_ATLAS_32").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
    })
}
// The quality 3 row (0x06B4DA60).
const Q3_PROBE_SPACING: usize = 0x06B4_DA60;
const Q3_PROBE_MULT: usize = 0x06B4_DA64;
const Q3_PROBE_SCALE: usize = 0x06B4_DA6C;
const Q3_SR_CAPS: [usize; 3] = [0x06B4_DA8C, 0x06B4_DA90, 0x06B4_DA98];
const Q3_ROUGH: [usize; 2] = [0x06B4_DAC0, 0x06B4_DAD0];
const Q3_REMAP: [usize; 3] = [0x06B4_DAE0, 0x06B4_DAF0, 0x06B4_DB00];
// The live values the title copies the rows to.
const LIVE_ROUGH: [usize; 3] = [0x06B4_DF70, 0x06B4_DF80, 0x06B4_DF90];
const LIVE_REMAP: [usize; 3] = [0x0876_E160, 0x0876_E170, 0x0876_E180];
const GI_TIER: usize = 0x06B4_DEF4;
/// u8: 1 traces reflections at half size and scales them up, 0 at the full render size.
const SR_UPSCALE: usize = 0x06B4_DF58;
const PROBE_CLAMP: usize = 0x06B4_DC88;
const TILE_BUF: [usize; 2] = [0x0876_E640, 0x0876_E680];
const TILE_VIEW: [usize; 2] = [0x0876_E660, 0x0876_E6A0];
const SR_MIN_ALPHA: usize = 0x06B4_DF00;
const SR_TEMP_CAP: [usize; 2] = [0x06B4_DF18, 0x06B4_DF1C];
const SR_DENOISER: usize = 0x06B4_DF28;
const SR_MIN_BLEND: usize = 0x06B4_DF40;
const SR_RAMP: usize = 0x06B4_DF48;
const SR_TRACE_DIST: usize = 0x06B4_E010;
const SR_SPATIAL: usize = 0x06B4_E030;
const GI_WEIGHT: usize = 0x06B4_DC94;
const GI_SCREEN_HYST: usize = 0x06B4_DC98;
const GI_HYST: [usize; 3] = [0x06B4_DD94, 0x06B4_DD9C, 0x06B4_DE28];
const GI_ITERS: usize = 0x06B4_DE20;
const GI_BATCH: usize = 0x06B4_DE24;
/// f32 x 4, read-only data: the sun shadow cascades' depth bias multipliers.
pub const CASCADE_BIAS: usize = 0x063D_D9B0;
pub const CASCADE_BIAS_STOCK: [f32; 4] = [0.5, 1.0, 1.3, 2.0];
pub const CASCADE_BIAS_TIGHT: [f32; 4] = [0.5, 0.85, 1.0, 1.35];

/// `global_illumination_quality` in the title's settings block.
pub const GI_FIELD: usize = 0x4A8;

/// `1 / (y - x)` of these is finite; of the quality 3 row's own four ones it is not.
const SAFE_ROUGH: [f32; 4] = [1.0, 2.0, 1.0, 1.0];
const SAFE_REMAP: [f32; 4] = [0.0, 0.25, 0.0, 0.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    /// The title's reflections with a short denoiser (2 passes) at the quality chosen.
    Crisp,
    /// As [`Mode::Crisp`] without the reflection denoiser: for Ray Reconstruction.
    Raw,
    /// Quality 3 with reflections at the full render size; global illumination probes every
    /// so many pixels (32, 16 or 8).
    FullRes(u8),
}

impl Mode {
    /// Of the option's value (`larp_game::settings` `RT_ULTRA`).
    pub fn of(value: f64) -> Mode {
        match value as u8 {
            1 => Mode::Crisp,
            2 => Mode::Raw,
            3 => Mode::FullRes(32),
            4 => Mode::FullRes(16),
            5 => Mode::FullRes(8),
            _ => Mode::Off,
        }
    }

    fn from_bits(bits: u8) -> Mode {
        Mode::of(f64::from(bits))
    }

    /// Spacing, multiplier and scale of the quality 3 row's screen probes.
    fn probes(self) -> (i32, i32, f32) {
        match self {
            Mode::FullRes(16) => (16, 2, 2.0),
            Mode::FullRes(8) => (8, 1, 4.0),
            _ => (32, 4, 2.0),
        }
    }

    /// Denoiser on, its passes, its temporal cap.
    fn denoiser(self) -> (u8, i32, i32) {
        if self == Mode::Raw { (0, 0, 1) } else { (1, 2, 2) }
    }
}

/// The option as asked at the start; taken by [`install`].
static ASKED: AtomicU8 = AtomicU8::new(0);
static TIGHT_BIAS: AtomicU8 = AtomicU8::new(0);
/// The mode in force: nonzero only once every hook is placed.
static ACTIVE: AtomicU8 = AtomicU8::new(0);
static BASE: AtomicUsize = AtomicUsize::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);

pub fn ask(value: Option<f64>) {
    ASKED.store(value.unwrap_or(0.0) as u8, Relaxed);
}

pub fn ask_tight_bias(on: bool) {
    TIGHT_BIAS.store(u8::from(on), Relaxed);
}

pub fn asked() -> Mode {
    Mode::from_bits(ASKED.load(Relaxed))
}

pub fn tight_bias_asked() -> bool {
    TIGHT_BIAS.load(Relaxed) != 0
}

pub fn active() -> Mode {
    Mode::from_bits(ACTIVE.load(Acquire))
}

/// The global illumination quality the mode in force needs in the title's settings block.
pub fn gi_quality() -> Option<i32> {
    matches!(active(), Mode::FullRes(_)).then_some(3)
}

/// A line for the menu.
pub fn status() -> String {
    let mode = active();
    if mode == Mode::Off {
        return if asked() == Mode::Off { String::new() } else { "Not active in this run (starts with the next start).".into() };
    }
    let base = BASE.load(Relaxed);
    // SAFETY: the title's own mapped data ([`install`] compared the build).
    let (tier, half) = unsafe { (rd::<i32>(base + GI_TIER), rd::<u8>(base + SR_UPSCALE)) };
    format!(
        "Active: {mode:?}, lighting tier {tier}, reflections at {} size.",
        if half == 0 { "full render" } else { "half" }
    )
}

/// # Safety
/// `at` is readable memory of the title that holds a `T`.
unsafe fn rd<T: Copy>(at: usize) -> T {
    // SAFETY: the caller's.
    unsafe { (at as *const T).read_unaligned() }
}

/// # Safety
/// `at` is writable memory of the title that holds a `T`.
unsafe fn wr<T: Copy>(at: usize, v: T) {
    // SAFETY: the caller's.
    unsafe { (at as *mut T).write_unaligned(v) }
}

/// Whether the mapped image holds the values the port was written for: nothing is written
/// where it does not.
///
/// # Safety
/// `base` is the mapped title image of [`BUILD`], which has not run yet.
pub unsafe fn verify(base: usize) -> Result<(), &'static str> {
    // SAFETY: inside the image of that build (the caller).
    unsafe {
        let ints = [(Q2_SSR_STEPS, 24), (Q2_ATLAS, 16), (Q3_PROBE_SPACING, 8), (Q3_PROBE_MULT, 1), (Q3_SR_CAPS[0], 16), (Q3_SR_CAPS[1], 16), (Q3_SR_CAPS[2], 16)];
        if ints.iter().any(|&(at, v)| rd::<i32>(base + at) != v) {
            return Err("the quality tables hold other values");
        }
        if rd::<f32>(base + Q3_PROBE_SCALE) != 4.0 || rd::<f32>(base + SR_TRACE_DIST) != 75.0 {
            return Err("the quality tables hold other values");
        }
        if rd::<[f32; 4]>(base + CASCADE_BIAS) != CASCADE_BIAS_STOCK {
            return Err("the shadow cascades' bias holds other values");
        }
    }
    Ok(())
}

/// The hooks are placed: from here on the mode asked is in force.
///
/// # Safety
/// As [`verify`], which passed.
pub unsafe fn install(base: usize) {
    let mode = asked();
    BASE.store(base, Relaxed);
    // SAFETY: the caller's.
    unsafe {
        tables(base, mode);
        tune(base, mode);
        lighting(base);
    }
    larp_gpu::ask_full_res_rays(matches!(mode, Mode::FullRes(_)));
    ACTIVE.store(ASKED.load(Relaxed), Release);
}

/// The quality rows, read by the title at its reset.
///
/// # Safety
/// `base` is the title's mapped image.
unsafe fn tables(base: usize, mode: Mode) {
    let (spacing, mult, scale) = mode.probes();
    let (_, passes, cap) = mode.denoiser();
    // SAFETY: the title's writable data.
    unsafe {
        wr(base + Q2_SSR_STEPS, 32i32);
        if probe_atlas_32() {
            wr(base + Q2_ATLAS, 32i32);
        } else {
            wr(base + Q3_ATLAS, 16i32);
        }
        wr(base + Q3_PROBE_SPACING, spacing);
        wr(base + Q3_PROBE_MULT, mult);
        wr(base + Q3_PROBE_SCALE, scale);
        wr(base + Q3_SR_CAPS[0], cap);
        wr(base + Q3_SR_CAPS[1], cap);
        wr(base + Q3_SR_CAPS[2], passes);
        // The title only ever lowers it, so it would stay at the last tier's.
        wr(base + PROBE_CLAMP, if rd::<i32>(base + GI_TIER) == 3 { spacing } else { 32 });
        guard(base);
    }
}

/// The quality 3 row's divisions by zero made finite, and the reflections' size the tier's.
///
/// # Safety
/// As [`tables`].
unsafe fn guard(base: usize) {
    let flat = |v: [f32; 4]| (v[1] - v[0]).abs() < 1e-4;
    // SAFETY: the title's writable data.
    unsafe {
        for at in Q3_ROUGH {
            if flat(rd(base + at)) {
                wr(base + at, SAFE_ROUGH);
            }
        }
        for at in Q3_REMAP {
            if rd::<[f32; 4]>(base + at) != SAFE_REMAP {
                wr(base + at, SAFE_REMAP);
            }
        }
        for (set, safe) in [(LIVE_ROUGH, SAFE_ROUGH), (LIVE_REMAP, SAFE_REMAP)] {
            for at in set {
                let v: [f32; 4] = rd(base + at);
                if flat(v) && v[0] > 0.5 {
                    wr(base + at, safe);
                }
            }
        }
        // Raw reflections trace at the full render size (`crate::rrtitle` `BEER_SITES`).
        let half = u8::from(rd::<i32>(base + GI_TIER) != 3 && !crate::rrtitle::armed());
        if rd::<u8>(base + SR_UPSCALE) != half {
            wr(base + SR_UPSCALE, half);
        }
    }
}

/// The reflections' live values; the time cycle writes some of them too.
///
/// # Safety
/// As [`tables`].
unsafe fn tune(base: usize, mode: Mode) {
    // Raw reflections take the traced samples before the title's own filters, whose values are its to keep.
    if crate::rrtitle::armed() {
        return;
    }
    let (on, passes, cap) = mode.denoiser();
    let raw = mode == Mode::Raw;
    // SAFETY: the title's writable data.
    unsafe {
        wr(base + SR_MIN_ALPHA, if raw { [0.1f32, 0.2] } else { [0.05, 0.1] });
        wr(base + SR_DENOISER, on);
        wr(base + SR_SPATIAL, passes);
        wr(base + SR_TEMP_CAP[0], cap);
        wr(base + SR_TEMP_CAP[1], cap);
        wr(base + SR_MIN_BLEND, if raw { 0.30f32 } else { 0.15 });
        wr(base + SR_RAMP, if raw { 1.5f32 } else { 3.0 });
        wr(base + SR_TRACE_DIST, [112.5f32, 225.0, 112.5, 112.5]);
    }
}

/// The global illumination's live values.
///
/// # Safety
/// As [`tables`].
unsafe fn lighting(base: usize) {
    // SAFETY: the title's writable data.
    unsafe {
        wr(base + GI_WEIGHT, 5.0f32);
        wr(base + GI_SCREEN_HYST, 0.94f32);
        for (at, v) in GI_HYST.into_iter().zip([0.94f32, 0.90, 0.90]) {
            wr(base + at, v);
        }
        wr(base + GI_ITERS, 1i32);
        wr(base + GI_BATCH, 12u32);
    }
}

fn running() -> Option<(usize, Mode)> {
    let mode = active();
    (mode != Mode::Off).then(|| (BASE.load(Relaxed), mode))
}

/// Before `sr_frame_update`.
pub fn before_frame() {
    let Some((base, mode)) = running() else { return };
    // SAFETY: the installed image; the render thread, as the title's own writes.
    unsafe {
        guard(base);
        tune(base, mode);
    }
    // Said twice, so that the log shows the mode held during play.
    if matches!(FRAMES.fetch_add(1, Relaxed), 600 | 6000) {
        println!("rt ultra       {}", status());
    }
}

/// Before `sr_init_reset`: it reads the rows.
pub fn before_reset() {
    let Some((base, mode)) = running() else { return };
    // SAFETY: as [`before_frame`].
    unsafe { tables(base, mode) };
}

/// After `sr_init_reset`: it wrote the live values.
pub fn after_reset() {
    let Some((base, mode)) = running() else { return };
    // SAFETY: as [`before_frame`].
    unsafe {
        guard(base);
        tune(base, mode);
        lighting(base);
    }
}

/// Before `SR_Destroy`: at quality 3 two of its arrays name the same objects, and it would
/// free them twice.
pub fn before_destroy() {
    let Some((base, _)) = running() else { return };
    for [a, b] in [TILE_BUF, TILE_VIEW] {
        for i in 0..3 {
            let (a, b) = (base + a + i * 8, base + b + i * 8);
            // SAFETY: three pointers each, the title's writable data, on the thread that frees them.
            unsafe {
                let v: u64 = rd(a);
                if v != 0 && v == rd::<u64>(b) {
                    wr(a, 0u64);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_values_name_their_modes() {
        let modes = [Mode::Off, Mode::Crisp, Mode::Raw, Mode::FullRes(32), Mode::FullRes(16), Mode::FullRes(8)];
        for (i, mode) in modes.into_iter().enumerate() {
            assert_eq!(Mode::of(i as f64), mode);
        }
        assert_eq!(Mode::of(9.0), Mode::Off);
        assert_eq!(Mode::FullRes(8).probes(), (8, 1, 4.0));
        assert_eq!(Mode::FullRes(32).probes(), (32, 4, 2.0));
        assert_eq!(Mode::Crisp.denoiser(), (1, 2, 2));
        assert_eq!(Mode::Raw.denoiser(), (0, 0, 1));
    }

    #[test]
    fn the_safe_vectors_divide() {
        for v in [SAFE_ROUGH, SAFE_REMAP] {
            assert!((1.0 / (v[1] - v[0])).is_finite());
        }
    }

    #[test]
    fn off_changes_nothing() {
        assert_eq!(active(), Mode::Off);
        assert_eq!(gi_quality(), None);
        before_frame();
        before_reset();
        after_reset();
        before_destroy();
    }
}
