// Rune element shader: polished liquid-metal orb.
// Uniform params (float indices):
//   0..3    tint colour (linear)
//   4..7    light colour (linear)
//   8..11   accent / rim colour (linear)
//   12      flow (ripple amount)
//   13      speed
//   14      contrast
//   15      alpha

fn param_color(k: u32) -> vec3<f32> {
    let lin = vec3<f32>(rune_param(k), rune_param(k + 1u), rune_param(k + 2u));
    return rune_linear_to_srgb(lin);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let tint = param_color(0u);
    let light = param_color(4u);
    let accent = param_color(8u);
    let flow = rune_param(12u);
    let speed = rune_param(13u);
    let contrast = max(rune_param(14u), 0.5);
    let alpha = clamp(rune_param(15u), 0.0, 1.0);

    let q = in.uv * 2.0 - vec2<f32>(1.0);
    let r = length(q);
    let inside = smoothstep(1.02, 0.965, r);
    let t = u_rune.time * speed;

    let warp = vec2<f32>(
        sin(q.y * 3.4 + t * 0.70 + sin(q.x * 2.1 + t * 0.30) * 1.6),
        cos(q.x * 3.1 - t * 0.55 + sin(q.y * 2.4 - t * 0.20) * 1.3),
    ) * (0.10 * flow);
    let nxy = q + warp;
    let nz = sqrt(max(0.0, 1.0 - min(dot(nxy, nxy), 0.96)));
    let n = normalize(vec3<f32>(nxy.x * 0.9, nxy.y * 0.9, nz + 0.15));
    let refl = reflect(vec3<f32>(0.0, 0.0, -1.0), n);

    let horizon = smoothstep(-0.16, 0.38, refl.y);
    // Soft satin pearl: warm floor bounce, broad sky, gentle accent rim.
    let floor_col = mix(tint * 0.34, accent * 0.22, 0.38);
    let sky_col = mix(tint * 0.68, light, smoothstep(0.08, 0.62, refl.y) * 0.82);
    let sky = mix(floor_col, sky_col, horizon);

    let strip_pos = refl.x * 1.4 + refl.y * 0.55 - 0.12;
    let strip = pow(max(0.0, 1.0 - abs(strip_pos) * 2.4), 10.0);
    let spec = pow(max(0.0, dot(refl, normalize(vec3<f32>(-0.42, 0.72, 0.55)))), 22.0);
    let rim = pow(1.0 - n.z, 2.2);

    var col = sky + light * (strip * 0.40 + spec * 0.68);
    let pearl = mix(tint * 0.44, light, 0.26 + 0.42 * (1.0 - r));
    col = mix(col, pearl, 0.18);
    col = mix(col, accent, rim * (0.20 + 0.10 * flow));
    col = (col - vec3<f32>(0.5)) * contrast + vec3<f32>(0.5);
    col = clamp(col, vec3<f32>(0.0), vec3<f32>(1.0));

    let edge = mix(0.76, 1.0, smoothstep(1.0, 0.78, r));
    col *= edge;

    return rune_from_srgb(vec4<f32>(col, inside * alpha));
}
