struct Params { count: u32, opaque: u32, extent: vec2<f32> }
struct Mark { rect: vec4<f32>, color: vec4<f32> }
@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> marks: array<Mark>;
@group(0) @binding(2) var<storage, read_write> output_marks: array<Mark>;
@group(0) @binding(3) var<storage, read_write> draws: array<vec4<u32>>;
var<workgroup> live: array<atomic<u32>, 8>;

fn visible(i: u32) -> bool {
    let r = marks[i].rect;
    if (marks[i].color.a == 0.0 || any(r.zw <= vec2<f32>(0.0)) ||
        any(r.xy >= params.extent + 1.0) || any(r.xy + r.zw <= vec2<f32>(-1.0))) {
        return false;
    }
    // Fractional origin can move either pixel boundary by one. Keep
    // antialiased edges, and never elide under a clip or a group fade.
    if (params.opaque != 0u) {
        for (var j = i + 1u; j < min(i + 9u, params.count); j++) {
            let b = marks[j];
            if (b.color.a == 1.0 && all(b.rect.xy < r.xy - 1.0) &&
                all(b.rect.xy + b.rect.zw > r.xy + r.zw + 1.0)) { return false; }
        }
    }
    return true;
}

@compute @workgroup_size(256)
fn cull(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let i = gid.x;
    let word = lane / 32u;
    let bit = 1u << (lane % 32u);
    let keep = i < params.count && visible(i);
    if (keep) { atomicOr(&live[word], bit); }
    workgroupBarrier();
    let base = i - lane;
    var rank = countOneBits(atomicLoad(&live[word]) & (bit - 1u));
    for (var j = 0u; j < word; j++) { rank += countOneBits(atomicLoad(&live[j])); }
    if (keep) { output_marks[base + rank] = marks[i]; }
    if (lane == 255u) { draws[i / 256u] = vec4<u32>(4u, rank + u32(keep), 0u, base); }
}
