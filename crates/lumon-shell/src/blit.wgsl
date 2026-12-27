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

@group(0) @binding(0) var frame_tex: texture_2d<f32>;
@group(0) @binding(1) var frame_samp: sampler;

@fragment
fn fs(v: VOut) -> @location(0) vec4<f32> {
    let uv = clamp(v.uv, vec2<f32>(0.0), vec2<f32>(1.0));
    return vec4<f32>(textureSample(frame_tex, frame_samp, uv).rgb, 1.0);
}
