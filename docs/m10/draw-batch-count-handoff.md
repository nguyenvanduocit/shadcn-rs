# DRAW-BATCH-COUNT handoff (r2 done, ready for verify)

Spec: `docs/research-2026-12-10-gpui-bounds-tree.md`, item T4 DRAW-BATCH-COUNT (D334 T4).
Round 2 follows `docs/m10/review-draw-batch-count-r1-findings.md` (D1-D5 and the NITs).
`tools/check.sh <claimed paths>` exits 0 (2026-12-11). Its verdict line `vega -/100 ... file none` is printed
but does not fail the run, and this task changes no pixels.

Claimed paths (merge these): `crates/gui/src/gpu/batch.rs`, `crates/gui/src/gpu/frame.rs`,
`crates/gui/src/gpu/mod.rs`, `crates/gui/src/scene.rs`, `crates/gui/src/chunk/runtime.rs`,
`crates/shadcn/tests/draw_batch_measure.rs`, `tools/measures.txt`, `docs/failure-classes.md`, `docs/api/gui.txt`.

## r2 changes

- **D1: count where the call is issued.**
  - `gpu::batch::Calls` (ops, draws, pipelines, binds) is the encoder's tally type.
  - `DataRuntime::replay` and `issue` return their own `Calls`. An early return counts 0. The frame bind group
    set is counted when it is issued.
  - `encode_pass` adds the replay's calls.
  - The icon coverage mask passes count one draw, one pipeline and one bind each, in the whole-frame total.
  - `submit` returns `Encoded { all, canvas }` and no longer adds into `drawn`. Only `render_scene` stores the
    counts. An overlay, a blit or a capture keeps its calls out of the frame's counts, so nothing carries over.
- **D2: one scope per comparison.**
  - `encode_pass` returns `PassCalls { own, nested }`, so the canvas pass's own calls (`canvas_*`) sit next to
    the whole frame's (`draws`, `pipeline_sets`, `bind_sets`).
  - The harness compares `canvas_ops` with `batch_draws`, both over the canvas pass's parts. It reports the
    whole frame and never divides by it.
  - A fill is a kind of its own each time (`Kind::Fill(u32)`), as the encoder sets its pipeline per fill.
- **D3: bracket the optimum.**
  - `Counts { draws, runs, floor, reached }`.
  - `floor` per stretch between barriers is the larger of the number of kinds and 1 + the switches along the
    overlap chain with the most switches. It is a DP over the overlap DAG in drawn order, O(V+E) given the
    overlaps.
  - `reached` is the old level order, capped at the runs as drawn.
- **D4:** 11 pages. See the MEASURE lines and the decision below.
- **D5:** failure class 45 in `docs/failure-classes.md`.
- **NITs:** the `canvas_*` and `batch_*` fields of `Drawn` are `#[doc(hidden)]`; `batch_bound` is gone.
  `docs/api/gui.txt` was regenerated, and its diff is only the 11 new `Drawn` fields.

## Tests (red first, then green)

`crates/gui/src/gpu/batch.rs` (`cargo test -p gui --lib gpu::batch`): 11 pass, plain and with `GUI_COLD_CHECK=1`.
- `a_legal_three_run_order_is_not_claimed_as_four` (Codex C2): red on the r1 claim (floor = reach): floor 4, should
  be 3.
- `greedy_levels_above_the_optimum_keep_the_floor_at_it` (Claude P2, `[A1,B1,C1,B2,C2]`): red, floor 4, should
  be 3. Green: reached 4, floor 3, optimum 3.
- `floor_and_reach_bracket_the_optimum`: 1,000 seeded frames against the exhaustive optimum.
  - It checks `floor <= optimum <= reached <= runs`.
  - At least 100 frames must reorder lower, at least 900 must have a floor equal to the optimum, and at least
    one must have a reach above the optimum.
  - Red on the r1 claim: `floor 5 above the optimum 4`.
- Broken variants caught by the referee:
  - `the_referee_catches_a_measure_that_ignores_overlap`
  - `the_referee_catches_a_measure_that_moves_draws_across_a_barrier`
  - `the_referee_catches_a_floor_that_is_the_reach` (D3's variant)
- `adjacent_fills_are_a_run_each`.
- `an_overlay_keeps_its_calls_out_of_the_frames`: red with the overlay adding into `drawn` (left (2,1,2), right
  (1,1,2)).

`crates/shadcn/tests/draw_batch_measure.rs`: the 2 tests pass plain and with the flag on, and the harness passes
plain and with `GUI_COLD_CHECK=1` (counts identical).
- `a_chart_counts_the_calls_its_replay_issues` (Claude I1, Codex C1): red with r1's replay counting (`pipelines 0
  binds 0`).
- `a_layered_page_compares_counts_over_one_scope` (Claude I2): red with r1's single scope (`draws 3 canvas_draws
  3`). With `GUI_DRAW_BOUND=1` it checks `canvas_ops == batch_draws`. With the flag off it checks that the measure
  is all 0.

## MEASURE (`GUI_DRAW_BOUND=1`, plain = cold)

```
DRAW-BATCH-MEASURE base: chunks 66 draws 1 pipelines 1 binds 2 canvas_ops 1 canvas_draws 1 canvas_pipelines 1 canvas_binds 2 runs 1 floor 1 reached 1 runs_per_floor_x100 100 runs_per_reached_x100 100
DRAW-BATCH-MEASURE table: chunks 76 draws 1 pipelines 1 binds 2 canvas_ops 1 canvas_draws 1 canvas_pipelines 1 canvas_binds 2 runs 1 floor 1 reached 1 runs_per_floor_x100 100 runs_per_reached_x100 100
DRAW-BATCH-MEASURE chart: chunks 1 draws 2 pipelines 2 binds 4 canvas_ops 2 canvas_draws 2 canvas_pipelines 2 canvas_binds 4 runs 2 floor 2 reached 2 runs_per_floor_x100 100 runs_per_reached_x100 100
DRAW-BATCH-MEASURE menu: chunks 10 draws 2 pipelines 1 binds 2 canvas_ops 2 canvas_draws 2 canvas_pipelines 1 canvas_binds 2 runs 1 floor 1 reached 1 runs_per_floor_x100 100 runs_per_reached_x100 100
DRAW-BATCH-MEASURE apart: chunks 4 draws 4 pipelines 4 binds 6 canvas_ops 4 canvas_draws 4 canvas_pipelines 4 canvas_binds 6 runs 4 floor 2 reached 2 runs_per_floor_x100 200 runs_per_reached_x100 200
DRAW-BATCH-MEASURE mixed: chunks 9 draws 7 pipelines 7 binds 10 canvas_ops 6 canvas_draws 6 canvas_pipelines 6 canvas_binds 9 runs 6 floor 2 reached 4 runs_per_floor_x100 300 runs_per_reached_x100 150
DRAW-BATCH-MEASURE card: chunks 14 draws 1 pipelines 1 binds 2 canvas_ops 1 canvas_draws 1 canvas_pipelines 1 canvas_binds 2 runs 1 floor 1 reached 1 runs_per_floor_x100 100 runs_per_reached_x100 100
DRAW-BATCH-MEASURE alert: chunks 12 draws 9 pipelines 9 binds 10 canvas_ops 1 canvas_draws 1 canvas_pipelines 1 canvas_binds 2 runs 1 floor 1 reached 1 runs_per_floor_x100 100 runs_per_reached_x100 100
DRAW-BATCH-MEASURE avatar: chunks 13 draws 10 pipelines 1 binds 11 canvas_ops 10 canvas_draws 10 canvas_pipelines 1 canvas_binds 11 runs 10 floor 10 reached 10 runs_per_floor_x100 100 runs_per_reached_x100 100
DRAW-BATCH-MEASURE layered: chunks 6 draws 3 pipelines 2 binds 5 canvas_ops 2 canvas_draws 2 canvas_pipelines 1 canvas_binds 3 runs 2 floor 2 reached 2 runs_per_floor_x100 100 runs_per_reached_x100 100
DRAW-BATCH-MEASURE backdrop: chunks 42 draws 3 pipelines 2 binds 5 canvas_ops 3 canvas_draws 3 canvas_pipelines 2 canvas_binds 5 runs 3 floor 3 reached 3 runs_per_floor_x100 100 runs_per_reached_x100 100
DRAW-BATCH-MEASURE most: runs_per_floor_x100 300
```

The pages are the docs pages' compositions, rebuilt in the harness because the docs example's pages are not
reachable from a test:
- card (login card), alert (three alerts with icons), avatar (pictures and a group)
- layered (a group at opacity 0.5), backdrop (a blur sheet over stripes and text), chart (a data chunk)
- the reviewers' apart (fills under 140 px curve glyphs) and mixed (140 px curve text, atlas text and icons)
- base, table and menu from r1

## Reordering decision

- **The upper bound.** Over the 11 pages, the most reordering could gain is runs/floor = 3.0x, on `mixed` (6
  runs, floor 2). `apart` follows at 2.0x (4 runs, floor 2). Every other page is at 1.0x.
- **What the peers' order reaches.** The level order of Skia's brute-force manager and Zed's BoundsTree
  reaches 1.5x on `mixed` (reached 4) and 2.0x on `apart`.
- **The shadcn pages gain nothing.** Every shadcn component page (base, table, menu, card, alert, avatar,
  layered, backdrop, chart) is at its floor. Their text and fills already come out as one quads run, or the
  page is split by kinds that cannot merge:
  - `avatar`: each picture is its own bind group, so floor = runs = 10.
  - `chart`: each data replay is its own pipeline.
- **Where the gain is.** Only pages that interleave curve text (above 128 ppem) with atlas quads gain.
- **Input for the owner.** The bound on the gain is 3.0x the canvas runs on synthetic curve-text pages and 1.0x
  on the component pages. The decision on building reordering is not this task's.
- **What stays open.** The level order leaves `mixed` at reached 4 against a floor of 2. A reorderer would need
  a better order than greedy levels to reach the floor.

## Classes skipped

- 1-10, 14-27 and 29-44: the change counts calls and changes no draw, structure, reactivity or timing.
- 13 (quadratic): accepted. The floor, the level order and the pairwise scan run only with `GUI_DRAW_BOUND=1`.
  With the flag off, the layered test checks that the measure is all 0.
- 12: plain and cold counts are identical.
- Covered: 11 (independent referee, three broken variants), 28 (seeded floor/reach vs optimum), 45 (the
  delegation and scope tests above).

## For the verifier

- `SHADCN_RS_AGENT=<you> cargo test -q -p gui --lib gpu::batch`, plain and with `GUI_COLD_CHECK=1`.
- `SHADCN_RS_AGENT=<you> cargo test -q --release --locked -p shadcn --test draw_batch_measure`, with the flag off
  and with `GUI_DRAW_BOUND=1`.
- The MEASURE line from `tools/measures.txt` (unchanged).
- Rerun the reviewers' repros:
  - Codex C2 is `a_legal_three_run_order_is_not_claimed_as_four`.
  - Claude P2 is `greedy_levels_above_the_optimum_keep_the_floor_at_it`.
  - I1 and I2 are the two shadcn tests.
