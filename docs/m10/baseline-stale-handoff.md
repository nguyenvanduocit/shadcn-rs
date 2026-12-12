# BASELINE-STALE handoff (issue 1033, engine lane, cap 3, systemic)

## Goal and invariant
Live layout equals a cold rebuild after every edit (AGENTS.md: "Every step equals a cold rebuild"). The invariant
is owned by the layout engine cache (ADR-0014, ADR-0027).

L2-COUNTS-C's generator found a counterexample. Under a baseline-aligned flex row, an item lands at a stale baseline
after an edit history:
- seed 2000062, step 22: node [0,1] live y 52 vs cold 70;
- seed 2000032, step 11: root scrollable overflow bottom 64 vs 63.

What the issue already establishes:
- It reproduces with `set_whole_ratio_runs(true)`, so it is not caused by the ratio stop.
- It does not reproduce with baseline alignment off.
- It does not reproduce on a fresh build of the pre-edit tree plus the same edit.

So a cached answer from an earlier step keeps an old baseline.

## Start here
- **The red test.** Run `cargo test -p gui --test typed_layout edits_under_a_baseline_row_match_a_cold_rebuild --
  --ignored`; it is red now. Then find the state transition: which cache entry (size answer, layout output, the
  baseline in a `LayoutOutput`) survives an edit that should have dropped or recomputed it.
  - Likely suspects: the first-baseline field of a cached layout output, kept across a height change of the child or
    of the row's cross size.
  - Or a size answer reused for a question whose baseline differs.
  - Read `crates/gui/src/layout/engine/cache.rs` and how `calculate_children_base_lines` (flex.rs) reads the child's
    baseline.
- **Prior art.** Check how Taffy upstream (`references/taffy`) and Blink (`references/chromium`, LayoutNG's
  `NGLayoutResult` and baseline caching: "Baseline" in its cache keys) key a cached result that carries a baseline.
  Search with refx (`refx peers baseline cache -a layout`). Record the rule you adopt and its known edge cases in
  `docs/research-2026-12-12-baseline-cache.md` with file:line.
- **Failure classes.** This is cache staleness (see `docs/failure-classes.md` for the class that covers a cached
  answer outliving its inputs). Write its test red first.

## Fix and gates
1. Fix at the cache, where the invariant is owned. Do not patch the caller.
2. Turn edits back on for baseline-row seeds in `generator_steps`, remove the L2-COUNTS-C "no edits" limit next to
   `RATIO_SEEDS`, and show the generator passes on the four schedules. Add a broken variant (the old cache rule)
   that the generator catches.
3. Gates:
   - `the_bridge_region_scales_by_a_constant_factor` must not get worse;
   - `layout_bench` misses must not rise (record before and after);
   - `score.py --measure` LAYOUT-MEASURE must not regress.
4. Run plain and with `GUI_COLD_CHECK=1`, filtered tests only. Then `tools/check.sh <paths>`.

## Related (not in scope)
- 1031 (a baseline question in the measure protocol, architect).
- 1034 (ratio block height).

## Rules
- Engine lane, cap 3: red tests first; Codex + Claude review.
- Edit/Write only. No git writes, no /tmp.
- Prefix cargo with `SHADCN_RS_AGENT=BASELINE-STALE`.

## Results
(engineer appends here)

### Round 1 (engineer)

**The state transition.** A node whose parent asked it only a final layout at a size the parent fixed is a
relayout boundary (`Node::is_boundary`). A style edit below it reaches it as `Change::Outer`, so it lays out alone
with the parent's question and nothing goes up (`relayout` in `engine/mod.rs`). The parent read more than that
size: the boundary's first baseline, because the parent's own baseline is its first child's and the baseline row
above places its items by it. Instrumented on the two seeds (then reverted), the boundary's baseline moved
40 -> 55, 45 -> 30, 72 -> 77 and 72 -> 90 with its size unchanged, and the parent's answer, built on the old
baseline, stayed. A node that is not a boundary is checked (`verify`), and the check compares the whole final
layout, baselines included. Only the boundary path skipped that comparison (failure class 26).

**Fix, at the cache.**
- `cache::answers_as_before` is the one judgement now. It compares every field of `LayoutOutput` by name, leaving
  out the scrollable overflow, which reaches the parent through the overflow union. `verify` and the boundary path
  both use it.
- `NodeCache::final_answer(input)` returns the final layout the parent used. It is kept past the clear and found
  only for the question it answered.
- A boundary laid out alone now compares its new answer with that one. When they differ, the change goes up the
  way a failed check does.
- Broken variant: `set_boundary_size_only` (testing only) restores the old rule.

Research: `docs/research-2026-12-12-baseline-cache.md`. Flutter `box.dart:2845-2856` has the same hole and closes
it with a blanket rule. Blink `layout_object.cc:1443-1539` has no flex or grid item boundaries. Taffy
`taffy_tree.rs:943-965` dirties every ancestor.

**Failure classes**

| Class | Test | Red before the fix |
|---|---|---|
| 26, a second path to one judgement (a kept answer outliving what the parent read) | `a_boundary_whose_baseline_moves_moves_what_aligns_on_it` | yes, under the old rule (`set_boundary_size_only`): box y 50, cold 60 |
| same, generator seeds | `edits_under_a_baseline_row_match_a_cold_rebuild` (un-ignored) | yes: 2000032 step 11, 2000062 step 22 |
| 11, a referee that shares the path | `the_referees_catch_a_boundary_judged_by_its_size_only` | n/a: the proof. The cold rebuild catches the old rule on the shape, and the generator catches it at seed 2000032 |
| unit | `cache::tests::a_final_answer_is_its_baselines_too_and_not_its_overflow` | n/a |

Skipped classes:
- 1, 2, 3 (panic, re-entry, disposal): the boundary path's unwinding is unchanged, and the change only adds a
  comparison after the run.
- 13 (growth): one `LayoutOutput` clone per boundary laid out alone, and nothing kept.
- 8 and 9 (identity): no identity is involved.

A no-regress check is in the class test. When the label grows below a first child that sets the baseline, the
edit's misses equal the old rule's, so the boundary still stops a change that moves no baseline.

**Generator.** `generator_steps` is removed, and baseline-row seeds (kind 17) get their 24 edits. The
"no edits" limit next to `RATIO_SEEDS` is gone. `typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit`
passes on 300 + 150 + 75 seeds on the four schedules, plain and cold.

**Gates**
- `the_bridge_region_scales_by_a_constant_factor`: passes. It runs on cold builds, so the boundary path does not
  run there.
- `layout_bench 5000`: identical before (old rule, temporary env switch, reverted) and after.
  - Cold: 315,011 / 330,011 calls, 170,007 misses, 60,000 measures, 0 / 56 jobs.
  - One cell changed: 5 calls / 4 misses / 3 measures.
  - One row 20 px taller: 63 / 20 / 3.
- LAYOUT-MEASURE (`overflow_measure`, release): every case equals `docs/m10/measures.tsv` (for example, in-box
  rename 4 calls / 2 misses, same-width rename 2 / 1, escaping shrink 4 / 2 / walk 1, at n = 100, 1000 and 10000).
  `score.py` has no `--only`, so the harness was run directly.
- Tests, plain and `GUI_COLD_CHECK=1`, all green:
  - typed_layout: the 7 tests above, plus `an_in_box_rename_costs_the_same_at_any_row_count` and
    `the_referees_catch_a_ratio_run_that_lays_out_what_it_drops`;
  - gui lib `layout::engine`: 41/41;
  - block, flex_rows, flex_columns, flex_wrap, grid_rows, lay_dirty, layout_measure_count, overflow_measure,
    typed_elements, retained, taffy_fixtures, chrome_layout.
- `tools/check.sh` on the claimed paths: PASS.

### Round 2 (engineer; brief docs/m10/review-baseline-stale-r1-findings.md)

**F1, the kept answer missed after a resize.**
- `NodeCache::final_answer(input, reads)` now matches by `Key::answers_final`. That is the one "same question"
  judgement `get`, `has` and `is_free` now share (class 26).
- So a question the parent asked again in a form the entry answers finds the entry. An example is a parent size
  the child reads nothing of.
- A truly missing answer still goes up.

**F2 and Claude's NIT (issue 1037): the change goes up only as far as the parent read it.**
- `cache::moved` grades what differs: `Nothing`, `Last`, `First` or `Answer` (size, margins, out-of-flow boxes),
  with the scrollable overflow left out. `verify` still counts any difference.
- Each node keeps a `BaselineRead`: which children's first baselines its last final layout read for its own.
  - It is recorded per container the way `ParentUse` records sizes.
  - It resets to every child at each final layout.
  - The algorithm that knows narrows it:
    - `flex.rs`, `row.rs` and `stack.rs`: the one item the flexbox §8.5 rule takes;
    - the grid's fast path: its first item;
    - `typed.rs`: the first in-line child that has a baseline, and the children before it.
  - Block, inline and Taffy's fallback grid keep every child.
- No container reads a child's last baseline: each builds its own from a first, with `Baselines::from_first`.
- A boundary laid out alone handles its result this way:
  - it goes up on `Answer`;
  - on `First`, it sets `baseline_moved`, and its parent, after the job, goes stale only if it read that child;
  - on `Last` or `Nothing`, it stays.

**Broken variant: `set_boundary_whole_answer`.** This is r1's rule exactly: the whole answer, found by its exact
input. `set_boundary_size_only` stays as the pre-1033 rule for the correctness referees.

**Red tests.** `a_boundary_change_goes_up_only_as_far_as_its_parent_read_it` gives (calls, misses) per rule:

| Case | Fix | Before 1033 (size only) | r1 rule (whole answer) |
|---|---|---|---|
| F1: resize 400 → 500, then a same-measure edit, 1,000 fixed siblings (Codex `bs_comparison`) | (2, 1) | (2, 1) | (1002, 2) |
| F2: last baseline 6 → 7, typed row of 1,000 (Codex `bs_last`) | (2, 1) | (2, 1) | (1003, 2) |
| middle row of a 100-row flex column, first baseline 5 → 7 (Claude) | (3, 2) | (3, 2) | (104, 3) |
| the same, 1,000 rows | (3, 2) | (3, 2) | (1004, 3) |

- Live equals cold in every case.
- When the first row's baseline moves, the list reads it, and the change goes up.
- The r1 rule is caught by all four cases. Its F1 and F2 numbers equal Codex's repros.
- Unit test: `cache::tests::a_final_answer_moves_by_what_a_parent_reads_of_it` grades `moved`, and checks that
  `final_answer` is found after a parent-size change and not found for another question.

**Gates (plain and `GUI_COLD_CHECK=1`).**
- The generator `typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit` (300 + 150 + 75 seeds, four
  schedules), the r1 class test, both referee proofs and `the_bridge_region_scales_by_a_constant_factor` pass.
- Also green: `an_in_box_rename_costs_the_same_at_any_row_count`, gui lib `layout::engine` 41/41, and the 12
  layout test files.
- LAYOUT-MEASURE (`overflow_measure`, release) is unchanged against `measures.tsv`.
- `layout_bench 5000` is unchanged:
  - cold: 315,011 / 330,011 calls and 170,007 misses;
  - cell edit: 5 / 4;
  - row 20 px taller: 63 / 20.
- `tools/check.sh` on the claimed paths: PASS.

**Filed.** Issue 1039 (POST-RELEASE, minor): profile attribution's own "unchanged" judgement in `run()`, the third
judgement, is out of scope. The research note has a "Round 2" section, and the ADR-0014 amendment is updated.
