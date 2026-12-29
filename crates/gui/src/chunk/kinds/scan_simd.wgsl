// One Metal workgroup, as in scan.wgsl. Assign consecutive input runs
// in SIMD order, independent of the mapping of local invocation IDs.
var<workgroup> totals: array<u32, 256>;

@compute @workgroup_size(256)
fn scan(@builtin(subgroup_id) group_id: u32,
        @builtin(subgroup_size) width: u32,
        @builtin(subgroup_invocation_id) lane: u32) {
    let t = group_id * width + lane;
    let n = scan_n();
    let per = (n + 255u) / 256u;
    let start = t * per;
    let end = min(start + per, n);
    var s = 0u;
    for (var e = start; e < end; e++) {
        s += count(e);
    }
    var run = subgroupExclusiveAdd(s);
    let total = subgroupAdd(s);
    if (lane == 0u) {
        totals[group_id] = total;
    }
    workgroupBarrier();
    for (var g = 0u; g < group_id; g++) {
        run += totals[g];
    }
    for (var e = start; e < end; e++) {
        scan_out(e, run);
        run += count(e);
    }
    if (t == 255u) {
        scan_out(n, run);
        scan_done(run);
    }
}
