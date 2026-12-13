# LIST-ALLOC-SLUG r1 review (Claude): PASS

Reviewer: Claude subagent a5c2b6abd8705471d. The orchestrator saved this report because the reviewer is read-only.

## What was run

All runs used `SHADCN_RS_AGENT=LIST-ALLOC-SLUG` and were filtered to the named tests.

- **The task's six contract tests:** pass plain and with `GUI_COLD_CHECK=1`. Ten measured row edits under held publications made 0 allocations.
- **`spare_layer_textures_are_let_go_after_a_rest`, `spare_layer_textures_are_returned_once_the_thread_rests` and `class13_list_heap`:** pass.
- **`steady_instr_measure steady_list_hook_counts`, release:** every count is 0.
- **Reviewer snapshot generator** (`repro_las_claude.rs`, deleted afterwards):
  - Setup: 100k rows. A binding outside the list reads `len`, `row_height` and `offset_of`. 60 steps, each running 1 to 4 live operations between passes.
  - Checks after every operation: every read equals the snapshot from the last pass.
  - Check after every frame: the published heights equal the rendered heights.
  - Result: seeds 1–8 plain and seeds 1–4 cold all pass.

## IMPORTANT

None.

## PLAUSIBLE

**P1. Releasing Slug glyphs while idle can take several wakes (class 46, energy).**
- How it happens: `Slugs::age` sets `next` to the earliest remaining due time, and `GpuRenderer::rest` (`gpu/frame.rs` ~3458) returns that. Glyphs last used in different frames keep distinct due times, so the idle compositor wakes once per due time.
- Effect: each wake is bounded and draws no frame (`compositor/thread.rs` ~1493–1535). Class 46 asks for "one wake to let it go".
- Fix: when the renderer first rests, wake once at the latest due time, or at rest start + `KEEP_NS`.
- The repro was not run, because it needs private API inside the `gpu::slug::tests` module.

## NIT

**N1. Test gaps (class 11).**
- No test removes the "second distinct edit freezes" branch of `HeightChanges::before_row` (`outputs.rs`). The generator edit adjusts only one row, and `deferred_publication…` never checks `!is_measured(7)`.
- `class46_capture_reclaims…` judges the arena only by `slugs.bytes()`. It would miss an omitted `bind_groups.slug = None`.
- `class46_slug_survives_fast_frames…` drives only `end_frame()`.

**N2. Incomplete contract-tests line.** Add both `spare_layer_textures_*` rest tests and `class13_list_heap`.

## Out of scope (filed)

**#1135 (PERF-DX, part of the #1134 attribution).** On the real frame path, the first height edit after each frame still copies the sum-tree path.
- Cause: `Coordinates.extents = s.extents.clone()` (`virtual_list.rs:3237`, `:3645`) shares the live root after every measured pass and every plan.
- Measurement: 10k rows, 10 rounds of edit then frame. The first edit costs 8 allocations, so 80 in total.
- The task's 0-allocation fixture has no laid-out window, so it does not exercise this path.

**#1136 (GUI, long-term).** The Slug arena shrinks only when it is empty, so one glyph drawn every frame keeps a burst-grown arena at its peak size. This was true before #1075 as well.

## Failure classes probed

These were probed and are clear unless noted otherwise:
- 2, 3, 4, 12, 13, 23/39, 57, 59.
- 11: see N1.
- 46: see P1.

**GPU release ordering is safe.** wgpu keeps dropped buffers and bind groups alive while submissions still use them, and the code never calls `destroy()`.

## Verdict: PASS
