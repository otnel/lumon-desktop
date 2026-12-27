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
