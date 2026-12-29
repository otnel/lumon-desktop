//! Rune-native GPU visuals used by LUMON's theme polish.
//!
//! Two small WGSL fragment shaders run as Rune element shaders on the GPU:
//! - `aurora`: a drifting, theme-coloured mesh/aurora field with grain.
//! - `liquid_metal`: a polished liquid-metal orb for brand moments.
//!
//! Both follow Rune's element-shader contract: rendering falls back to the
//! element's plain fill when shaders are unavailable (CPU painter or compile
//! failure), and `clock` is only enabled for animated call sites so static
//! screens (and Reduce Motion) settle without waking the GPU every frame.

use std::sync::OnceLock;

use rune::{Color, El, ElementShader, Live, ShaderSpec, col, el, icon};

use crate::icons::BEACON;
use crate::theme::{ThemeStyle, Tokens};

pub const AURORA_WGSL: &str = include_str!("fx/aurora.wgsl");
pub const LIQUID_METAL_WGSL: &str = include_str!("fx/liquid_metal.wgsl");
pub const PLASTIC_WGSL: &str = include_str!("fx/plastic.wgsl");
pub const METAL_RING_WGSL: &str = include_str!("fx/metal_ring.wgsl");
pub const HOLO_TEXT_WGSL: &str = include_str!("fx/holo_text.wgsl");

fn aurora_spec() -> ShaderSpec {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    SPEC.get_or_init(|| ShaderSpec::new(AURORA_WGSL)).clone()
}

fn liquid_metal_spec() -> ShaderSpec {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    SPEC.get_or_init(|| ShaderSpec::new(LIQUID_METAL_WGSL)).clone()
}

fn plastic_spec() -> ShaderSpec {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    SPEC.get_or_init(|| ShaderSpec::new(PLASTIC_WGSL)).clone()
}

fn metal_ring_spec() -> ShaderSpec {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    SPEC.get_or_init(|| ShaderSpec::new(METAL_RING_WGSL)).clone()
}

fn holo_text_spec() -> ShaderSpec {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    SPEC.get_or_init(|| ShaderSpec::new(HOLO_TEXT_WGSL)).clone()
}

/// Shader specs to prewarm once after the first frame settles.
pub fn shader_specs() -> [ShaderSpec; 5] {
    [
        aurora_spec(),
        liquid_metal_spec(),
        plastic_spec(),
        metal_ring_spec(),
        holo_text_spec(),
    ]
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

#[derive(Clone, Copy)]
pub struct LiquidMetalSpec {
    pub tint: Color,
    pub light: Color,
    pub accent: Color,
    pub flow: f32,
    pub speed: f32,
    pub contrast: f32,
    pub animate: bool,
}

impl LiquidMetalSpec {
    pub fn chrome(accent: Color, animate: bool) -> Self {
        Self {
            tint: Color::srgb_u8(0xE9, 0xEC, 0xF0),
            light: Color::srgb_u8(0xFF, 0xFF, 0xFF),
            accent,
            flow: 0.44,
            speed: 0.34,
            contrast: 0.96,
            animate,
        }
    }

    pub fn theme(tokens: &crate::theme::Tokens, animate: bool) -> Self {
        Self {
            tint: tokens.accent_text,
            light: tokens.text,
            accent: tokens.accent,
            flow: 0.44,
            speed: 0.34,
            contrast: 0.96,
            animate,
        }
    }

    pub fn flow(mut self, flow: f32) -> Self {
        self.flow = flow;
        self
    }

    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    pub fn contrast(mut self, contrast: f32) -> Self {
        self.contrast = contrast;
        self
    }
}

fn liquid_metal_shader(spec: LiquidMetalSpec) -> ElementShader {
    let mut shader = ElementShader::new(liquid_metal_spec())
        .uniform_color(spec.tint)
        .uniform_color(spec.light)
        .uniform_color(spec.accent)
        .uniform_f32(spec.flow.max(0.0))
        .uniform_f32(spec.speed.max(0.0))
        .uniform_f32(spec.contrast.max(0.5))
        .uniform_f32(1.0);
    if spec.animate {
        shader = shader.with_clock();
    }
    shader
}

/// A circular liquid-metal orb of `size` points. Falls back to a flat `tint`
/// fill while the GPU pipeline compiles or when shaders are unavailable.
pub fn liquid_metal_orb(size: f32, spec: LiquidMetalSpec) -> El {
    el().inert()
        .size(size, size)
        .radius(size * 0.5)
        .fill(spec.tint)
        .shader(liquid_metal_shader(spec))
}

/// Adds Rune's plastic gloss/bevel pass over an existing element (keycaps,
/// sample pins). The source subtree is preserved; text contrast stays intact.
pub fn plastic(element: El) -> El {
    element.shader(ElementShader::new(plastic_spec()))
}

/// The LUMON Beacon seal set on a liquid-metal orb. The icon uses the canvas
/// tone, which reads against the bright chrome in dark themes and the deeper
/// metallic tint in light themes.
fn metal_colors(t: &Tokens) -> (Color, Color, Color) {
    if t.canvas.luminance() < 0.5 {
        (t.accent_text, t.text, t.accent)
    } else {
        (t.accent, t.panel, t.accent_text)
    }
}

/// A flowing liquid-metal rim around an existing control. Pass `full_width`
/// when wrapping a full-width pill/button inside a column.
pub fn metal_frame(inner: El, radius: f32, full_width: bool, t: &Tokens, animate: bool) -> El {
    let (tint, light, accent) = metal_colors(t);
    let outer_radius = radius + 2.0;
    let mut shader = ElementShader::new(metal_ring_spec())
        .uniform_color(tint)
        .uniform_color(light)
        .uniform_color(accent)
        .uniform_f32(0.62)
        .uniform_f32(0.55);
    if animate {
        shader = shader.with_clock();
    }
    let mut frame = col()
        .shrink()
        .continuous_corners()
        .clip_rounded(outer_radius)
        .padding(2.0)
        .radius(outer_radius)
        .shader(shader);
    if full_width {
        frame = frame.w_full();
    }
    frame.child(inner)
}

/// Liquid-chrome gradient over rendered text. Keeps glyph alpha intact and
/// uses theme colours chosen to stay legible on the current surface.
pub fn holo_text(inner: El, t: &Tokens, animate: bool, shimmer: f32) -> El {
    let dark = t.canvas.luminance() < 0.5;
    let (deep, mid, spec) = if dark {
        (t.text_secondary, t.text, t.brand)
    } else {
        (t.text_secondary, t.text, t.accent_text)
    };
    let mut shader = ElementShader::new(holo_text_spec())
        .uniform_color(deep)
        .uniform_color(mid)
        .uniform_color(spec)
        .uniform_f32(0.72)
        .uniform_f32(shimmer.clamp(0.0, 1.0) * 0.75);
    if animate {
        shader = shader.with_clock();
    }
    inner.shader(shader)
}

pub fn brand_orb(size: f32, t: &Tokens, style: ThemeStyle, animate: bool) -> El {
    let dark = t.canvas.luminance() < 0.5;
    let spec = if style == ThemeStyle::Mono {
        LiquidMetalSpec::chrome(t.accent_text, animate)
    } else if dark {
        LiquidMetalSpec {
            tint: t.accent_text,
            light: t.text,
            accent: t.accent,
            flow: 0.44,
            speed: 0.34,
            contrast: 0.96,
            animate,
        }
    } else {
        LiquidMetalSpec {
            tint: t.accent,
            light: t.panel,
            accent: t.accent_text,
            flow: 0.44,
            speed: 0.34,
            contrast: 0.96,
            animate,
        }
    };
    el().inert()
        .size(size, size)
        .child(
            liquid_metal_orb(size, spec)
                .shadow(
                    0.0,
                    (size * 0.32).max(6.0),
                    if dark {
                        t.accent.alpha(0.26)
                    } else {
                        t.accent.alpha(0.16)
                    },
                )
                .shadow(2.0, 6.0, crate::theme::shadow(t)),
        )
        .child(
            el().inert()
                .absolute(0.0, 0.0)
                .size(size, size)
                .center()
                .child(icon(&BEACON, (size * 0.56).round()).color(t.canvas)),
        )
}
