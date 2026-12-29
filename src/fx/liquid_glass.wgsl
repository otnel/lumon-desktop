// Rune element shader: glossy liquid glass surface for floating controls.
// Uniform params (float indices):
//   0..3    base tint colour (linear)
//   4..7    highlight colour (linear)
//   8..11   accent colour (linear)
//   12      liquid speed
//   13      gloss amount (0..1)
//   14      output alpha (0..1)
//   15      seed

fn param_srgb(k: u32) -> vec3<f32> {
    let lin = vec3<f32>(rune_param(k), rune_param(k + 1u), rune_param(k + 2u));
    return rune_linear_to_srgb(clamp(lin, vec3<f32>(0.0), vec3<f32>(1.0)));
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let base = param_srgb(0u);
    let hi = param_srgb(4u);
    let accent = param_srgb(8u);
    let speed = max(rune_param(12u), 0.0);
    let gloss = clamp(rune_param(13u), 0.0, 1.0);
    let alpha = clamp(rune_param(14u), 0.0, 1.0);
    let seed = rune_param(15u);

    let size = max(u_rune.pixel_size, vec2<f32>(1.0));
    let aspect = clamp(size.x / size.y, 1.0, 12.0);
    let uv = clamp(in.uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let p = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
    let t = u_rune.time * speed + seed;

    // Soft vertical glass body with a very light top lift.
    var col = mix(base, min(base + hi * 0.05, vec3<f32>(1.0)), smoothstep(0.0, 1.0, uv.y));

    // Two drifting liquid waves create warm caustic ribbons along the pill.
    let wave_a = sin(p.x * 2.4 + t * 0.75 + sin(p.y * 4.2 + t * 0.50) * 1.15);
    let wave_b = sin(p.x * 4.6 - t * 0.55 + p.y * 5.2 + 1.7);
    let liquid = pow(clamp(wave_a * 0.5 + wave_b * 0.5, 0.0, 1.0), 3.0)
        * exp(-p.y * p.y * 9.0);
    col = mix(col, mix(accent, hi, 0.50), liquid * 0.46 * gloss);

    // Glossy top highlight and soft bottom reflection.
    let top_band = exp(-pow((uv.y - 0.15 + 0.025 * sin(p.x * 2.0 + t * 0.45)) * 7.5, 2.0));
    let top_mask = smoothstep(0.0, 0.24, uv.x) * smoothstep(1.0, 0.76, uv.x) * smoothstep(0.0, 0.20, uv.y);
    col = mix(col, hi, top_band * top_mask * 0.34 * gloss);
    let bottom_band = exp(-pow((uv.y - 0.88) * 7.0, 2.0));
    col = mix(col, base, bottom_band * 0.16 * gloss);

    // Thin accent rim light hugging the edge of the capsule.
    let edge_x = min(uv.x, 1.0 - uv.x) * aspect;
    let edge_y = min(uv.y, 1.0 - uv.y);
    let edge = 1.0 - smoothstep(0.0, 0.055, min(edge_x, edge_y));
    col = mix(col, mix(accent, hi, 0.35), edge * 0.30 * gloss);

    let rgb = clamp(col, vec3<f32>(0.0), vec3<f32>(1.0));
    return rune_from_srgb(vec4<f32>(rgb, alpha));
}
