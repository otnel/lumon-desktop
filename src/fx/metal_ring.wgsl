// Rune element shader: flowing liquid-metal rim around transparent padding.
// It preserves the wrapped control's pixels and paints only the transparent
// ring left by the wrapper padding, so it can frame any button or card shape.

fn param_color(k: u32) -> vec3<f32> {
    let lin = vec3<f32>(rune_param(k), rune_param(k + 1u), rune_param(k + 2u));
    return rune_linear_to_srgb(lin);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let src = rune_sample_srgb(in.uv);
    let tint = param_color(0u);
    let light = param_color(4u);
    let accent = param_color(8u);
    let flow = rune_param(12u);
    let t = u_rune.time * rune_param(13u);
    let uv = in.uv;

    let band = sin((uv.x * 1.6 + uv.y * 0.9) * 6.28318 + t * 1.25 + sin(uv.x * 7.0 + t * 0.55) * 0.9);
    let sheen = 0.5 + 0.5 * band;
    let satin = sheen * sheen;
    let base = mix(tint * 0.30, light, 0.16 + 0.62 * satin);
    let sweep = pow(max(0.0, sin((uv.x * 0.9 - uv.y * 0.35) * 4.2 - t * 1.25)), 8.0);
    let col = clamp(base + accent * (0.15 + 0.12 * sheen) + light * (sweep * 0.26 * flow), vec3<f32>(0.0), vec3<f32>(1.0));

    let mask = 1.0 - smoothstep(0.55, 0.97, src.a);
    let rgb = mix(src.rgb, col, mask);
    let a = max(src.a, mask);
    return rune_from_srgb(vec4<f32>(rgb, a));
}
