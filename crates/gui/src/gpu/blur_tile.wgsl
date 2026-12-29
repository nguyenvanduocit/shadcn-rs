// One separable pass. A 12-texel halo covers ceil(3*sigma) through sigma 4.
@group(0) @binding(2) var dst: texture_storage_2d<OUTPUT_FORMAT, write>;
var<workgroup> samples: array<vec4<f32>, 256>;

@compute @workgroup_size(8, 8)
fn blur_tile(@builtin(workgroup_id) group: vec3<u32>,
             @builtin(local_invocation_id) lane: vec3<u32>,
             @builtin(local_invocation_index) index: u32) {
    let d = vec2<i32>(step.dir);
    let stride = select(8, 32, d.x == 1);
    let origin = vec2<i32>(group.xy) * 8 - d * 12;
    for (var j = i32(index); j < 256; j += 64) {
        samples[j] = texel(origin + vec2<i32>(j % stride, j / stride));
    }
    workgroupBarrier();
    let p = group.xy * 8u + lane.xy;
    if (any(p >= vec2<u32>(step.size))) { return; }
    let c = vec2<i32>(lane.xy) + d * 12;
    let center = c.y * stride + c.x;
    let delta = d.y * stride + d.x;
    let radius = i32(ceil(3.0 * step.sigma));
    let k = -0.5 / (step.sigma * step.sigma);
    var sum = vec4<f32>(0.0);
    var total = 0.0;
    for (var i = -radius; i <= radius; i++) {
        let x = f32(i);
        var weight = 1.0;
        if (i != 0) { weight = exp(k * x * x); }
        sum += samples[center + delta * i] * weight;
        total += weight;
    }
    textureStore(dst, p, sum / total);
}
