You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library on wgpu; crates gui ← primitives ← shadcn), branch m10-style. The change under review is UNCOMMITTED in the working tree.

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Other agents' uncommitted work shares the tree: cold-check/scroll (interact.rs, scroll.rs, edit.rs, compositor/*, scene.rs `Properties::depends`, paint.rs scene_differs, heap.rs, layout/place.rs), text/* (pretty), registry (F1). Judge only the GPU clip-tree hunks. If the build breaks briefly, wait and retry.

SCOPE. Wave C debt area (d), GPU clip tree: docs/open-issues-2026-11-23-wave-c.md §5.1–§5.7, §5.9, §5.10 (§5.8 fixed before), plus the previous re-review's finding: animating a rounded parent's radius over 1,000 child clips caused ~2,000 vec allocations per update (ancestor revision rebuilt each dependent's geometry and dependency list). Rank IMPORTANT only real bugs (wrong pixels, wrong hit test, stale textures, missing damage), missed/partial fixes of those items, real perf/alloc problems in scope, Chrome divergences not recorded. Out-of-scope: one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding systemic / architectural / long-term / minor; one-line root cause for systemic/architectural.

Design claims (agent):
- A clip's dependents are its structural children; one rule `clip::holds` / `reach` says when an ancestor may be skipped with no pixel change (a clip's `next` = effective chain after dropping ancestors that keep every pixel it covers). `Ancestry` memoizes depth per clip, walks each ancestor once a frame, asserts on cycles (§5.9). Hit testing in device pixels; new `Frame::scale`.
- Fixed earlier this round: §5.1, 5.2, 5.4, 5.5, 5.6, 5.9; §5.10 tests; the 1,000-children alloc case.
- §5.3: `EffectNode::clip` = the effect's output clip (Chrome), set in paint.rs to the clip the grouped node lies in. Each clip entry carries its depth; each pass carries a `stop` depth in its globals; clip walks stop at the first clip no deeper than the layer's output clip (canvas pass stop 0). Applied in the quad shader `clip_cov` + vertex loop, path/curve-text clip entries (`FrameData::pclip`), layer content clip key (`ClipTree::key_in`), cull bounds (`ClipTree::bounds_until`). Composite slot names the output clip; canvas entry re-keyed/damaged by that clip's revision and bounds; a nested layer's output clip enters the outer layer's content key. Test a_turned_layers_output_clip_cuts_its_composite_on_the_canvas_pixel_edge.
- §5.7: "re-key when moved and clipped" removed; a layer is stale only on region change, content change, or a clip inside it changing. Test a_layer_turned_under_its_output_clip_keeps_its_texture.
- gpu/clips.rs does not use scene `Properties::depends` (values for comparison, allocates) — both start from ClipNode::parent.
Admitted open: overlay-scrollbar thumb effect sets no output clip.
Files: crates/gui/src/gpu/{clips,frame,contract,tests}.rs, gpu/contract/tests.rs, gpu/{shaders,common}.wgsl, clip.rs, scene.rs (EffectNode::clip), paint.rs (one line), small edits in interact.rs/compositor/layout/frame.rs/layout/write.rs for device-pixel hit test and Frame::scale.

Look for: is the depth-stop rule correct when a walk's first clip is not inside the layer (siblings, clips from a different branch, `next` skipping over the output clip so depth comparisons misfire)? Is the "depth alone separates" claim true with `next` skips? Damage when the output clip changes but the layer doesn't; nested layers; hit testing vs paint agreement under scale and rounded clips; allocations per frame steady and animated; each test failing without its fix.

You may run: cargo test -p gui --lib -- gpu:: clip; GUI_COLD_CHECK=1 for the same (GPU tests need full-access; lavapipe/Metal present).

Final answer: verdict PASS or FAIL, findings ranked important / nit / out-of-scope with class, file:line and a concrete failure scenario. Be concise.
