// What lies below a backdrop, scaled down and blurred (`gpu/read.rs`): one
// triangle over the pass's viewport (the size the pass writes), each
// texel read from the other scratch texture. A halving is the mean of the
// 2×2 texels a texel covers; a blur pass one direction of a Gaussian. The
// source's edges are mirrored, as Chrome's backdrop filter mirrors them.
// Values are premultiplied and stay in the target's encoded values, as
// Chrome blurs.

struct Step {
    // The texel step of a blur pass, (1, 0) or (0, 1); (0, 0) halves.
    dir: vec2<f32>,
    sigma: f32,
    // 0 mirrors a backdrop, 1 reads a foreground with transparent edges,
    // 2 applies a colour filter, 3 restores the full-size grid,
    // and 4 maps the parent's pixels into a layer's grid.
    mode: u32,
    // The texels of the source that hold what was read.
    size: vec2<f32>,
    _pad2: vec2<f32>,
    valid: vec4<f32>,
    map: vec4<f32>,
    offset: vec2<f32>,
    _pad3: vec2<f32>,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> step: Step;

@vertex
fn vs_read(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((vertex << 1u) & 2u), f32(vertex & 2u));
    return vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
}

// `i` reflected into `0..n`, the edge texel repeated (Skia's `kMirror`).
fn mirror(i: i32, n: i32) -> i32 {
    let period = 2 * max(n, 1);
    var m = i % period;
    if (m < 0) {
        m += period;
    }
    return select(m, period - 1 - m, m >= n);
}

fn texel(p: vec2<i32>) -> vec4<f32> {
    if (step.mode != 0u) {
        let lo = vec2<i32>(step.valid.xy);
        let hi = vec2<i32>(step.valid.zw);
        if (any(p < lo) || any(p >= hi)) {
            return vec4<f32>(0.0);
        }
        return textureLoad(source, p, 0);
    }
    let n = vec2<i32>(step.size);
    return textureLoad(source, vec2<i32>(mirror(p.x, n.x), mirror(p.y, n.y)), 0);
}

fn bilinear(q: vec2<f32>) -> vec4<f32> {
    let i = vec2<i32>(floor(q));
    let f = fract(q);
    return mix(
        mix(texel(i), texel(i + vec2<i32>(1, 0)), f.x),
        mix(texel(i + vec2<i32>(0, 1)), texel(i + vec2<i32>(1, 1)), f.x),
        f.y,
    );
}

@fragment
fn fs_read(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(position.xy));
    if (step.mode == 2u) {
        return filtered(texel(p), step.dir.x, step.dir.y);
    }
    if (step.mode == 3u) {
        return bilinear(clamp(position.xy / step.dir.x, vec2<f32>(0.5), step.size - 0.5) - 0.5);
    }
    if (step.mode == 4u) {
        let q = mat2x2<f32>(step.map.xy, step.map.zw) * position.xy + step.offset;
        // Enclosing an inverse-mapped rectangle can leave fractional or
        // rotated edge taps outside the copied parent.
        if (any(step.valid.zw <= vec2<f32>(0.0))) {
            return vec4<f32>(0.0);
        }
        return bilinear(clamp(q, vec2<f32>(0.5), step.valid.zw - 0.5) - 0.5);
    }
    if (step.sigma <= 0.0) {
        let q = p * 2;
        return 0.25 * (texel(q) + texel(q + vec2<i32>(1, 0)) + texel(q + vec2<i32>(0, 1)) + texel(q + vec2<i32>(1, 1)));
    }
    let r = i32(ceil(3.0 * step.sigma));
    let d = vec2<i32>(step.dir);
    let k = -0.5 / (step.sigma * step.sigma);
    var sum = vec4<f32>(0.0);
    var total = 0.0;
    for (var i = -r; i <= r; i = i + 1) {
        let x = f32(i);
        var w = 1.0;
        if (i != 0) {
            w = exp(k * x * x);
        }
        sum += texel(p + d * i) * w;
        total += w;
    }
    return sum / total;
}
