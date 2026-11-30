[guard:L2 r4] Same base rules as docs/m10/l2-review-brief.md (read-only except one repro file crates/gui/tests/repro_<tag>.rs, deleted at the end; EVIDENCE; USER CODE; TEMPORARY CODE; CLASS; TINY NUMERIC). The tree is committed at 24985d1. `git diff HEAD` is exactly L2 round 4: 15 files. Nobody else is editing gui right now; a CI run is going on GitHub, not locally.

Two jobs (D100):

JOB 1, verify. Re-create YOUR round-3 repro(s) against the current tree, run them, paste the output, and answer FIXED / NOT FIXED / CHANGED. Also say whether the named regression test covers your scenario.
- Codex #1 (CSS row of typed rows, parallel 17/33 measures): tests a_css_row_of_typed_rows_measures_each_child_as_often_in_parallel and work_is_the_same_on_every_schedule.
- Codex #2 (four finite widths accepted): a_region_root_at_four_finite_widths_is_a_fault. NOTE: D095 now allows one more finite width under a CSS ratio, tested by a_region_root_under_a_css_ratio_takes_one_more_finite_width. Judge whether D095 is a sound exception or widens the bound without a cap.
- Claude #1 (2 min-content probes on a root whose width reads its height; ratio leaf and wrap shapes): probe_fault per height (a_fourth_finite_height_measured_or_probed_is_a_fault, a_strict_node_at_a_third_finite_height_is_a_fault), exact row-wrap flag (a_wrap_row_of_text_reads_no_height_for_its_width, the wrap referee and its broken variant).
- Claude plausibles: E1 keys after the clamp (typed::limits used by frame and asked; property tests in typed/tests.rs); release counters.

JOB 2, review the r4 mechanism (the design changed: D091 / ADR-0039, D095, D097, D098, D099). SCOPE:
- speculate() deleted; View::batch (pub(crate)) is the only layout batch, at the base-probe and final loops in row.rs, stack.rs, flex.rs and grid.rs. Each container computes its questions once into reused scratch, and the batch and the loop read it.
- Parallel planning: NodeStyle::plan_jobs / PlanChunk in engine/mod.rs; BoxStyle::plan_parallel in layout/boxstyle.rs with a Send + Sync check. Stack fill plans on the pool only for a blank column of >= 256 items (PLAN_ITEMS, PLAN_CHUNK 64) while a batch runs. child.tight = false moved after the batch.
- typed::limits, the per-kind root_fault and the per-height probe_fault in cache.rs.
- The generator: new kinds, coverage counters, 4 schedules, CSS-ratio children skipped by the harness.
IMPORTANT, inside this scope:
- a box differing from a cold build, or from chrome_layout / taffy_fixtures;
- a question the batch runs that the loop does not ask, or the reverse (wasted or missing work);
- Passes or misses differing across schedules;
- a data race or non-determinism in parallel planning (the order of results, shared scratch, a panic inside a batched child or inside planning);
- allocation on a steady frame;
- a CSS-path performance regression with a measured number;
- a bound the gate fails to enforce, or a cap that grows without limit (D095).
Look especially at:
- grid and flex batches with wrap, min/max and auto rows;
- a batch inside a batch (nested CSS under typed under CSS);
- planning reused across frames after a style edit (stale plan);
- the harness skipping CSS-ratio children (is anything left unchecked that the cold rebuild does not cover?);
- whether each new test fails with its fix removed.
Name the docs/failure-classes.md classes you probed.

You may run: cargo test -p gui --test typed_layout / typed_elements / chrome_layout / taffy_fixtures / flex_rows / flex_columns / flex_wrap / grid_rows / block / retained; cargo test -p gui --lib layout; plain and GUI_COLD_CHECK=1; release builds for the generator. No bench or stress runs; the engineer's numbers are in docs/m10/runs/L2/ and D099.

Final answer:
- JOB 1: FIXED / NOT FIXED / CHANGED for each of your findings, with output.
- JOB 2: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope, each important one with its class, code path, repro code and output.
- Confirm the repro file is deleted. Be concise.
