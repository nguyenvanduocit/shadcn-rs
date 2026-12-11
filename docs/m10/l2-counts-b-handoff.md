# L2-COUNTS-B handoff (issues 95, 96, 99; D105, D095, ADR-0027, ADR-0039; follows L2-COUNTS-A)

Count class of the bridge region (a typed node under CSS): constants D105 made report-only. Fix each with a test that
fails first; the scaling test `the_bridge_region_scales_by_a_constant_factor` (crates/gui/tests/typed_layout.rs)
stays the gate and must not get worse on any shape; boxes equal a cold rebuild (layout generator, seeded, plain and
GUI_COLD_CHECK=1).

## 95 (systemic): a batched answer the cache does not keep
A CSS column of 16 blocks with margin-top 1: a batched block's answer carries its margin (collapsible margins), so
the job's compute does not keep it and the parent's loop runs the block again: 337 misses parallel vs 305
sequential. stack.rs:1254/1271 (batch then ask), engine/mod.rs:1770 (job compute), block.rs:717 (margin answer),
cache.rs:865 (store). Repro: the scaling test's shape 'css column > blocks with margin-top 1 > typed rows' shows
misses/node 3.00 sequential vs 3.67 parallel at n=1000. Fix: do not batch a child whose answer the cache will not
keep (a block in a margin-collapsing context), or make the job's answer cacheable. Gate: misses equal on every
schedule for that shape (schedule invariance, class 4).

## 96 (minor): one key per height
`Passes::record` keeps AtMost(10) and Exact(10) as two keys while `finite_heights` merges them as one height, so 5
probes at 3 heights pass `Bound::Below(3)`. cache.rs:316/337 (record), cache.rs:648 (finite_heights). Repro: a typed
node below a region root asked AtMost(10)/Exact(10) both-sizes and probes at heights 10, 20, 30. Fix: one key per
height in `record`, so the bound counts what it means.

## 99 (minor, PLAUSIBLE): grid batch over-planning
Grid's batch may run cell layouts the loop never asks if `place()` returns None for a cell the batch planned
(grid.rs:1541, 1695-1705): a question the parent never asks (ADR-0039 rule 1). First find a repro (a seeded grid
case in the generator where planned != asked); if none exists after a focused search, close it with the evidence.

Rules: engine lane, cap 3; red tests first; extend the layout generator where a hole is found (with a broken
variant); one writer (D340); Edit/Write only; no git writes, no /tmp; filtered tests only; prefix cargo with
SHADCN_RS_AGENT=L2-COUNTS-B; `tools/check.sh <paths>`; report merge paths and a `contract-tests:` line.

## Results
(engineer appends here)

### r1 (engineer, 2026-12-11)

**95: a size answer is kept with its margins.** Cause: `NodeCache::store` dropped a size answer that carries
margins (Taffy's rule, its cache.rs:320-330: a hit is rebuilt from the size alone). So the answer ran again at every
ask: at the parent's turn after a batch had run it (the issue), and, found once the generator had blocks, at a typed
parent's second ask on every schedule (generator seed 25: `W(U x U) ran 2x` on an empty block under a typed column).
- Fix: a size entry holds `cache::SizeAnswer` (size, top and bottom margin sets, collapse-through), and a hit hands
  them back. `verify` and `same_output` judge the answer whole. What the margins depend on is already in the match:
  the mode (sizing mode and which margins collapse), the parent width where the node's percentages read it, and no
  floats (`compute_against` does not cache under floats). Servo keeps margins with its cached result the same way.
  Peer note: docs/research-2026-12-11-l2-counts-b.md. ADR-0014 "As built" has a bullet.
- Rejected, built first and removed: not batching a question whose answer would be dropped. It needed a predictor
  restating the block algorithm's early returns (block.rs 345-353, 589-606; failure class 26), left the sequential
  reruns, and took parallel work away from blocks.
- Broken variant: `engine::set_drop_margin_answers(true)` (testing only, per thread) restores the old drop.
- Gate: the margin-top shape of `the_bridge_region_scales_by_a_constant_factor` is 3.00 misses/node on all four
  schedules (9,001 misses at n=1000; parallel was 3.67, 11,001). Every other line is identical to before.

**96: one key per height.** `Passes::record` and `answered` key a run by `counted(input)`: the height as `height_of`
has it, so `AtMost(10)` and `Exact(10)` are one key, as `finite_heights` counts them. Probe heights alike. Asked both
at one width, a node now shows `ran 2x` and faults under every bound; before, `Bound::Below(3)` passed it (two
measures, one height). Test `an_at_most_and_a_known_height_of_one_value_are_one_question`, red on HEAD (measures
2, expected 1). Bridge faults stay report-only (D105); the generator reports 0 on 300 seeds.

**99: no repro; closed with evidence.** `place()` returns None only when a cell's final layout brings up an
out-of-flow candidate (grid.rs 1493), and `accept()` takes no grid with a cell whose `subtree_has_positioned()`
(grid.rs 640), before any batch. Test `a_grid_batch_runs_only_the_cells_it_places`: the engine's grid (fixed and
`minmax(0, 1fr)` columns, 40 cells) with a positioned box deep in a cell, from the start and by live edits in and
out, gives the same misses on all four schedules and boxes equal a cold rebuild. Forced by hand (accept's check
removed, reverted): `place` gave up at the positioned cell after the batch, and misses were still 641 on every
schedule, because Taffy's grid, which then runs, asks the cells the same final layouts and finds them cached. So even
the path costs no unasked question.

**Generator (layout, typed_layout.rs).** It had no block, flow root or engine-grid container, so none of the three
issues could arise in it. `blocks()` (its own seeded stream, one CSS seed in two, pinned draws unchanged) turns some
CSS containers into blocks, flow roots or fixed-column grids (`Css::Block`, `FlowRoot`, `FixedGrid`), wraps some
children of rows, columns and CSS containers in a block or flow root with a margin, and inserts empty blocks. Four
new kinds are counted; all occur over 300 seeds ([.., 1022, 566, 34, 7]).
- `work_is_the_same_on_every_schedule` passes; with the broken variant it fails on 11 of 300 seeds
  (`the_schedule_generator_catches_a_batched_answer_the_cache_does_not_keep`). On HEAD's engine (which is that
  variant) it passed before the generator change.
- `typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit` passes plain and cold; with the drop rule it
  faults the strict bound on seed 25.

**Failure classes.**

| Class | Test |
|---|---|
| Schedule invariance (the brief's class 4) | `a_batched_size_answer_with_margins_is_found_at_the_parents_turn` (6 shapes x 60, 200 wide); generator `work_is_the_same_on_every_schedule`; proofs `the_schedule_referee_catches_...` (every shape caught) and `the_schedule_generator_catches_...` (11 seeds) |
| 28, a ratchet looser than its step (the bound counted two keys at one height) | `an_at_most_and_a_known_height_of_one_value_are_one_question`, red on HEAD |
| 26, a second path to one judgement | the predictor was removed; `SizeAnswer::of` is the one definition used by store, `same_output` and `verify` |
| 9, introduced later (live edits) | `a_margin_change_under_a_block_of_the_same_size_moves_what_follows` (live = cold on four schedules); `a_grid_batch_runs_only_the_cells_it_places` (positioned box added and removed live) |
| Each question run once (ADR-0027 counts) | `a_size_answer_with_margins_is_run_once` (shapes on four schedules, 100 generator seeds; proof: with the drop, some seed runs a question twice) |
| 13, growth | an entry is 20 bytes larger, bounded by MEASURE_SLOTS; the allocation tests in typed_layout pass |

Not a proof: `a_margin_change_under_...` also passes with `verify` comparing sizes only. A verified node always
holds its final layout (only `clear` drops it), whose full output carries the margins and is judged after the size
answers. The whole-answer compare is kept because a size answer is now size and margins.

Skipped: 1-3 (no user code runs), 5 (a NaN margin compares unequal, which only relays out), 6-8 and 10 (no setters
or identity), 12 (the switch is a testing-only `[Fresh]` engine local), 14-46 (reactive, dispatch, present, time).

**Measures.**
- `layout_bench 5000`: 170,007 misses, 315,011 / 330,011 calls, 60,000 measures and 8 / 56 jobs, one thread and the
  pool, equal to L2-COUNTS-A's recorded numbers (this workload has no margins).
- One-thread cold instructions, 7 interleaved runs, load 6.1-7.0 (below 10). "Before" is this tree with
  `SizeAnswer` cut to the size alone (temporary edit, reverted; binaries `l2b_before`, `l2b_after` in the agent's
  target dir). Medians 660.0M and 663.0M: x1.0045. Time medians 37.42 and 37.85 ms.
- Tests: typed_layout 76/76 plain and cold before the 99 test was added, that test 1/1 plain and cold, and the
  task's 10 tests again plain and cold after the last edits; gui lib `layout::engine` 38/38 plain and cold.
  block, chrome_layout, flex_columns, flex_rows, flex_wrap, grid_rows, lay_dirty, layout_measure_count,
  overflow_measure, relocate, taffy_fixtures and typed_elements are green plain and cold.
- `tools/check.sh` on the claimed paths: PASS.

### r2 (review r1: Codex FAIL on B1, Claude PASS; findings in review-l2-counts-b-r1-findings.md)

- **B1 (IMPORTANT): fixed.** In r1, `Passes::record` stored the key after `height_of`, so a schedule that asked
  `B(=40 x <=10)` and one that asked `B(=40 x =10)` kept equal `Passes`, and the four-schedule referee could not tell
  them apart (ADR-0039 rule 3). Both record paths (a measure, and a min-content probe) and `answered` now keep
  `Key::of(input)` and `axis_key(..)` exactly as asked. `height_of` is applied only where the budget and the repeat
  rule count:
  - `measures()` counts distinct `counted(key)`;
  - `repeated()` sums the runs per `counted(key)`;
  - `probe_fault` checks `probed_twice()`, which sums probe runs per `height_of` height;
  - `finite_heights` and `cells` already merged the heights.

  Issue 96 still holds: one height asked in two kinds is one measure and a repeat under every bound. Kept repro:
  `two_schedules_that_asked_one_height_in_two_kinds_are_told_apart` covers both measures and probes. It was red
  before the fix (`[B(=40 x =10) -> 10]` on both traces) and is green after. `an_at_most_and_a_known_height_...`
  now also asserts that `questions()` shows both kinds.
- **B2: fixed.** The `repeated()` doc now reads "one height was asked twice ... at the same input, or at one height
  in two kinds". The `Passes` doc says which counts merge the kinds.
- **B3: fixed.** `blocks()` now draws only for seeds at or above `BLOCK_SEEDS` (1,000,000), so every seed below it
  keeps its pre-r1 tree. That holds in release's 1,500 seeds too, which a 300..600 range would not give.
  - `generator_seeds(n)` runs `0..n` plus `n / 2` block seeds; one block seed in two has a CSS tree, so about as
    many block trees as r1 had.
  - `typed_trees_match_...` checks kind coverage over those seeds. `TYPED_FROM=n` with `n >= BLOCK_SEEDS` replays
    a block seed.
  - `work_is_the_same_on_every_schedule` also runs those seeds.
  - The two drop proofs run on block seeds: 150 for the schedule proof, 100 for the run-once test.
- **B4: fixed differently from the suggestion, on purpose.** Copying the stored `SizeAnswer`'s margins into the
  known-height answer would be wrong. A leaf stored at height 0 says `margins_can_collapse_through`
  (leaf.rs:312), but at the known height, which is above zero, it does not. `from_outer_size` is the right answer for
  the two node kinds that take this path, typed containers and leaves (`Node::heights_read`). Both answer zero
  margin sets: typed.rs uses `from_outer_size` and `from_sizes_and_baselines`, and leaf.rs:200 and 310 set ZERO.
  `width_at_known_height` now takes the shortcut only from an entry whose answer is `margin_free()`; an entry that
  carries margins runs instead. Today no node reaches that branch, so no test fails without it. It guards a future
  node kind and has no repro.
- **B5:** accepted as is (see r1).
- `height_of` and `counted` are now testing-only (`cfg(any(test, feature = "testing"))`); a plain debug build has no
  dead code.

**Tests r2**, plain and cold:
- typed_layout 20/20:
  - the two-trace repro and `an_at_most_...`;
  - the D095 bound tests: strict third height, rule-4 probe tests, region-root tests;
  - `work_is_the_same_on_every_schedule`, `typed_trees_match_...` (300 seeds + 150 block seeds) and
    `the_generator_catches_a_broken_model`;
  - `the_seeds_that_found_d086_stay_in_the_bound`;
  - both drop proofs;
  - the six issue-95 and issue-99 tests.
- gui lib `layout::engine` 38/38.
- layout_measure_count 3/3, block 3/3, typed_elements 14/14.

The B1 and B3 changes are debug and testing code only. B4 adds one comparison in the out-of-line
`width_at_known_height`, so the r1 layout_bench counts (no margins) and the instruction numbers stand.
`tools/check.sh` on the claimed paths: PASS.
