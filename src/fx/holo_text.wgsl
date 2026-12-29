// Rune element shader: liquid-chrome / prismatic sheen over rendered text.
// It keeps the source text's alpha (glyph antialiasing) and recolours only the
// ink with a moving vertical metal gradient plus a diagonal specular sweep.
// Uniform params (float indices):
//   0..3    deep/base ink colour (linear)
//   4..7    mid metal colour (linear)
//   8..11   specular / sweep colour (linear)
//   12      speed
//   13      shimmer amount 0..1

fn param_color(k: u32) -> vec3<f32> {
    let lin = vec3<f32>(rune_param(k), rune_param(k + 1u), rune_param(k + 2u));
    return rune_linear_to_srgb(lin);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let src = rune_sample_srgb(in.uv);
    let c0 = param_color(0u);
    let c1 = param_color(4u);
    let c2 = param_color(8u);
    let speed = rune_param(12u);
    let shimmer = clamp(rune_param(13u), 0.0, 1.0);
    let t = u_rune.time * speed;

    let wave = 0.06 * sin(in.uv.x * 5.5 + t * 0.85);
    let grad = clamp(in.uv.y + wave, 0.0, 1.0);
    var col = mix(c0, c1, smoothstep(0.06, 0.52, grad));
    col = mix(col, c0, smoothstep(0.58, 0.98, grad) * 0.55);

    let sweep = pow(max(0.0, sin((in.uv.x * 0.92 + in.uv.y * 0.30) * 3.6 - t * 1.35)), 10.0);
    col = mix(col, c2, sweep * 0.72 * shimmer);

    let glint = pow(max(0.0, sin((in.uv.x * 1.34 - in.uv.y * 0.46) * 5.2 - t * 1.9)), 26.0);
    col = clamp(col + vec3<f32>(glint * 0.30 * shimmer), vec3<f32>(0.0), vec3<f32>(1.0));

    return rune_from_srgb(vec4<f32>(col, src.a));
}
