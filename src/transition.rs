//! One-shot update transition.
//!
//! Accepting an available update runs a short WGSL post-process over the
//! composed frame: one prismatic refraction wave expands from the update
//! button with an irregular lens field, front/body/wake regions, localized
//! chromatic aberration, soft bloom, perimeter light leakage and tiny origin
//! particles.
//! Shell navigation, profile switches, storefront opens, theme and appearance
//! changes apply immediately with no mask. The compositor keeps the previous
//! frame in an offscreen texture, captures the new frame from Rune's composed
//! backdrop, and reveals it spatially over [`SWAP_SECS`].
//!
//! Contract:
//! - State applies immediately; the shader only masks the frame and never blocks
//!   input, persistence or keys.
//! - The view always mounts an inert `El::effect(TRANSITION_MARK)` backdrop slot
//!   with a transparent fallback. CPU/no-GPU fallback paths therefore show the
//!   destination frame immediately (instant cut).
//! - Effective Reduce Motion (`Cx::is_reduced_motion`, user override or OS)
//!   sends idle slot data and skips the compositor blend; the update is an
//!   instant cut.
//! - Pipelines are compiled on a worker through `Frame::gpu_handle` with Rune's
//!   persistent pipeline cache while the window draws its default frames; until
//!   ready, frames use Rune's default pass and an update falls back to a cut.
//! - At rest no transition shader pass runs: the compositor only copies the
//!   composed frame for the next update (headless snapshots bypass capture).

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use rune::compose::{Compositor, DeviceKey, Frame, GpuHandle};
use rune::render::EffectPhase;
use rune::wgpu;

use crate::State;

/// Update sequence: click/restarting, blackout, glass lens sweep, settle.
pub const SWAP_SECS: f64 = 1.7;
/// How long the post-update notice remains visible.
pub const UPDATE_NOTICE_SECS: f64 = 5.0;

/// Effect-slot mark for the full-window transition mask.
pub const TRANSITION_MARK: u32 = 0x4C55_4D31;

/// Shader mode codes carried in `El::effect_data([progress, mode, seq, direction])`.
#[allow(dead_code)]
pub const MODE_DISSOLVE: f32 = 0.0;
#[allow(dead_code)]
pub const MODE_WIPE: f32 = 1.0;
#[allow(dead_code)]
pub const MODE_PARTICLE_DISSOLVE: f32 = 2.0;
#[allow(dead_code)]
pub const MODE_GLITCH: f32 = 3.0;
#[allow(dead_code)]
pub const MODE_MORPH: f32 = 4.0;
#[allow(dead_code)]
pub const MODE_COPY: f32 = 5.0;
/// Radial refraction wave expanding from the update action; used only by the update prompt.
pub const MODE_UPDATE: f32 = 6.0;

/// The only event that masks the shell is accepting an update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapKind {
    Update,
}

impl SwapKind {
    pub fn mode(self) -> f32 {
        MODE_UPDATE
    }

    pub fn direction(self) -> f32 {
        0.0
    }
}

impl State {
    /// Requests a hot-swap mask for an already-applied shell change. A second
    /// request while a transition is still running finishes the current swap
    /// immediately, matching "skipped on any input".
    pub fn begin_swap(&mut self, kind: SwapKind) {
        if self.reduce_motion {
            self.finish_swap();
            return;
        }
        if self.swap_kind.is_some() {
            self.finish_swap();
            return;
        }
        self.swap_kind = Some(kind);
        self.swap_progress = 0.0;
        self.swap_started = None;
        self.swap_seq = self.swap_seq.wrapping_add(1).max(1);
    }

    /// Drops any running transition (instant destination frame).
    pub fn finish_swap(&mut self) {
        self.swap_kind = None;
        self.swap_progress = 0.0;
        self.swap_started = None;
    }

    /// Replays the update animation without changing shell state. Used by the
    /// update prompt; the radial wave stays visible even when the old and new
    /// frames are identical.
    pub fn trigger_update(&mut self) {
        self.swap_origin = [0.13, 0.86];
        self.begin_swap(SwapKind::Update);
    }

    /// Accepts the available update: closes the update prompt, sets the lens
    /// origin at the bottom-left action and plays the restart sequence. Reduce
    /// Motion cuts to the notice without blackout or lens.
    pub fn accept_update(&mut self) {
        // Shell-hosted runtimes hand the swap to the persistent shell: it owns
        // the lens and the generation change, so no local mask plays here.
        if crate::host_mode::request_update() {
            self.update_available = false;
            self.update_apply_pending = false;
            self.finish_swap();
            return;
        }
        let applying = crate::updater::has_prepared(self);
        self.update_available = false;
        self.update_apply_pending = applying;
        self.swap_origin = [0.13, 0.86];
        if self.reduce_motion {
            self.finish_swap();
            if !applying {
                self.update_notice_pending = true;
            }
        } else {
            self.begin_swap(SwapKind::Update);
        }
    }

    /// Dismisses the update prompt without changing the shell.
    pub fn dismiss_update(&mut self) {
        self.update_available = false;
    }

    /// Whether a hot-swap mask is currently scheduled or running.
    pub fn swap_active(&self) -> bool {
        self.swap_kind.is_some()
    }

    /// Advances the transition and post-update notice from an unscaled frame
    /// clock. Returns `true` while state changed so the poll hook redraws;
    /// `wake_after` keeps the loop stepping until the update settles and the
    /// notice expires.
    /// Spawns the relaunch helper and requests quit once the update animation
    /// settles. Returns true when state changed so the caller polls again.
    fn finish_update_apply(&mut self, tx: &mut rune::Tx) -> bool {
        if !self.update_apply_pending {
            return false;
        }
        self.update_apply_pending = false;
        self.finish_swap();
        match crate::updater::launch_prepared(self) {
            Ok(()) => {
                tx.quit();
            }
            Err(message) => {
                self.updater.status = crate::updater::UpdaterStatus::Error;
                self.updater.error = Some(message.clone());
                crate::toasts::push(self, tx, message, crate::toasts::ToastKind::Error);
            }
        }
        true
    }

    pub fn advance_swap(&mut self, clock: f64, tx: &mut rune::Tx) -> bool {
        let mut changed = false;
        if self.update_apply_pending && !self.swap_active() {
            return self.finish_update_apply(tx);
        }
        if self.update_notice_pending {
            self.update_notice_pending = false;
            self.update_notice_until = Some(clock + UPDATE_NOTICE_SECS);
            tx.wake_after(Duration::from_secs_f64(UPDATE_NOTICE_SECS));
            changed = true;
        }
        if let Some(until) = self.update_notice_until {
            if clock >= until {
                self.update_notice_until = None;
                changed = true;
            } else {
                tx.wake_after(Duration::from_secs_f64((until - clock).max(0.001)));
            }
        }
        if self.reduce_motion {
            if self.swap_kind.is_some() {
                self.finish_swap();
                self.update_notice_pending = true;
                changed = true;
            }
            return changed;
        }
        let Some(_kind) = self.swap_kind else {
            return changed;
        };
        let start = match self.swap_started {
            Some(start) => start,
            None => {
                self.swap_started = Some(clock);
                self.swap_progress = 0.0;
                tx.wake_after(Duration::ZERO);
                return true;
            }
        };
        let progress = ((clock - start) / SWAP_SECS).clamp(0.0, 1.0) as f32;
        self.swap_progress = progress;
        if progress >= 1.0 {
            if self.update_apply_pending {
                return self.finish_update_apply(tx);
            }
            self.finish_swap();
            self.update_notice_until = Some(clock + UPDATE_NOTICE_SECS);
            tx.wake_after(Duration::from_secs_f64(UPDATE_NOTICE_SECS));
        } else {
            tx.wake_after(Duration::ZERO);
        }
        true
    }

    /// Payload for the full-window effect slot: `[progress, mode, seq, direction]`.
    pub fn swap_effect_data(&self) -> [f32; 4] {
        let kind = self.swap_kind.unwrap_or(SwapKind::Update);
        [
            self.swap_progress,
            kind.mode(),
            self.swap_seq as f32,
            kind.direction(),
        ]
    }
}

/// Full-window WGSL transition: samples the previous and new frames and blends
/// them with one of five modes. `mode > 4.5` is an opaque copy of `new_tex`.
const TRANSITION_WGSL: &str = r#"
struct Params {
    progress: f32,
    mode: f32,
    seed: f32,
    direction: f32,
    aspect: f32,
    origin_x: f32,
    origin_y: f32,
    _pad: f32,
};
@group(0) @binding(0) var<uniform> u: Params;
@group(0) @binding(1) var old_tex: texture_2d<f32>;
@group(0) @binding(2) var new_tex: texture_2d<f32>;
@group(0) @binding(3) var tex_samp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VOut {
    var p = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let xy = p[vi];
    let uv = vec2<f32>(xy.x * 0.5 + 0.5, 0.5 - xy.y * 0.5);
    return VOut(vec4<f32>(xy, 0.0, 1.0), uv);
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let q2 = q + dot(q, q + 45.32);
    return fract(q2.x * q2.y);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

fn wipe_dir() -> vec2<f32> {
    let d = u.direction;
    if (d < 0.5) { return vec2<f32>(1.0, 0.0); }
    if (d < 1.5) { return vec2<f32>(0.0, 1.0); }
    if (d < 2.5) { return vec2<f32>(0.7071, 0.7071); }
    return vec2<f32>(-1.0, 0.0);
}

fn hsv2rgb(c: vec3<f32>) -> vec3<f32> {
    let p = abs(fract(c.xxx + vec3<f32>(1.0, 0.6666667, 0.3333333)) * 6.0 - 3.0);
    return c.z * mix(vec3<f32>(1.0), clamp(p - 1.0, vec3<f32>(0.0), vec3<f32>(1.0)), c.y);
}

fn ease_io(x: f32) -> f32 {
    let c = clamp(x, 0.0, 1.0);
    return c * c * c * (c * (c * 6.0 - 15.0) + 10.0);
}

fn lens_rgb(c: vec2<f32>, r: vec2<f32>, b: vec2<f32>) -> vec3<f32> {
    let lo = vec2<f32>(0.0);
    let hi = vec2<f32>(1.0);
    return vec3<f32>(
        textureSample(new_tex, tex_samp, clamp(r, lo, hi)).r,
        textureSample(new_tex, tex_samp, clamp(c, lo, hi)).g,
        textureSample(new_tex, tex_samp, clamp(b, lo, hi)).b,
    );
}

@fragment
fn fs(v: VOut) -> @location(0) vec4<f32> {
    let uv = clamp(v.uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let t = clamp(u.progress, 0.0, 1.0);
    let seed = u.seed * 0.173;
    let edge = smoothstep(0.0, 0.06, t) * (1.0 - smoothstep(0.94, 1.0, t));

    if (u.mode > 5.5) {
        // Update sequence (1700 ms): click/restarting -> blackout with particles
        // -> spherical glass bubble -> lens sweep with prismatic arc -> settle.
        // The old frame is not blended after blackout; only the new frame is
        // spatially transformed through the lens, so there is no ghosting.
        let origin = vec2<f32>(u.origin_x, u.origin_y);
        let p = (uv - origin) * vec2<f32>(u.aspect, 1.0);
        let max_r = length(vec2<f32>(u.aspect, 1.0));
        let sharp = textureSample(new_tex, tex_samp, uv).rgb;

        let pre_black = 1.0 - smoothstep(0.055, 0.13, t);
        let outside_visible = smoothstep(0.412, 0.58, t);
        let form = smoothstep(0.188, 0.412, t);
        let sweep = ease_io((t - 0.412) / 0.32);
        let relax = smoothstep(0.65, 0.95, t);
        let lens_visible = smoothstep(0.185, 0.25, t);
        let strength = smoothstep(0.188, 0.28, t) * (1.0 - relax);

        let travel = clamp(sweep * 0.85 + relax * 0.35, 0.0, 1.0);
        let center_uv = mix(origin, vec2<f32>(1.08, -0.04), travel);
        let lc = (center_uv - origin) * vec2<f32>(u.aspect, 1.0);
        let radius = form * (0.22 * max_r) + sweep * (0.85 * max_r) + relax * (0.35 * max_r);
        let lp = p - lc;
        let dist = length(lp);
        let ldir = lp / max(dist, 0.0001);
        let dir_uv = vec2<f32>(ldir.x / max(u.aspect, 0.01), ldir.y);
        let edge_w = 0.030 + 0.045 * strength;
        let inside = 1.0 - smoothstep(radius - edge_w, radius + edge_w, dist);
        let q = clamp(dist / max(radius, 0.001), 0.0, 1.0);
        let curve = smoothstep(0.10, 1.0, q) * strength;

        // Irregular local warp inside the glass.
        let n1 = noise(uv * vec2<f32>(6.0 * u.aspect, 6.0) + vec2<f32>(seed, t * 2.0)) - 0.5;
        let n2 = noise(uv * vec2<f32>(12.0 * u.aspect, 12.0) + vec2<f32>(seed + 5.0, -t * 2.4)) - 0.5;
        let warp = vec2<f32>(n1, n2) * 0.022 * strength;

        let refract = (0.012 + 0.070 * curve) * strength;
        let c = uv - dir_uv * refract + warp;
        let chroma = (0.0008 + 0.0030 * curve) * strength;
        let roff = dir_uv * chroma;
        let blur = (0.004 + 0.012 * curve) * strength;
        let bx = blur * 1.35;
        let by = blur * 0.75;

        let t0 = lens_rgb(c, c + roff, c - roff);
        let c1 = c + vec2<f32>(bx, 0.0);
        let t1 = lens_rgb(c1, c1 + roff, c1 - roff);
        let c2 = c - vec2<f32>(bx, 0.0);
        let t2 = lens_rgb(c2, c2 + roff, c2 - roff);
        let c3 = c + vec2<f32>(0.0, by);
        let t3 = lens_rgb(c3, c3 + roff, c3 - roff);
        let c4 = c - vec2<f32>(0.0, by);
        let t4 = lens_rgb(c4, c4 + roff, c4 - roff);
        var lens_col = t0 * 0.36 + (t1 + t2 + t3 + t4) * 0.16;

        // Localized cinematic bloom and edge darkening inside the glass.
        let bright = max(lens_col - vec3<f32>(0.44), vec3<f32>(0.0));
        lens_col = lens_col * mix(1.0, 0.87, curve) + bright * (0.35 + 0.45 * curve);

        // Blackout canvas with soft glow near the origin.
        let dark = vec3<f32>(0.034, 0.037, 0.045)
            + vec3<f32>(0.05, 0.06, 0.08) * exp(-dot(p, p) * 5.0) * 0.5;
        let outside = mix(dark, sharp, max(pre_black, outside_visible));
        var color = mix(outside, lens_col, inside * lens_visible);

        // Bright prismatic arc on the glass edge.
        let rim_w = 0.016 + 0.026 * strength;
        let rim = exp(-((dist - radius) * (dist - radius)) / (2.0 * rim_w * rim_w));
        let ang = atan2(lp.y, lp.x);
        let hue = fract(ang / 6.2831853 + t * 0.35 + q * 0.45);
        let prism = hsv2rgb(vec3<f32>(hue, 0.58, 1.0));
        let rim_col = mix(vec3<f32>(0.88, 0.91, 0.97), prism, 0.78);
        let rim_env = lens_visible * (1.0 - smoothstep(0.92, 0.995, t));
        color += rim_col * rim * rim_env * (0.30 + 0.55 * strength);

        // Prismatic light leakage around the perimeter during sweep/relax.
        let leak_env = smoothstep(0.30, 0.48, t) * (1.0 - smoothstep(0.86, 0.99, t));
        let ax = uv.x * u.aspect;
        let l1 = exp(-dot(uv - vec2<f32>(0.90, 0.07), uv - vec2<f32>(0.90, 0.07)) * 14.0);
        let l2 = exp(-dot(vec2<f32>(ax - 0.20, uv.y - 0.92), vec2<f32>(ax - 0.20, uv.y - 0.92)) * 9.0);
        let l3 = exp(-dot(vec2<f32>(ax - 1.34, uv.y - 0.86), vec2<f32>(ax - 1.34, uv.y - 0.86)) * 12.0);
        let l4 = exp(-dot(vec2<f32>(ax - 0.75, uv.y - 0.08), vec2<f32>(ax - 0.75, uv.y - 0.08)) * 18.0);
        let leak = l1 * 0.65 + l2 * 0.50 + l3 * 0.60 + l4 * 0.30;
        let warm_mix = 0.5 + 0.5 * sin(t * 9.0 + n2 * 6.0);
        let hue_mix = 0.5 + 0.5 * sin(t * 7.0 + uv.x * 4.0);
        let leak_col = mix(
            vec3<f32>(0.24, 0.42, 1.0),
            mix(vec3<f32>(0.58, 0.30, 1.0), vec3<f32>(1.0, 0.58, 0.36), warm_mix),
            hue_mix,
        );
        color += leak_col * leak * leak_env * 0.26;

        // Prismatic color clings to the window edges while the lens settles.
        let edge_d = min(
            min(uv.x, 1.0 - uv.x) * u.aspect,
            min(uv.y, 1.0 - uv.y),
        );
        let edge_w = 0.055 + 0.055 * (1.0 - relax);
        let edge_mask = 1.0 - smoothstep(0.0, edge_w, edge_d);
        let edge_env = smoothstep(0.52, 0.72, t) * (1.0 - smoothstep(0.93, 0.995, t));
        let edge_hue = fract(
            uv.x * 1.7 + uv.y * 2.2 + t * 0.45 + 0.10 * sin(t * 8.0 + uv.y * 6.0),
        );
        let edge_prism = hsv2rgb(vec3<f32>(edge_hue, 0.55, 1.0));
        let edge_col = mix(vec3<f32>(0.88, 0.91, 0.97), edge_prism, 0.62);
        color += edge_col * edge_mask * edge_env * (0.12 + 0.06 * edge_mask);

        // Tiny particles around the origin during blackout/bubble.
        let seg = floor((ang / 6.2831853 + 0.5) * 28.0);
        let h1 = hash21(vec2<f32>(seg, 3.0) + vec2<f32>(seed, 0.0));
        let h2 = hash21(vec2<f32>(seg, 11.0) + vec2<f32>(seed, 0.0));
        let pa = (seg + 0.5) / 28.0 * 6.2831853 - 3.1415926;
        let pr = (0.018 + h1 * 0.30) * (0.45 + t * 1.25);
        let pc = vec2<f32>(cos(pa), sin(pa)) * pr;
        let pd = length(p - pc);
        let spark_dot = (1.0 - smoothstep(0.0, 0.0005 + h2 * 0.0008, pd)) * step(0.35, h2);
        let twinkle = 0.55 + 0.45 * sin(t * 32.0 + h1 * 40.0);
        let burst = smoothstep(0.03, 0.10, t) * (1.0 - smoothstep(0.55, 0.78, t));
        color += vec3<f32>(0.86, 0.90, 0.96) * spark_dot * twinkle * burst * 0.60;

        return vec4<f32>(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }
    if (u.mode > 4.5) {
        return vec4<f32>(textureSample(new_tex, tex_samp, uv).rgb, 1.0);
    }

    if (u.mode < 0.5) {
        // Dissolve: threshold noise into the destination frame.
        let n = noise(uv * vec2<f32>(18.0 * u.aspect, 18.0) + vec2<f32>(seed, seed * 1.7));
        let shaped = smoothstep(n - 0.14, n + 0.14, t);
        let m = mix(t, shaped, edge);
        let old = textureSample(old_tex, tex_samp, uv).rgb;
        let new = textureSample(new_tex, tex_samp, uv).rgb;
        return vec4<f32>(mix(old, new, m), 1.0);
    }
    if (u.mode < 1.5) {
        // Directional wipe with a soft noisy edge.
        let d = wipe_dir();
        let span = abs(d.x) * u.aspect + abs(d.y);
        let line = dot(uv * vec2<f32>(u.aspect, 1.0), d) / max(span, 0.001);
        let n = (noise(uv * vec2<f32>(12.0, 12.0) + vec2<f32>(seed, 0.0)) - 0.5) * 0.10;
        let p = line + n;
        let threshold = mix(-0.14, 1.14, t);
        let shaped = smoothstep(p - 0.07, p + 0.07, threshold);
        let m = mix(t, shaped, edge);
        let old = textureSample(old_tex, tex_samp, uv).rgb;
        let new = textureSample(new_tex, tex_samp, uv).rgb;
        var color = mix(old, new, m);
        let band = (1.0 - smoothstep(0.0, 0.06, abs(p - threshold))) * edge;
        let luma = dot(color, vec3<f32>(0.299, 0.587, 0.114));
        let ink = select(vec3<f32>(1.0), vec3<f32>(0.0), luma > 0.5);
        color = mix(color, ink, band * 0.22);
        return vec4<f32>(color, 1.0);
    }
    if (u.mode < 2.5) {
        // Particle dissolve: dissolve mask plus a small per-cell offset.
        let cell = floor(uv * vec2<f32>(64.0 * u.aspect, 64.0));
        let h = hash21(cell + vec2<f32>(seed, seed * 2.3));
        let n = noise(uv * vec2<f32>(22.0 * u.aspect, 22.0) + vec2<f32>(seed, 0.0));
        let shaped = smoothstep(n - 0.10, n + 0.10, t);
        let m = mix(t, shaped, edge);
        let off = (vec2<f32>(h, fract(h * 7.13)) - 0.5) * 0.012 * sin(t * 3.14159);
        let shifted = clamp(uv + off, vec2<f32>(0.0), vec2<f32>(1.0));
        let old = textureSample(old_tex, tex_samp, shifted).rgb;
        let new = textureSample(new_tex, tex_samp, shifted).rgb;
        return vec4<f32>(mix(old, new, m), 1.0);
    }
    if (u.mode < 3.5) {
        // Glitch: row offsets and chromatic split, suppressed outside the middle.
        let row = floor(uv.y * 42.0);
        let h = hash21(vec2<f32>(row, floor(t * 24.0) + seed));
        let gate = edge * sin(t * 3.14159);
        let off = (h - 0.5) * 0.06 * gate;
        let split = 0.008 * gate;
        let uv_o = clamp(uv + vec2<f32>(off, 0.0), vec2<f32>(0.0), vec2<f32>(1.0));
        let old = vec3<f32>(
            textureSample(old_tex, tex_samp, clamp(uv_o + vec2<f32>(split, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).r,
            textureSample(old_tex, tex_samp, uv_o).g,
            textureSample(old_tex, tex_samp, clamp(uv_o - vec2<f32>(split, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).b,
        );
        let new = vec3<f32>(
            textureSample(new_tex, tex_samp, clamp(uv_o + vec2<f32>(split, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).r,
            textureSample(new_tex, tex_samp, uv_o).g,
            textureSample(new_tex, tex_samp, clamp(uv_o - vec2<f32>(split, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).b,
        );
        return vec4<f32>(mix(old, new, t), 1.0);
    }
    // Morph: bounded UV warp, mixing in the middle.
    let warp = vec2<f32>(
        noise(uv * vec2<f32>(9.0 * u.aspect, 9.0) + vec2<f32>(seed, 0.0)),
        noise(uv * vec2<f32>(9.0 * u.aspect, 9.0) + vec2<f32>(seed + 17.0, 3.0)),
    ) - 0.5;
    let disp = warp * 0.045 * sin(t * 3.14159) * edge;
    let old = textureSample(old_tex, tex_samp, clamp(uv + disp, vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
    let new = textureSample(new_tex, tex_samp, clamp(uv - disp, vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
    return vec4<f32>(mix(old, new, t), 1.0);
}
"#;

struct BuiltPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

struct BuildMessage {
    key: DeviceKey,
    format: wgpu::TextureFormat,
    result: Result<BuiltPipeline, String>,
}

struct OffscreenPair {
    size: (u32, u32),
    format: wgpu::TextureFormat,
    tex_a: wgpu::Texture,
    tex_b: wgpu::Texture,
    /// Blend bindings: old = A, new = B.
    blend_a_to_b: wgpu::BindGroup,
    /// Blend bindings: old = B, new = A.
    blend_b_to_a: wgpu::BindGroup,
}

impl OffscreenPair {
    fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        blend_uniform: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        size: (u32, u32),
        format: wgpu::TextureFormat,
    ) -> Self {
        let (w, h) = (size.0.max(1), size.1.max(1));
        let descriptor = |label: &'static str| wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        };
        let tex_a = device.create_texture(&descriptor("lumon-swap-a"));
        let tex_b = device.create_texture(&descriptor("lumon-swap-b"));
        let view_a = tex_a.create_view(&wgpu::TextureViewDescriptor::default());
        let view_b = tex_b.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = |label: &'static str, old: &wgpu::TextureView, new: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: blend_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(old),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(new),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            })
        };
        let blend_a_to_b = bind("lumon-swap-a-to-b", &view_a, &view_b);
        let blend_b_to_a = bind("lumon-swap-b-to-a", &view_b, &view_a);
        Self {
            size: (w, h),
            format,
            tex_a,
            tex_b,
            blend_a_to_b,
            blend_b_to_a,
        }
    }
}

struct GpuResources {
    key: DeviceKey,
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    blend_uniform: wgpu::Buffer,
    _sampler: wgpu::Sampler,
    frames: Option<OffscreenPair>,
    /// Which offscreen texture holds the last captured frame.
    last_was_a: bool,
    have_prev: bool,
}

impl GpuResources {
    fn new(device: &wgpu::Device, key: DeviceKey, format: wgpu::TextureFormat, built: BuiltPipeline) -> Self {
        let blend_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lumon-swap-blend-params"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("lumon-swap-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            key,
            format,
            pipeline: built.pipeline,
            layout: built.layout,
            blend_uniform,
            _sampler: sampler,
            frames: None,
            last_was_a: false,
            have_prev: false,
        }
    }

    fn ensure_frames(&mut self, device: &wgpu::Device, size: (u32, u32), format: wgpu::TextureFormat) {
        let wanted = (size.0.max(1), size.1.max(1));
        let rebuild = match &self.frames {
            Some(frames) => frames.size != wanted || frames.format != format,
            None => true,
        };
        if rebuild {
            self.frames = Some(OffscreenPair::new(
                device,
                &self.layout,
                &self.blend_uniform,
                &self._sampler,
                wanted,
                format,
            ));
            self.have_prev = false;
        }
    }
}

enum PipelineState {
    Idle,
    Compiling {
        key: DeviceKey,
        format: wgpu::TextureFormat,
        rx: Receiver<BuildMessage>,
    },
    Failed {
        key: DeviceKey,
        format: wgpu::TextureFormat,
    },
}

/// App compositor for the hot-swap mask. Attach with `App::compositor`.
pub struct HotSwapCompositor {
    gpu: Option<GpuResources>,
    pipeline: PipelineState,
    /// Trigger sequence whose transition fell back to a cut (no mid-swap pop).
    cut_seq: Option<u32>,
    animating: bool,
    /// `--snap` runs without scripts must keep Rune's default frame byte-for-byte.
    snapshot_only: bool,
}

impl HotSwapCompositor {
    pub fn new() -> Self {
        let scripted = std::env::args().any(|arg| arg == "--script");
        let headless = rune::is_headless();
        Self {
            gpu: None,
            pipeline: PipelineState::Idle,
            cut_seq: None,
            animating: false,
            snapshot_only: headless && !scripted,
        }
    }

    fn ensure_pipeline(&mut self, f: &Frame<'_, State>) -> bool {
        let key = f.device_key();
        let format = f.format;
        if self.gpu.as_ref().is_some_and(|gpu| gpu.key == key && gpu.format == format) {
            return true;
        }
        // A device/format change invalidates the old resources.
        self.gpu = None;
        self.animating = false;

        if matches!(self.pipeline, PipelineState::Failed { key: k, format: fmt } if k == key && fmt == format) {
            return false;
        }
        if matches!(self.pipeline, PipelineState::Compiling { key: k, format: fmt, .. } if k == key && fmt == format) {
            // Poll the worker result below.
        } else if !matches!(self.pipeline, PipelineState::Compiling { .. }) {
            if let Some(gpu_handle) = f.gpu_handle() {
                let cache = f.pipeline_cache();
                let (tx, rx) = mpsc::channel();
                let handle = gpu_handle.clone();
                let _ = std::thread::Builder::new()
                    .name("lumon-hot-swap-compile".to_string())
                    .spawn(move || {
                        let result = build_pipeline(&handle, cache, format);
                        let _ = tx.send(BuildMessage { key, format, result });
                    });
                self.pipeline = PipelineState::Compiling { key, format, rx };
            } else {
                self.pipeline = PipelineState::Failed { key, format };
                return false;
            }
        }

        let result = match &self.pipeline {
            PipelineState::Compiling { key: rx_key, format: rx_format, rx } => {
                if *rx_key != key || *rx_format != format {
                    // Wrong device/format build finished; restart for this frame.
                    self.pipeline = PipelineState::Idle;
                    return self.ensure_pipeline(f);
                }
                match rx.try_recv() {
                    Ok(message) => Some(message),
                    Err(TryRecvError::Empty) => {
                        return false;
                    }
                    Err(TryRecvError::Disconnected) => {
                        self.pipeline = PipelineState::Failed { key, format };
                        return false;
                    }
                }
            }
            _ => None,
        };

        if let Some(message) = result {
            if message.key != key || message.format != format {
                self.pipeline = PipelineState::Idle;
                return self.ensure_pipeline(f);
            }
            match message.result {
                Ok(built) => {
                    self.gpu = Some(GpuResources::new(f.device, key, format, built));
                    self.pipeline = PipelineState::Idle;
                    return true;
                }
                Err(_) => {
                    self.pipeline = PipelineState::Failed { key, format };
                    return false;
                }
            }
        }
        false
    }

    fn draw_direct(&mut self, f: &mut Frame<'_, State>) {
        f.draw_ui();
        self.animating = false;
    }
}

impl Default for HotSwapCompositor {
    fn default() -> Self {
        Self::new()
    }
}

impl Compositor<State> for HotSwapCompositor {
    fn render(&mut self, f: &mut Frame<'_, State>) {
        let slot_data = f.effect_slot(TRANSITION_MARK).map(|slot| slot.data);
        let swap_origin = f.rt.state.swap_origin;
        let reduced = f.rt.core().reduced_motion();
        let active = slot_data.is_some_and(|data| data[0] >= 0.0) && !reduced;

        // Headless snapshots without a script stay on Rune's default frame so
        // static snapshot output and keys remain identical.
        if self.snapshot_only || reduced || slot_data.is_none() {
            // In normal navigation, retain only the reusable compiled pipeline.
            // The next update must capture a fresh frame, even after a resize.
            if let Some(gpu) = &mut self.gpu {
                gpu.frames = None;
                gpu.have_prev = false;
            }
            self.cut_seq = None;
            self.draw_direct(f);
            return;
        }

        if !self.ensure_pipeline(f) {
            if active && let Some(data) = slot_data {
                self.cut_seq = Some(data[2] as u32);
            }
            self.draw_direct(f);
            return;
        }

        let (width, height) = (f.size.0.max(1), f.size.1.max(1));
        let format = f.format;
        let clear = f.rt.clear_color();
        let Some(gpu) = self.gpu.as_mut() else {
            self.draw_direct(f);
            return;
        };
        gpu.ensure_frames(f.device, (width, height), format);

        let current_is_a = if gpu.have_prev { !gpu.last_was_a } else { true };
        let seq = slot_data.map(|data| data[2] as u32).unwrap_or(0);
        let blend = active && gpu.have_prev && self.cut_seq != Some(seq);
        if active && !gpu.have_prev {
            self.cut_seq = Some(seq);
        }

        let aspect = width as f32 / height as f32;
        let progress = if blend {
            slot_data.map(|data| data[0].clamp(0.0, 1.0)).unwrap_or(0.0)
        } else {
            1.0
        };
        if blend && let Some(data) = slot_data {
            let params = [
                progress,
                data[1],
                data[2],
                data[3],
                aspect,
                swap_origin[0],
                swap_origin[1],
                0.0,
            ];
            write_uniform(f.queue, &gpu.blend_uniform, &params);
        }

        let mut captured = false;
        {
            let GpuResources {
                pipeline,
                frames: Some(frames),
                ..
            } = &*gpu
            else {
                self.draw_direct(f);
                return;
            };
            let target_is_a = current_is_a;
            let blend_now = blend;
            let mut hook = |phase: EffectPhase<'_, '_>, site: &rune::render::EffectSite<'_>| {
                match phase {
                    EffectPhase::Backdrop(encoder) => {
                        let Some(backdrop) = site.backdrop else {
                            return;
                        };
                        let current_tex = if target_is_a { &frames.tex_a } else { &frames.tex_b };
                        let copy_w = width.min(site.size[0]).max(1);
                        let copy_h = height.min(site.size[1]).max(1);
                        encoder.copy_texture_to_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: backdrop.texture(),
                                mip_level: 0,
                                origin: wgpu::Origin3d { x: 0, y: 0, z: 0 },
                                aspect: wgpu::TextureAspect::All,
                            },
                            wgpu::TexelCopyTextureInfo {
                                texture: current_tex,
                                mip_level: 0,
                                origin: wgpu::Origin3d { x: 0, y: 0, z: 0 },
                                aspect: wgpu::TextureAspect::All,
                            },
                            wgpu::Extent3d {
                                width: copy_w,
                                height: copy_h,
                                depth_or_array_layers: 1,
                            },
                        );
                        captured = true;
                    }
                    EffectPhase::Draw(pass) => {
                        if !blend_now || !captured {
                            return;
                        }
                        let bind = if target_is_a {
                            &frames.blend_b_to_a
                        } else {
                            &frames.blend_a_to_b
                        };
                        let r = site.instance.rect;
                        pass.set_viewport(
                            r[0] - site.origin[0],
                            r[1] - site.origin[1],
                            r[2],
                            r[3],
                            0.0,
                            1.0,
                        );
                        pass.set_pipeline(pipeline);
                        pass.set_bind_group(0, bind, &[]);
                        pass.draw(0..3, 0..1);
                    }
                }
            };
            f.prepare_ui();
            f.ui.draw_with_backdrop(f.encoder, f.target, clear, &mut hook);
        }

        if captured {
            gpu.have_prev = true;
            gpu.last_was_a = current_is_a;
        } else {
            gpu.have_prev = false;
            if active {
                self.cut_seq = Some(seq);
            }
        }
        self.animating = blend && captured && progress < 1.0;
    }

    /// CPU-first / CPU-only runs paint the default UI and its effect fallback;
    /// the transparent transition fallback is an instant cut to the destination.
    fn supports_cpu(&self) -> bool {
        true
    }

    fn animating(&self) -> bool {
        self.animating
    }

    fn release_gpu(&mut self) {
        self.gpu = None;
        self.pipeline = PipelineState::Idle;
        self.animating = false;
        self.cut_seq = None;
    }
}

fn write_uniform(queue: &wgpu::Queue, buffer: &wgpu::Buffer, params: &[f32; 8]) {
    let mut bytes = [0u8; 32];
    for (index, value) in params.iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_ne_bytes());
    }
    queue.write_buffer(buffer, 0, &bytes);
}

fn build_pipeline(
    handle: &GpuHandle,
    cache: Option<wgpu::PipelineCache>,
    format: wgpu::TextureFormat,
) -> Result<BuiltPipeline, String> {
    handle
        .with(|device, _queue| {
            rune::wgpu::register_wgsl_compiler();
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("lumon-hot-swap"),
                source: wgpu::ShaderSource::Wgsl(TRANSITION_WGSL.into()),
            });
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("lumon-hot-swap"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("lumon-hot-swap"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("lumon-hot-swap"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: cache.as_ref(),
            });
            rune::render::note_pipeline_compiled(device);
            Ok(BuiltPipeline { pipeline, layout })
        })
        .unwrap_or_else(|| Err("GPU device lost".to_string()))
}

/// Inert update slot. The prompt pre-captures a frame with `data[0] < 0`,
/// then the swap supplies progress. The transparent CPU fallback cuts instantly.
pub fn effect_slot(data: [f32; 4]) -> rune::El {
    rune::effect(TRANSITION_MARK)
        .key("hot-swap-transition")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .inert()
        .effect_backdrop(true)
        .effect_backdrop_bounded(true)
        .effect_data(data)
        .effect_fallback(rune::Color::TRANSPARENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swap_progress_is_deterministic_from_the_frame_clock() {
        let mut state = State {
            update_available: true,
            ..State::default()
        };
        state.accept_update();
        assert!(state.swap_active());
        assert_eq!(state.swap_kind, Some(SwapKind::Update));

        let mut tx = rune::Tx::default();
        assert!(state.advance_swap(10.0, &mut tx));
        assert_eq!(state.swap_started, Some(10.0));
        assert_eq!(state.swap_progress, 0.0);

        assert!(state.advance_swap(10.0 + SWAP_SECS * 0.5, &mut tx));
        assert!((state.swap_progress - 0.5).abs() < 0.001);

        assert!(state.advance_swap(10.0 + SWAP_SECS, &mut tx));
        assert!(!state.swap_active());
        assert_eq!(state.swap_progress, 0.0);
        assert_eq!(
            state.update_notice_until,
            Some(10.0 + SWAP_SECS + UPDATE_NOTICE_SECS)
        );

        assert!(state.advance_swap(10.0 + SWAP_SECS + UPDATE_NOTICE_SECS, &mut tx));
        assert_eq!(state.update_notice_until, None);
    }

    #[test]
    fn reduce_motion_finishes_the_swap_immediately() {
        let mut state = State {
            reduce_motion: true,
            update_available: true,
            ..State::default()
        };
        state.accept_update();
        assert!(!state.swap_active());
        assert!(!state.update_available);
        assert_eq!(state.swap_progress, 0.0);

        let mut tx = rune::Tx::default();
        assert!(state.advance_swap(4.0, &mut tx));
        assert!(!state.update_notice_pending);
        assert_eq!(state.update_notice_until, Some(4.0 + UPDATE_NOTICE_SECS));
    }

    #[test]
    fn a_second_update_trigger_skips_the_running_swap() {
        let mut state = State::default();
        state.trigger_update();
        assert!(state.swap_active());
        state.trigger_update();
        assert!(!state.swap_active());
    }
}
