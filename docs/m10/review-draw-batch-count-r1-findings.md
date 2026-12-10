# DRAW-BATCH-COUNT r1: merged review (2026-12-11)

Brief: docs/m10/review-draw-batch-count-r1.md. Verdict: **FAIL**. Both reviewers found the same two problems, and each ran a repro.

## Codex (8983b8d1): FAIL. Full report: docs/m10/review-draw-batch-count-r1-codex.md

- **C1, IMPORTANT, class 11.** A one-series chart reports `draws=1 pipelines=0 binds=0`. The encoder counts a data replay as one draw and misses the pipeline and bind-group calls inside it. `frame.rs:3662`, `chunk/runtime.rs:1771`.
- **C2, IMPORTANT, class 28.** A frame whose best legal order has 3 runs reports `runs=4 batches=4`. Moving one disjoint quad reaches the optimum, so a ratio of 1 can hide a gain. `batch.rs:141`.
- The four pages produce only 1-2 runs each. The bound covers only the canvas pass, while the encoder tally covers every pass.

## Claude (reviewer): FAIL (its report, which it could not write itself)

- **I1, IMPORTANT, same as C1.**
  - Path: `encode_pass`'s `Op::Data` branch adds `tally.draws += 1` only. `replay` (`runtime.rs:1764-1775`) sets bind group 0, then each command (`runtime.rs:1718-1758`) sets a pipeline and bind group 1 and draws. An early-return replay still counts 1.
  - Repro output: `chart: draws 2 pipelines 0 binds 0`.
- **I2, IMPORTANT, systemic: the two counters cover different scopes.**
  - `draws` sums every pass (`frame.rs:3444-3448`; backdrop children through `frame.rs:3635`). `batch_*` covers the canvas parts only (`frame.rs:2181-2183`).
  - The harness asserts `counted == draws` (`draw_batch_measure.rs:157`) and divides one by the other. On any page with a layer, backdrop or tile, the assert fails and the ratio is inflated.
  - Repro: an opacity-0.5 group with two overlapping boxes. Output: `draws 2 pipelines 2 binds 4 batch_draws 1 runs 1 bound 1 layers 1`, so the assert fails (left 1, right 2).
- **P1 (long-term).** The four pages cannot support "reordering gains nothing".
  - The reviewer's page `apart` (two boxes, each a fill under a 140 px glyph, 150 px apart) gives `draws 4 runs 4 bound 2`, a 2× gain.
  - `mixed` (curve text, atlas text, icon) gives `runs 7 bound 7`.
- **P2 = C2 (Codex ran it).** Greedy earliest-level placement makes the bound sit above the optimum.
  - Example `[A1, B1, C1, B2, C2]`: the bound gives 4, but the optimum is 3 (A1 B2 B1 C1 C2).
- **NITs:**
  - The icon mask passes' draws (`frame.rs` ~3407-3425) are not counted.
  - `overlay_scene` may add counts to an old frame's totals (`frame.rs:2324`, no reset).
  - Two adjacent Fills would set two pipelines, while the measure counts one run.
  - The `batch_*` fields could be `#[doc(hidden)]`. Regenerate `docs/api/gui.txt` and include it in the merge.
- **Classes that hold:**
  - 11: the referee is independent and catches a bound that is too low.
  - 12: plain and cold runs give the same counts.
  - 13: with `GUI_DRAW_BOUND` unset there is no allocation; the quadratic scan runs only behind the flag.
- **Proposed class:** "A counter that stops at a delegation boundary". Two compared counters must cover the same scope.

## Fix decisions (r2)

- **D1: count where it is issued.**
  - `DataRuntime::replay` (and every helper that issues GPU calls, including the icon mask passes) returns its own tally of draws, pipeline sets and bind sets. `encode_pass` adds it.
  - An early-return replay counts 0.
  - `overlay_scene` resets or keeps its own counts, so totals never carry over between frames.
- **D2: one scope per comparison.**
  - Keep the encoder's canvas-pass tally next to the whole-frame total.
  - The harness compares and divides only numbers taken over the same scope (canvas against canvas).
  - The whole-frame total is reported, not divided.
  - Adjacent Fills count consistently on both sides.
- **D3: bracket the optimum instead of claiming it.** Report two numbers:
  - **`batch_floor`**, a true lower bound. The suggested rule:
    - Count kind changes along the longest dependency chain of the overlap DAG, plus one.
    - Take the max of that and any other provable floor.
    - This is O(V+E).
  - **`batch_reached`**, a count that a legal order actually reaches. That is the current greedy level order, capped at the runs as drawn.

  The referee (exhaustive search on small frames) must check `floor <= optimum <= reached` on every seeded frame.
  - Add C2 and P2's `[A1,B1,C1,B2,C2]` as tests.
  - Add a broken variant that claims floor = reached, and show that it is caught.
  - The reordering decision then reads: the gain is at most runs/floor, and at least runs/reached.
- **D4: realistic pages.** Measure on verdict demos that the renderer draws with several kinds: icons, images, curve and atlas text, data chunks, an opacity layer and a backdrop. Pick 6 or more from `crates/shadcn/verdict` (or mount the docs pages), and include the reviewer's `apart` and `mixed`.
  - Print `runs`, `floor` and `reached` for each page in the MEASURE line.
  - The decision note (a short section appended to the handoff) states the max runs/floor seen.
- **D5:** add failure class 45, "a counter that stops at a delegation boundary, or two compared counters over different scopes", to `docs/failure-classes.md`, with I1 and I2 as the examples. Class 44 is added by PLOT-HOVER-SCALE r2. Add 45 after it.
- **NITs:**
  - Mark the `batch_*` fields `#[doc(hidden)]`.
  - Regenerate `docs/api/gui.txt` with `python3 tools/public_api.py --write`, and include it in the merge paths.
