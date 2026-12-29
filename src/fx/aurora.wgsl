// Rune element shader: theme-coloured aurora / mesh field with silk ribbons.
// Uniform params (float indices):
//   0..15   four linear theme colours (c0..c3)
//   16      intensity 0..1
//   17      drift speed
//   18      seed
//   19      output alpha 0..1
//   20..21  live pointer (-1..1), drifts the field without rebuilding

fn param_linear(k: u32) -> vec3<f32> {
    return vec3<f32>(rune_param(k), rune_param(k + 1u), rune_param(k + 2u));
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let size = max(u_rune.pixel_size, vec2<f32>(1.0));
    let aspect = clamp(size.x / size.y, 0.35, 3.2);
    let uv = clamp(in.uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let pointer = vec2<f32>(rune_param(20u), rune_param(21u));
    let p = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5) - pointer * 0.12;
    let t = u_rune.time * rune_param(17u) + rune_param(18u);
    let intensity = clamp(rune_param(16u), 0.0, 1.0);
    let alpha = clamp(rune_param(19u), 0.0, 1.0);

    // Mix in linear light (the colour space the uniforms arrive in) so
    // overlapping aurora ribbons blend like studio light rather than mud.
    let c0 = param_linear(0u);
    let c1 = param_linear(4u);
    let c2 = param_linear(8u);
    let c3 = param_linear(12u);

    let base = mix(c0, c1, smoothstep(0.0, 1.0, clamp(uv.y * 0.72 + uv.x * 0.28, 0.0, 1.0)));

    // Three drifting light wells create the mesh/aurora body.
    let p0 = vec2<f32>(0.28 * cos(t * 0.31 + 0.4), 0.20 * sin(t * 0.27 + 1.1));
    let p1 = vec2<f32>(0.30 * cos(t * 0.23 + 2.6), 0.24 * sin(t * 0.35 + 0.2));
    let p2 = vec2<f32>(0.24 * cos(t * 0.37 + 4.4), 0.18 * sin(t * 0.21 + 3.3));
    let d0 = p - p0;
    let d1 = p - p1;
    let d2 = p - p2;
    let w0 = exp(-dot(d0, d0) * 6.0);
    let w1 = exp(-dot(d1, d1) * 7.0);
    let w2 = exp(-dot(d2, d2) * 5.0);

    let acc = c2 * w0 + c3 * (w1 * 0.9) + c2 * (w2 * 0.65);
    let total = max(w0 + w1 * 0.9 + w2 * 0.65, 0.0001);
    let blob = acc / total;
    let weight = clamp((w0 + w1 + w2) * 0.48, 0.0, 1.0) * intensity;
    var col = mix(base, blob, weight);

    // Two flowing silk ribbons sweep diagonally across the field, tinted with
    // the accent and quiet surface colours so the scene reads as light in motion.
    let band = p.y * 1.0 + 0.17 * sin(p.x * 2.7 + t * 0.42) + 0.06 * sin(p.x * 5.4 - t * 0.31);
    let ra = (band + 0.12) * 6.0;
    let rb = (band - 0.20) * 8.0;
    let ribbon_a = exp(-ra * ra);
    let ribbon_b = exp(-rb * rb);
    let ribbons = clamp(ribbon_a * 0.58 + ribbon_b * 0.40, 0.0, 1.0) * intensity;
    let silk = mix(c2, mix(c2, c3, 0.55), smoothstep(0.08, 0.92, uv.x + 0.16 * sin(t * 0.23)));
    col = mix(col, silk, ribbons * 0.54);

    // Soft diagonal sheen; kept low so text over the field stays quiet.
    let sheen = smoothstep(0.46, 0.0, abs(p.x * 0.72 + p.y * 0.38 - 0.08 * sin(t * 0.19)));
    col += vec3<f32>(0.040) * sheen * intensity;

    var srgb = rune_linear_to_srgb(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)));

    // Fine deterministic grain avoids 8-bit banding in dark gradients.
    let grain = (hash21(floor(in.pos.xy * 0.8) + vec2<f32>(rune_param(18u) * 17.0, rune_param(18u) * 7.0)) - 0.5) * 0.014;
    srgb = clamp(srgb + vec3<f32>(grain), vec3<f32>(0.0), vec3<f32>(1.0));

    return rune_from_srgb(vec4<f32>(srgb, alpha));
}
