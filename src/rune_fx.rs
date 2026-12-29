//! Rune-native warm aurora visuals used by LUMON's theme polish.
//!
//! One small WGSL fragment shader runs as a Rune element shader on the GPU:
//! - `aurora`: a drifting, warm theme-tinted mesh/aurora field with grain.
//!
//! The brand mark is a flat theme-tinted SVG (`brand_orb`) — no orb, shadow
//! or shader. The former metal/holo/plastic shaders are paused passthroughs
//! (`metal_frame`, `holo_text`, `plastic` return their input unchanged) while
//! callers migrate to warm matte food-marketplace surfaces.
//!
//! The aurora follows Rune's element-shader contract: rendering falls back to
//! the element's plain fill when shaders are unavailable (CPU painter or
//! compile failure), and `clock` is only enabled for animated call sites so
//! static screens (and Reduce Motion) settle without waking the GPU every
//! frame.

use std::sync::OnceLock;

use rune::{Color, El, ElementShader, Live, ShaderSpec, el, icon};

use crate::icons::BEACON;
use crate::theme::{ThemeStyle, Tokens};

pub const AURORA_WGSL: &str = include_str!("fx/aurora.wgsl");

fn aurora_spec() -> ShaderSpec {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    SPEC.get_or_init(|| ShaderSpec::new(AURORA_WGSL)).clone()
}

/// Shader specs to prewarm once after the first frame settles.
pub fn shader_specs() -> [ShaderSpec; 1] {
    [aurora_spec()]
}

#[derive(Clone, Copy)]
pub struct AuroraSpec {
    /// Four theme colours mixed into the field (first is also the unshaded fallback).
    pub colors: [Color; 4],
    pub intensity: f32,
    pub speed: f32,
    pub seed: f32,
    pub alpha: f32,
    pub animate: bool,
}

impl AuroraSpec {
    pub fn new(colors: [Color; 4], intensity: f32, animate: bool) -> Self {
        Self {
            colors,
            intensity,
            speed: 1.0,
            seed: 1.0,
            alpha: 1.0,
            animate,
        }
    }

    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    pub fn seed(mut self, seed: f32) -> Self {
        self.seed = seed;
        self
    }

    pub fn alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }
}

/// Luminous hue used by aurora fields. Colour themes keep their vivid accent;
/// Monochrome uses the mid-tone border grey so silver light stays elegant.
pub fn aurora_hue(t: &Tokens, style: ThemeStyle) -> Color {
    if style == ThemeStyle::Mono {
        t.control_border
    } else {
        t.accent
    }
}

fn aurora_shader(spec: AuroraSpec, pointer: Option<&Live<[f32; 2]>>) -> ElementShader {
    let mut shader = ElementShader::new(aurora_spec());
    for color in spec.colors {
        shader = shader.uniform_color(color);
    }
    shader = shader
        .uniform_f32(spec.intensity.clamp(0.0, 1.0))
        .uniform_f32(spec.speed.max(0.0))
        .uniform_f32(spec.seed)
        .uniform_f32(spec.alpha.clamp(0.0, 1.0));
    if let Some(pointer) = pointer {
        shader = shader.live_vec2(pointer);
    } else {
        shader = shader.uniform_vec2([0.0, 0.0]);
    }
    if spec.animate {
        shader = shader.with_clock();
    }
    shader
}

/// An absolute/full-size aurora element; callers position and size it like any
/// other `El` (typically `.absolute(0.0, 0.0).w_full().h_full()`).
pub fn aurora(spec: AuroraSpec) -> El {
    let fallback = spec.colors[0].alpha(spec.alpha.clamp(0.0, 1.0));
    el().inert().fill(fallback).shader(aurora_shader(spec, None))
}

/// Aurora field whose blobs drift toward a normalized `-1..=1` pointer vector
/// through a Rune `Live` uniform, without rebuilding the view.
pub fn aurora_live(spec: AuroraSpec, pointer: &Live<[f32; 2]>) -> El {
    let fallback = spec.colors[0].alpha(spec.alpha.clamp(0.0, 1.0));
    el().inert().fill(fallback).shader(aurora_shader(spec, Some(pointer)))
}

/// Passthrough: the plastic gloss pass is paused for warm matte surfaces.
/// The source subtree is returned unchanged; text contrast stays intact.
pub fn plastic(element: El) -> El {
    element
}

/// Passthrough: the liquid-metal rim is paused for warm matte surfaces.
/// `inner` is returned unchanged (no wrapper, shader or padding).
pub fn metal_frame(
    inner: El,
    _radius: f32,
    _full_width: bool,
    _t: &Tokens,
    _animate: bool,
) -> El {
    inner
}

/// Passthrough: the liquid-chrome text gradient is paused for warm matte
/// surfaces. `inner` is returned unchanged.
pub fn holo_text(inner: El, _t: &Tokens, _animate: bool, _shimmer: f32) -> El {
    inner
}

/// The LUMON Beacon mark as a flat theme-tinted SVG icon: no circular
/// background, orb, shader, shadow or animation. Callers add `.key(...)`.
pub fn brand_orb(size: f32, t: &Tokens, _style: ThemeStyle, _animate: bool) -> El {
    el().size(size, size)
        .center()
        .child(icon(&BEACON, (size * 0.82).round()).color(t.brand))
}
