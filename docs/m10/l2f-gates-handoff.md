# L2F-GATES handoff (engine lane, cap 3)

**Task:** L2F-GATES, the first of the architect's L2F split.
- **Issues:** 101, 1027, 1031. Card: `.kanban/tasks/T-045-l2f.md`.
- **Canonical:** D397, D398 and D399, in `docs/decisions.tsv`. They take precedence over D095 and D105 where they
  differ.
- **Context:**
  - ADR-0027, its Counts section.
  - `docs/m10/l2-counts-c-seedscan.txt` (seed-scan list).
  - `docs/m10/l2-counts-c-handoff.md` (the 1031 repros).
  - `docs/m10/review-l2-counts-c-r1-codex.md` (the wrap repro).

## What to build

**D397, for #1027: replace the fixed width and height counts.**
- Drop D095 rule 2's fixed finite-width count, and rule 4's fixed finite-height count, for region roots and the
  nodes below them.
- `check_passes` enforces these instead:
  - (a) no question repeats within a pass;
  - (b) at most 1 W and 1 B per (width, height) cell;
  - (c) a tripwire, `ROOT_FINITE_CEILING = 8` distinct finite widths and 8 distinct finite heights, at a region root
    or below it.
- Rules that stay as they are:
  - D095 rule 1 (strict 2/once/1/0);
  - rule 3's `Below(R)`, anchored to the root (D085);
  - rule 5, KEPT.
- Extend the scaling test with the seed-scan chain shapes:
  - a grid with auto or fr tracks over flex chains;
  - flex-only chains 3 deep;
  - a CSS ratio above;
  - wraps.
- The gate stays x1.5 per node from 10 to 1000 siblings, and from 2 to 20 levels.
- Add no new cache rule.

**D398, for #1031: a bounded exception.**
- A child of a CSS flex row may be laid out at most twice in one pass if both hold:
  - it is baseline-aligned, through `align-items` or `align-self` baseline;
  - its layout reads the row's height, through a percentage height or a ratio.
- Identify such a node by its structure. Every other node keeps 1.
- Add the generator cases that are missing today:
  - a wrap with two baseline items on one line;
  - the non-wrap row of the repro.
- Broken variant: widen the exemption to every child of a baseline row. A seed where a child that does not read the
  height is laid out twice must catch it.
- ADR-0027's "What keeps CSS" row for baseline alignment records the exception.

**D399, for #101: deterministic gates come back.**
- (1) `check_passes` faults fail the typed-layout generator again. `check_passes_split` becomes diagnostic only.
- (2) G4: `Passes` and misses are identical on all four schedules, for every generated tree and every edit step.
- (3) G1(a) as a ratchet: the `layout_bench` cold 5000-row table must stay at or below 170,007 misses on both
  schedules.
  - Register it as a `<NAME>-MEASURE` harness in `tools/measures.txt`, so `score.py --measure` enforces that the
    number never rises.
  - `tools/score.py` has uncommitted edits from someone else. Do not commit it. If the harness needs a `score.py`
    change, tell me first.
- (4) The scaling test stays, extended as D397 says.
- Timing gates (G1(b)–(e), G2, G3) are not part of this task; they go to performance-dx-lead.
- Issues 87 and 93 are closed by D399. I close them; you do not.

**ADR-0027 Counts.** Amend it per D397. The number of distinct widths above a typed root is set by the CSS
algorithms. The guarantee is constant work per node, with every question asked once.

## How (engine lane)
- **Peer research.** It is already in ADR-0027, D095 and the L2-COUNTS research notes, so no new note is needed.
  Cite those notes in the handoff.
- **Order of work.**
  - Write the gate changes first.
  - Show each new gate catches a broken variant:
    - one that repeats a question;
    - one that breaks the cell limit;
    - one that passes the tripwire;
    - the widened baseline exemption.
  - Show the generator passes on HEAD's engine with the strict gates on.
  - If a seed fails a strict gate, that is a real finding. Report it with the seed. Do not loosen the gate.
- **Rules.**
  - Edit only with Edit/Write.
  - No git writes and no /tmp.
  - Prefix cargo with `SHADCN_RS_AGENT=L2F-GATES`.
  - Filtered tests only, run plain and with `GUI_COLD_CHECK=1`.
  - Keep the tree compiling.
  - Run `tools/check.sh <your paths>` before you hand back.
- **Claimed paths:**
  - `crates/gui/src/layout/engine`
  - `crates/gui/tests/typed_layout.rs`
  - `tools/measures.txt`
  - `crates/gui/benches` or wherever `layout_bench` lives (self-claim it once found)
  - ADR-0027
  - this handoff
- **Handback.** Append "Round 1 (engineer)" here, with:
  - a table of each gate, its test and the broken variant caught;
  - the results;
  - the merge paths;
  - a `contract-tests:` line.
- Do not request the merge.

## Round 1 (engineer)

Peer research: ADR-0027 "Counts (L2)" and its amendments, D095, `docs/m10/l2-counts-c-seedscan.txt`,
`docs/m10/l2-counts-c-handoff.md` (no new note, as the brief says).

**Gates, tests and broken variants.**

| Gate | Where | Test | Broken variant caught |
| --- | --- | --- | --- |
| D397 (a) no repeat | `Passes::fault_within` (`repeated`, `probed_twice`) | `the_generator_catches_a_question_run_twice`; hand-fed in `a_fifth_distinct_measure_is_reported`, `a_ninth_finite_height_measured_or_probed_is_a_fault` | `set_drop_margin_answers`: the generator's gate fails a block seed with "(one run twice)"; the seed passes on the engine as built |
| D397 (b) cell limit, root and below | `Passes::bridge_fault` (`crowded`) | `the_cell_limit_catches_a_second_question_of_one_kind_in_a_cell` | a hand-fed trace with `W(<=24)` and `W(=24)` (and, where the width reads no height, a width alone at one width and two heights) |
| D397 (c) tripwire, 8 finite widths and 8 finite heights | `Passes::bridge_fault`, `ROOT_FINITE_CEILING` | `the_tripwire_catches_a_ninth_finite_width`, `a_ninth_finite_height_measured_or_probed_is_a_fault` | a hand-fed ninth finite width and a ninth finite height, at a root and below it |
| D398 exemption, structural | `typed::relaid_by_baseline`, `check_passes` layouts per node | `a_baseline_item_that_reads_the_rows_height_is_laid_out_at_most_twice` (1031's two repros, 50% first and last: [2, 1] layouts, four schedules, `same_work`), `the_gate_catches_a_baseline_row_item_d398_does_not_exempt_laid_out_twice` | `set_wide_baseline_exemption` (exempt every item of a baseline row) with `set_whole_ratio_runs`: the 50% item off its baseline is caught by the narrow gate, passed by the widened one. See note B |
| D399 (1) `check_passes` fails the generator | `run_traced`'s check | `typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit` | all of the above through the generator; `the_referees_catch_a_ratio_run_that_lays_out_what_it_drops` |
| D399 (2) G4 every tree and every step | `four_schedules` | the generator (now runs all four schedules per seed and compares each step's misses and per-node `Passes`) | `the_generator_catches_work_that_differs_between_schedules`: `set_drop_margin_answers`, seed 1000000 cold, node 58 `B(<=118 x U)` ran 4x in parallel against 2x sequential |
| D399 (3) G1(a) ratchet | `layout_bench 5000 measure`, `tools/measures.txt` | `score.py --measure --only LAYOUT-BENCH`: 2 cases, 0 regress; `layout_misses` 170,007 on both schedules (baseline rows written to `docs/m10/measures.tsv`) | `layout_misses` is an EXACT key in `score.py` (a rise is a REGRESS); the harness also exits 1 past 170,007 or when the schedules differ. No engine variant was run through it |
| D397 (d) scaling | `the_bridge_region_scales_by_a_constant_factor` | plus `scan_shapes()` (5 wide shapes, 10 vs 1000) and `scan_chains()` (5 CSS levels of the depth chains, both orders, 2 vs 20) | (the old `speculate` reasoning; no new variant) |

`check_passes` now also holds one layout for every CSS node under a CSS parent (it was the generator's separate
`laid_out_twice`, which is gone), so D398's exemption lives in one place. The tree's root is not held: it is laid
out by each pass its caller runs (`the_pass_gate_catches_a_second_layout`, `two_widths_clamped_to_one_max_are_one_question`).
`Bound::RegionRoot` has no `ratio` any more; `FINITE_WIDTHS` is gone; `PROBES` keeps 10 heights so the tripwire is
seen. The generator gains `baseline_rows` (seeds from 3,000,000, `n / 4` of them) and kinds 17 and 18 (a baseline
wrap with two items or more and a 50% one; a one-line baseline row with no ratio and a 50% child), both seen
(98 and 111 over 300 seeds). `TYPED_ALL=1` lists every failing seed.

**Results (HEAD's engine, strict gates on).** Two tests are red, and both are findings, not loosened.
- **Finding A, issue 1084 (D398's bound is exceeded).** `TYPED_ALL=1`: 31 of 600 seeds fail, all in baseline
  rows: ratio seed 2000009 and 30 of the 75 `baseline_rows` seeds (3000000, 01, 02 step 6, 08 step 18, 09, 10,
  11 step 10, 12 step 12, 13, 14 step 11, 21, 25, 28, 30, 35, 40, 42, 43, 47, 49, 50, 52, 55, 56, 57, 58, 61, 63,
  64, 70; `docs/m10/l2f-gates-r1-generator.log`). The rest of the seeds (0-299, the block and ratio seeds) pass every gate
  with edits, and G4 at every step. Three kinds:
  1. *The subtree of an exempt item is laid out with it.* A node below a 50% baseline item is laid out twice
     (seed 3000001 `[0, 1, 1, 0]`, a typed stack below it; 3000009, 3000042, 3000055-3000058).
  2. *Nested baseline rows multiply.* An item is laid out 3 or 4 times (3000028 `FlexRow > Row > RowWrap > FlexColumn`
     4x; 3000008, 3000021, 3000025, 3000035, 3000040, 3000043, 3000050, 3000052, 3000063, 3000070). With k nested
     baseline rows this looks like 2^k.
  3. *A repeat and a crowded cell at a 50% child.* Seed 2000009 cold (`FlexColumn > Block > FlexRow(baseline,
     ratio 4) > Column`): `[0, 0, 1]` asked `W(U x =15)` under two keys and probed `M(min x =15)` twice; 3000011
     step 10 the same at height 0.
  D398's revisit clause names this ("the bound is exceeded"). For the architect.
- **Finding B, issue 1085 (scaling gate on two seed-scan chains), all four schedules.**
  - `css > typed > ...` chain whose CSS levels are `flex column with aspect-ratio > flex column`: misses/node 3.17
    at depth 2, 6.05 at 8, 6.92 at 20, 7.30 at 24: x2.19 from 2 to 20 (measures x1.58). It keeps growing.
  - `typed > css > ...` chain of `flex column > flex row > flex column`: 3.71 to 5.79 (x1.56). It levels off near
    5.2-5.8 from depth 8. Depth 2's fixed cost is the low end.
  - The other 8 chain and 5 wide seed-scan cases stay within x1.5 (worst x1.37).
  - The issue's title says 2.92 at depth 2 for the ratio chain. The measured number is 3.17.
- **Note B (referee that lost its catch).** Under D398, `the_referees_catch_a_ratio_run_that_lays_out_what_it_drops`'s
  baseline-row shape lost its catch: the only node `set_whole_ratio_runs` laid out twice there was the exempt 50%
  item. A probe found a node it lays out twice that D398 does not exempt: a 50% item aligned to the start, off its
  baseline. The shape is now `baseline_row_with_a_start_item`, and the referee catches it again (generator
  baseline seeds too). No broken variant was found that lays out twice an item on its baseline that reads no
  height. The 60-tall item, typed or CSS, keeps one layout under the whole run because its input does not change.
  So the widened-exemption proof is on the baseline clause. The reads-height clause is held by the [2, 1] check in
  `a_baseline_item_that_reads_the_rows_height_is_laid_out_at_most_twice`.

**Runs** (debug, plain and `GUI_COLD_CHECK=1`): typed_layout 88 pass, 2 fail (the two findings), 1 ignored (the
seed scan); chrome_layout 6/6; k4d_gate 9/9; gui lib `layout::engine` 41/41. `score.py --measure --only
LAYOUT-BENCH`: PASS. `tools/check.sh` on the merge paths: every step passes but the scoreboard's `verdict vega -/100
FAIL, file none`. No verdict file exists in this tree. That is not from these paths.

**Merge paths:** `crates/gui/src/layout/engine/cache.rs`, `crates/gui/src/layout/engine/typed.rs`,
`crates/gui/src/layout/engine/mod.rs`, `crates/gui/tests/typed_layout.rs`, `crates/gui/examples/layout_bench.rs`,
`tools/measures.txt`, `docs/adr/0027-a-typed-container-lays-out-in-one-pass.md`, `docs/m10/l2f-gates-handoff.md`,
`docs/m10/measures.tsv` (the four LAYOUT-BENCH baseline rows score.py appended).

contract-tests: typed_layout::{typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit (RED: 1084),
the_bridge_region_scales_by_a_constant_factor (RED: 1085), the_tripwire_catches_a_ninth_finite_width,
a_ninth_finite_height_measured_or_probed_is_a_fault, the_cell_limit_catches_a_second_question_of_one_kind_in_a_cell,
a_fifth_distinct_measure_is_reported, a_baseline_item_that_reads_the_rows_height_is_laid_out_at_most_twice,
the_gate_catches_a_baseline_row_item_d398_does_not_exempt_laid_out_twice, the_generator_catches_a_question_run_twice,
the_generator_catches_work_that_differs_between_schedules, the_referees_catch_a_ratio_run_that_lays_out_what_it_drops,
the_pass_gate_catches_a_second_layout, two_widths_clamped_to_one_max_are_one_question} plain and cold (88/90, 1
ignored); chrome_layout 6/6, k4d_gate 9/9, gui lib layout::engine 41/41 plain and cold; LAYOUT-BENCH-MEASURE
layout_misses 170007 sequential and parallel (D397, D398, D399; issues 101, 1027, 1031; 1084, 1085 filed)

## Round 1, after D402 and D403 (engineer)

- **D403, the scaling gate's depth half.** `depth_tail` judges each depth chain in its tail: misses per node and
  measures per node at depth 24 must each be at most `TAIL = 1.05` times their value at depth 12. The 2-to-20 ratio
  is still printed on each line, not gated. The wide half (10 vs 1,000 siblings, x1.5) is unchanged. The chains
  gated are the flex column and the seed scan's four CSS levels, both orders, on the four schedules. Worst tail:
  x1.03 for misses (fr grid > flex row > flex column; row-wrap css-first), x0.99 for measures. The typed-first
  "flex column > flex row > flex column" chain is 5.57 -> 5.70 misses a node (x1.02) and passes.
  `the_bridge_region_scales_by_a_constant_factor` is green.
- **#1085, ignored.** `issue_1085_a_css_ratio_chain_keeps_constant_work_per_node_in_depth` (`#[ignore = "issue
  1085: ... (L2F-RATIO-DEPTH, D403)"]`) runs `depth_tail` on "flex column with aspect-ratio > flex column". Run with
  `--ignored`, it is red: past x1.05.
- **#1084, ignored.** `ISSUE_1084_SEEDS` holds the 31 seeds of the `TYPED_ALL` log (2000009, 3000000-3000002,
  3000008-3000014, 3000021, 3000025, 3000028, 3000030, 3000035, 3000040, 3000042, 3000043, 3000047, 3000049,
  3000050, 3000052, 3000055-3000058, 3000061, 3000063, 3000064, 3000070). The generator skips exactly those and no
  others. `issue_1084_baseline_rows_lay_each_node_out_once` (`#[ignore = "issue 1084: ... (L2F-BASELINE, D402)"]`)
  runs them with every gate, and with `--ignored` it is red: 3 or 4 layouts against 2 allowed, and baseline items'
  descendants laid out twice. Every other seed passes every strict gate, including G4. The boundary referee
  (`the_referees_catch_a_boundary_judged_by_its_size_only`) excludes the same list.
- **D402.** It supersedes D398's bound of two. The structural exemption (`typed::relaid_by_baseline`, two layouts
  for a baseline item that reads the row's height) stays in `check_passes` until L2F-BASELINE replaces it with one
  layout per pass. The function's doc and ADR-0027 say so. The 1031 test
  (`a_baseline_item_that_reads_the_rows_height_is_laid_out_at_most_twice`) stays green as it is.
- **`verdict vega -/100 FAIL, file none`.** It does not block. `tools/check.sh` printed it and exited 0 ("check:
  PASS"). The earlier exit 1 came from rustfmt diffs in `typed_layout.rs`, which are now fixed by hand. The
  generic-edge `LOWER` rows (app.rs, holder.rs, window.rs) are advisory, with 0 violations, and they are not in
  these paths.

**Runs** (debug, plain and `GUI_COLD_CHECK=1`):
- typed_layout: 90 pass, 0 fail, 3 ignored (the seed scan, 1084, 1085).
- The ignored 1084 and 1085 tests, run with `--ignored`: both red, as filed.
- chrome_layout: 6/6.
- gui lib `layout::engine`: 41/41.
- `tools/check.sh` on the merge paths: PASS, exit 0.

**Merge paths:** as above.

contract-tests: typed_layout::{typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit,
the_bridge_region_scales_by_a_constant_factor, the_tripwire_catches_a_ninth_finite_width,
a_ninth_finite_height_measured_or_probed_is_a_fault, the_cell_limit_catches_a_second_question_of_one_kind_in_a_cell,
a_fifth_distinct_measure_is_reported, a_baseline_item_that_reads_the_rows_height_is_laid_out_at_most_twice,
the_gate_catches_a_baseline_row_item_d398_does_not_exempt_laid_out_twice, the_generator_catches_a_question_run_twice,
the_generator_catches_work_that_differs_between_schedules, the_referees_catch_a_ratio_run_that_lays_out_what_it_drops,
the_referees_catch_a_boundary_judged_by_its_size_only, the_pass_gate_catches_a_second_layout,
two_widths_clamped_to_one_max_are_one_question} plain and cold (typed_layout 90/90, 3 ignored:
issue_1084_baseline_rows_lay_each_node_out_once and issue_1085_a_css_ratio_chain_keeps_constant_work_per_node_in_depth
red with --ignored); chrome_layout 6/6 and gui lib layout::engine 41/41 plain and cold; LAYOUT-BENCH-MEASURE
layout_misses 170007 sequential and parallel (D397, D398, D399, D402, D403; issues 101, 1027, 1031; 1084 ->
L2F-BASELINE, 1085 -> L2F-RATIO-DEPTH)

## Round 2 (engineer)

Fixes for review r1: Codex FAIL with findings 1-4, Claude PASS with NITs 1-4.

1. **The 1084 seeds keep every check (Codex 1, Claude NIT 1).**
   - **What changed.** The generator no longer drops the 31 seeds. It runs them on the four schedules with every
     check: the cold rebuild, overflow, the model, slots, boxes across schedules, G4, and the pass bound.
   - **What is waived.** The pass bound is relaxed only on the nodes of a baseline flex row's items
     (`in_a_baseline_item`: an item of a CSS `FlexRow` or `RowWrap` with `baseline`, and its subtree). On those
     nodes, the layout count and the questions a second layout asks again (D397 (a) and (b)) are not judged.
     The finite-width and finite-height counts, the tripwire and the strict bounds still hold there, and every
     rule holds on every other node.
   - **How it is built.** `Judge::Waive1084` calls `check_passes_waiving`, which calls `Passes::fault_relaid`.
   - **Why the waiver also covers (a) and (b).** Waiving the layout count alone left three seeds red: 2000009,
     3000011 and 3000021. On each, a typed node inside a baseline item asks one question twice, for example
     `W(U x =15)` twice and `M(min x =15)` run twice on 2000009 `[0, 0, 1]`. The relayout clears the node's
     cache between the baseline pass and the final layout. That is the 1084 mechanism, and the const's doc
     already named it.
   - **Run of the one seed.** `TYPED_FROM=2000009 TYPED_SEEDS=2000010` now prints "1 seeds on 4 schedules, 24
     steps, every check; 1 of issue 1084's ... waived" and runs for 0.16 s (it was 0.00 s).
   - **Proof (`issue_1084s_seeds_keep_every_check_but_the_waived_count`).** On the engine as built, all 31
     seeds pass under the waiver, sequential. Under `set_boundary_size_only`, seed 3000000 step 19 is caught by
     the cold rebuild: box 138, y 225 live against 257.5 cold. The ignored
     `issue_1084_baseline_rows_lay_each_node_out_once` still runs the 31 seeds with no waiver and is red.
2. **Out-of-flow children (Codex 2).**
   - **The fix.** `relaid_by_baseline` now names in-flow items only. A child that is out of flow or
     `display: none` is not exempt, matching `flex::generate_anonymous_flex_items`, which skips them.
   - **Test (`an_out_of_flow_child_of_a_baseline_row_is_held_to_one_layout`).** In one pass, the engine as built
     lays the absolute child out once on the four schedules. Over two passes at widths 400 then 300, its
     counters run on while its in-flow siblings' counters start again ([1, 1, 2]). The gate now names it as
     "2 layouts (1 allowed)". Before the fix the test was red: the exemption accepted it with no fault.
   - **What this does not show.** I found no single-pass shape in which the engine lays an absolute child out
     twice. That covers alone, under a column, unsized under a column and nested, with and without
     `set_whole_ratio_runs`. Codex's PoC was most likely the two-pass case.
   - **Filed.** The counters running on across passes is issue 1087 (L2F-BASELINE, minor).
3. **Typed-first ratio chain back in the gate (Codex 3, Claude NIT 3).** The scaling test gates "flex column
   with aspect-ratio > flex column" typed first. The ignored 1085 test runs it CSS first only.
4. **`MinContent` is not a finite height (Codex 4).**
   - **The fix.** `Passes::finite_heights` counts only a known or at-most size.
   - **Test (`a_min_content_height_is_not_a_finite_height`).** Eight finite heights plus a probe and a measure at
     the min-content height pass. A ninth finite height is still caught.
   - **Red before the fix.** It reported "9 finite heights", the Codex repro.
   - **Widths.** Measures never key a min-content width; `record` takes those as probes.
5. **The tree root, and (a) for CSS under CSS (Claude NIT 3).**
   - **Root, restored where it is sound.** `check_passes` leaves the tree root to its caller, because each
     `compute_root` lays it out again and hand tests run several passes. The generator's `check`, which judges
     single-pass cold trees, holds the root to one layout ("[]: n layouts (1 allowed): the root"). The full
     generator passes with it.
   - **(a) for a CSS node under a CSS parent: not sound, not restored.** Turned on, it failed 22 seeds the
     engine answers right: 14 plain ones (16, 55, 59, 87, 100, ...), the block seeds 1000000, 1000093 and
     1000107, the ratio seed 2000057, and 3000008, 3000042-3000044. The count merges questions that a CSS
     algorithm asks separately: `H(U x U)` against `H(U x min)` (max-content against min-content available
     height), and a probe at `<=30` against one at `=30`. Those merges are D397's and issue 96's typed rule:
     one height in two kinds is one question. The `walk` comment and ADR-0027 say so.
6. **ADR-0027 wording (Claude NIT 4).**
   - The "What keeps CSS" baseline row now says D402 supersedes D398's bound.
   - The (d) bullet points at D403's tail rule.
   - The D398 bullet names in-flow items, the root and CSS-under-CSS (a).
   - The D402 bullet describes the waiver.
   - (c) says a min- or max-content height is not counted.
7. **Cell limit (b) on an engine variant (Claude NIT 2, optional).** `the_generator_catches_a_question_run_twice`
   now requires both (a) "(one run twice)" and (b) "(a second question of one kind at ...)" under
   `set_drop_margin_answers`. Both catch seed 1000000 `[0, 0, 6, 0]`: `B(=100 x U)` run twice. The two rules
   fire on the same exact repeat. A variant that trips (b) alone, by asking two kinds at one width, was not
   built.

**Runs** (debug, plain and `GUI_COLD_CHECK=1`):
- **typed_layout:** 93 pass, 0 fail, 3 ignored.
- **Generator:** with `TYPED_ALL=1`, 0 seeds fail, the 31 included.
- **The two ignored issue tests** (1084, 1085), run with `--ignored`: red, as filed.
- **gui lib `layout::engine`:** 41/41.
- **chrome_layout:** 5/6. The one failure, `layout_matches_chrome`, is the `scroll_descendant` fixture:
  "gui scrolls [0, 0], Chrome [110, 0]". That fixture is new and untracked, and belongs to the paused
  SCROLL-OVERFLOW-RANGE task, whose `place.rs` fix is not in yet. It is not from these paths. The
  `check_passes` walk in chrome_layout passes.
- **`tools/check.sh`** on the merge paths: PASS, exit 0, after the rustfmt diffs were fixed by hand.
- **Logs:** `docs/m10/l2f-gates-r2-{generator,typed,check}.log`.

**Merge paths:** `crates/gui/src/layout/engine/cache.rs`, `crates/gui/src/layout/engine/typed.rs`,
`crates/gui/src/layout/engine/mod.rs`, `crates/gui/tests/typed_layout.rs`, `crates/gui/examples/layout_bench.rs`,
`tools/measures.txt`, `docs/adr/0027-a-typed-container-lays-out-in-one-pass.md`, `docs/m10/l2f-gates-handoff.md`,
`docs/m10/measures.tsv`.

contract-tests: typed_layout::{typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit,
issue_1084s_seeds_keep_every_check_but_the_waived_count, an_out_of_flow_child_of_a_baseline_row_is_held_to_one_layout,
a_min_content_height_is_not_a_finite_height, the_bridge_region_scales_by_a_constant_factor,
the_tripwire_catches_a_ninth_finite_width, a_ninth_finite_height_measured_or_probed_is_a_fault,
the_cell_limit_catches_a_second_question_of_one_kind_in_a_cell, a_fifth_distinct_measure_is_reported,
a_baseline_item_that_reads_the_rows_height_is_laid_out_at_most_twice,
the_gate_catches_a_baseline_row_item_d398_does_not_exempt_laid_out_twice, the_generator_catches_a_question_run_twice,
the_generator_catches_work_that_differs_between_schedules, the_referees_catch_a_ratio_run_that_lays_out_what_it_drops,
the_referees_catch_a_boundary_judged_by_its_size_only, the_pass_gate_catches_a_second_layout,
two_widths_clamped_to_one_max_are_one_question} plain and cold (typed_layout 93/93, 3 ignored:
issue_1084_baseline_rows_lay_each_node_out_once and issue_1085_a_css_ratio_chain_keeps_constant_work_per_node_in_depth
red with --ignored); gui lib layout::engine 41/41 plain and cold; chrome_layout 5/6 (scroll_descendant,
SCROLL-OVERFLOW-RANGE's fixture); LAYOUT-BENCH-MEASURE layout_misses 170007 sequential and parallel (D397, D398,
D399, D402, D403; issues 101, 1027, 1031; 1084 -> L2F-BASELINE, 1085 -> L2F-RATIO-DEPTH; 1087 filed)
