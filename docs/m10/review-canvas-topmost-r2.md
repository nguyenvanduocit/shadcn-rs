# CANVAS-TOPMOST r2: verify only (D334 T5; review skill §2b)

The r1 brief, `docs/m10/review-canvas-topmost-r1.md`, and its scope still apply. The r1 findings, the merge and the fix decisions D1–D4 are in `docs/m10/review-canvas-topmost-r1-findings.md`.

The r1 code is committed as WIP in b8c45868. The fix is the working-tree diff on top of it, so review `git diff b8c45868 -- crates/gui/src/canvas crates/gui/src/gpu/path crates/gui/src/gpu/path.rs crates/gui/src/gpu/path_compute.wgsl`.

Engineer's summary of the fix:
- **D1 (removals).** Each node keeps the highest rank below it, in 1024-entry pages that are copied when written. A removal zeroes its leaf and updates its ancestors in O(log n).
  - Single removal at 1M objects with a held snapshot: 21 keys changed and 17 pages copied.
  - Bulk delete of 10k: 70,738 keys changed and 1,954 pages copied, each at most once per snapshot. A hit afterwards examines 66 nodes.
- **D2 (shared shape).** The hit tests the outline the renderer paints, through the new shared `gpu/path/outline.rs`. The bounds for square ends and miters come from one shared function.
- **D3 (pixel referee).** 200 seeds of 12 objects compare the hit against GPU output.
- **D4 (huge coordinates).** `clip_segment` cuts one side at a time, so the crossing lands on the edge. The path and stroke width are scaled in f64.
- **Infinite slop.** A hit is taken once the box check passes.
- **Renderer bug found by the referee.** A round join's arc on the minus side of a turn was drawn backwards, which left a hole past the tip at a cusp. It is fixed in both `path_compute.wgsl` and `outline.rs`. Test: `a_curve_turning_right_back_is_painted_and_hit_past_its_tip`, at 48 zooms.
- **Reverts.** Each targeted revert was caught. 45 filtered tests pass plain and with GUI_COLD_CHECK=1. `motion_check_overlay` passes 8/8.
- **Left open, as the engineer reports it.** The outline is rebuilt per candidate, which allocates on each hit. Hairlines are judged at hit scale. Text is hit by its box.
- **Issues filed.** Icon pixels at cusps need a verdict run. `hard_paths` has no cusp. A cut dashed stroke restarts its dash phase.

Verify only; this round does not hunt:
1. For each r1 IMPORTANT finding of your family, rerun your repro, or the one in the findings file, against the current tree. Answer FIXED or NOT FIXED with its output. Use the marked repro block at the end of crates/gui/src/canvas/tests.rs, and remove it when done.
2. Report a regression only if you hit it while verifying.
   - The shader join change matters most here: does it change any non-cusp path's coverage? A repro or a measured difference on an existing GPU path test counts.
   - Per-hit allocation: is it a class 13 regression against r1, measured? Name the allocation count per hit at 1M stacked objects.

Rules:
- Read only, except the repro block.
- Filter every cargo run and prefix it with `SHADCN_RS_AGENT=REVIEW-CANVAS-<you>`.
- No full suites. No git writes.

Verdict: PASS when every IMPORTANT is FIXED and no new IMPORTANT finding has a run repro. Keep the report to 25 lines or fewer.
