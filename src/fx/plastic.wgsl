// Rune element shader: soft plastic gloss/bevel over the element's own
// rendered content. Preserves text and fills; only adds a thin top highlight
// and bottom shade so keycaps and pills read as tactile materials.

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let src = rune_sample_srgb(in.uv);
    let size = max(u_rune.pixel_size, vec2<f32>(1.0));
    let edge_x = min(in.uv.x, 1.0 - in.uv.x) * size.x;
    let edge_y = min(in.uv.y, 1.0 - in.uv.y) * size.y;
    let edge = min(edge_x, edge_y);
    let rim = smoothstep(2.0, 0.0, edge);

    // Soft top gloss and a shallow bottom shade (kept low so text contrast is
    // preserved in both light and dark themes).
    let top = smoothstep(0.30, 0.0, in.uv.y);
    let bottom = smoothstep(0.62, 1.0, in.uv.y);
    let sheen = smoothstep(0.18, 0.0, in.uv.y)
        * smoothstep(0.02, 0.0, abs(in.uv.x - 0.30));
    let lift = top * 0.07 + sheen * 0.05 + rim * 0.03;
    let shade = bottom * 0.09;

    let rgb = clamp(src.rgb + vec3<f32>(lift) - vec3<f32>(shade), vec3<f32>(0.0), vec3<f32>(1.0));
    return rune_from_srgb(vec4<f32>(rgb, src.a));
}
