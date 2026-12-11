# L2-COUNTS-A handoff (issues 91, 92; D372, D095, D105, ADR-0027, ADR-0039)

L2-COUNTS (issue-burn queue row 9: 91, 92, 95–100) is split into three small tasks so each lands on its own:
- **L2-COUNTS-A (this one): 91, 92**: the `width_reads_height` flag and the cache answer it gates.
- L2-COUNTS-B: 95, 96, 99 (batched answers the cache does not keep, one key per height, grid batch over-planning).
- L2-COUNTS-C: 97, 98, 100 (extra finite widths, double preliminary with aspect-ratio, sealing `plan_jobs`).

Canonical decision: **D372** (performance-dx-lead, docs/decisions.tsv): read it in full; its gates (1)–(5) are the
acceptance criteria for 92.

## 92 (cache precision, D372)
On a node whose width does not read its height (`Node::width_reads_height` false), a both-sizes question at a known
height is answered from the width entry at the same width limit, without a run; a node with the flag set never takes
the path. Seed-250 shape: W(U), B(<=0 x U), B(<=0 x =h): the third question must be a hit.
Code: crates/gui/src/layout/engine/cache.rs (lookup ~:140, store ~:865, `finite_heights` ~:648), engine/mod.rs:248.
Gates (D372): (1) boxes equal a cold rebuild on the layout generator, seeded, plain and GUI_COLD_CHECK=1, with a
broken variant (takes the path on a flag-set node) caught; (2) the seed-250 test; (3) `layout_bench -- 5000` misses
<= before on both schedules (before re-taken on this tree right before the edit), misses/node on every shape of
typed_layout.rs `the_bridge_region_scales_by_a_constant_factor` not higher; (4) entries per node within KEPT (20),
allocations per cold layout not higher; (5) one-thread cold instructions <= before x 1.01 (median of 7 interleaved,
quiet machine only: load below 10; if the machine is busy, record it as not taken and say so).

## 91 (flag too conservative)
`width_reads_height` is conservative-true for a leaf with an aspect ratio whose width its style sets (length/percent,
min/max lengths or none), so the D094 per-height gate is lenient and the cache keys heights it need not.
Code: crates/gui/src/layout/engine/leaf.rs:264, mod.rs:259-272/618. Tighten it with a failure-class test: flag false
for those leaves, boxes equal a cold rebuild, the per-width count gate passes at the strict counts. Do 91 first: a
correct flag is what 92's path trusts.

## Rules
Engine lane, cap 3: peer note only if the ADR lacks one for this contract (ADR-0027 / ADR-0039 cover the cache; cite
taffy's cache in references/ if you need one, briefly, in docs/research-2026-12-11-l2-counts-a.md); red tests first;
extend the layout generator (seeded, cold referee) with the broken variant. One writer (D340), Edit/Write only, no
git writes, no /tmp, filtered tests only, prefix cargo with SHADCN_RS_AGENT=L2-COUNTS-A. `tools/check.sh <paths>`.
Report merge paths and a `contract-tests:` line.

## Results
(engineer appends here)

### r1 (engineer, 2026-12-11)

**91.** The flag is per sizing mode. `Node::heights_read` (engine/mod.rs) now returns `Heights { available, width,
content_width, known }`. A childless leaf whose style width is a length has `width` (inherent size) false, since
`leaf::compute` then takes its width from the style whatever the measure or the ratio would make of a height.
`content_width` keeps the old value (`measure || ratio`), because a content-size probe (Taffy's flex and grid) does
not read the style's size and the ratio turns a known height into a width (engine/leaf.rs 95-105). Percent and calc
widths are left out: with no parent width they resolve to none and the ratio applies again. `cache::Reads` carries
both flags, and `Reads::at(mode)` picks the one for the question's mode in `get`, `has`, `is_free` and `same_output`.
`ChildSummary`: typed parents read `width` (they ask in inherent size, `typed::question`), and the CSS flow and row
summaries read `content_width` (a superset). Image leaves with a length width are covered by the same rule.

**92 (D372).** `NodeCache::at_known_height` handles a both-sizes size question at a known height above zero on a
miss, before a run. When the node's width reads no height in that mode and `Reads::known_height` holds, the
question is answered by the width of an answer at the same width limit (W or B, any height) and the known height.
The answer is stored the way a run's answer would be, so `take_check` still re-asks it. `has` mirrors `get`, so
batches plan the same work on every schedule. `known_height` holds for a typed container with an in-flow child: its
key's height is already `typed::limits`' clamped and floored `Exact`, and `typed::outer` returns it. It also holds
for a leaf with no own min or max height, no vertical padding or border, and no ratio that carries its min width
into a min height. CSS containers are left out. A zero, minus-zero or NaN height is left out because an empty
leaf's margins collapse through it there. Peer note: docs/research-2026-12-11-l2-counts-a.md (Taffy 0.15.1
cache.rs:254-280 and leaf.rs; Blink layout_utils.cc:176-346).

**Gates (D372).**
1. Two referees check every answer:
   - The typed_layout generator's cold rebuild now runs with the path off (`Precision::Off`, failure class 11).
     `typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit` passes plain and with GUI_COLD_CHECK=1.
   - A new seeded question generator in the engine (`cache_precision_tests::seeded_questions_get_a_fresh_nodes_answers`,
     4,000 seeds) puts random W and B questions to random leaves and typed parents. The questions cover inherent
     and content size, known widths, and heights 0, -0, NaN, 10, 30 and 60. Each answer is judged against a fresh
     node run with the path off.
   - Broken variants are caught:
     - `Precision::Broken` (the path taken on a flag-set node):
       `the_question_generator_catches_a_known_height_answer_where_the_width_reads_the_height`.
     - A naive 91 flag (`content_width = width`), shown by temporarily editing heights_read: seed 12 caught.
     - `known` forced true: seed 6 caught.
     - The zero guard loosened to `>= 0`: seed 42 caught (-0.0).
   - The typed_layout generator could not catch `Broken` (300 seeds x 24 steps, sequential). Its typed parents never
     ask a flag-set node a both-sizes question at a known height with an unknown width, because typed.rs:1374 keeps
     a column child's width. The question generator is the proof for that contract.
   - The generator gained ratio leaves with a length width and auto height (`Desc::auto_height`, kind 11 of `kinds`),
     with their own referee `a_ratio_leaf_said_to_read_no_height_has_one_width_at_every_height`. That referee is
     `compute_leaf` at three heights per mode, and its proof is `the_leaf_referee_catches_a_content_size_said_to_read_no_height`.
2. `the_third_question_of_the_seed_250_shape_is_a_hit`, for a typed row of text, a typed column with a fill text,
   and a text leaf. It was red on HEAD: misses per question were [2,2,2], against [2,2,0] now. The node runs 2
   measures.
3. `layout_bench -- 5000`, misses before and after, both schedules: 170,007 / 170,007 (1 thread) and 170,007 /
   170,007 (7 threads). They are equal, not lower: CSS parents never ask this question. The 40 misses/node lines of
   `the_bridge_region_scales_by_a_constant_factor` are identical before and after (logs: docs/m10/l2-counts-a-bridge-{before,after}.log).
   - How "before" was taken: the code was edited before the baseline, so "before" is this tree with the path
     disabled. For the bench, a build with the path call removed from `get` and `has`. For the bridge test, the
     default `Precision::Off`. This equals HEAD on these workloads, because the 91 flag changes no node in them
     (none has a ratio leaf with a length width).
4. KEPT is unchanged (20). Answers the path gives are stored in `sizes`, as a run's would be, bounded by
   MEASURE_SLOTS. `layout_allocates_nothing_steady_and_a_constant_on_change` passes.
5. One-thread cold instructions, `l2a_bench_{before,after} 5000 cold1 7` under `/usr/bin/time -l`, 7 interleaved
   runs, load 4.7-4.9 (below 10). Median before 6,802.53M, after 6,831.58M: x1.0043, within x1.01. The full bench's
   per-layout line went from 658.8M to 662.9M (+0.6%, one sample). The cost is the extra probe on each of the
   170k misses, with no hit on this workload.

What the path saves today: typed nodes whose style sets both sizes are asked `W(=w x =h)` and then `B(=w x =h)`.
The second question is now a hit. The cold generator seeds showed 311 such questions over 400 seeds. The seed-250
shape itself no longer arises in generated trees.

**Failure classes.**

| Class | Test |
|---|---|
| 11, a referee sharing the path | typed_layout cold rebuild with `Precision::Off`; `seeded_questions_get_a_fresh_nodes_answers` (fresh node, path off); proofs `the_question_generator_catches_...`, `the_leaf_referee_catches_...` |
| 5, laws (NaN, -0.0, 0) | the question generator's heights; the loosened zero guard is caught |
| 26 and 35, a second path to one judgement (the answer's height derived beside the algorithm) | `a_leaf_whose_height_is_not_the_known_one_runs_the_question` (padding, min, max, zero); the generator's padded, min, max and ratio-min-width leaves; a lax `known` is caught |
| 28, a ratchet looser than its step | `the_third_question_of_the_seed_250_shape_is_a_hit` and `a_ratio_leaf_with_a_length_width_reads_no_height_in_its_inherent_size_only`, both red on HEAD |
| 13, growth | answers bounded by MEASURE_SLOTS; `layout_allocates_nothing_steady_and_a_constant_on_change` |
| Stale key (the 91 flag read in the wrong mode) | `a_ratio_leaf_with_a_length_width_reads_no_height_in_its_inherent_size_only` (content-size widths at 10 and 30 differ); `a_ratio_leaf_with_a_length_width_passes_the_strict_counts` (strict counts, boxes equal cold, same work on four schedules) |

Skipped classes:
- 1-3: the path runs no user code.
- 4: the scan is in insertion order.
- 6-10: no setters and no structure involved.
- 12: `Precision` is testing-only, an `engine_local` [Fresh], so cold frames see `On`.
- 14-46: reactive, dispatch, present and time areas, not touched.

**Check.** `tools/check.sh` on the claimed paths: PASS (clippy type_complexity and fmt fixed in the test file).
The scoreboard's `verdict vega -/100, file none` line is informational (no verdict run in scope) and does not fail
the check.

### r2 (engineer, 2026-12-11): review r1 findings L1-L5

**L1 (fixed): a width alone at an exact width keeps that width.** Cause: `typed.rs` `line` (row, exact main) and
`stack` returned `(v - pb).max(0) + pb` for a width-alone question at an exact outer width `v`. A layout and a
both-sizes question return `outer(Exact(v)) = v`. In f32 the two differ, for example `16_000_001 - 0.5 + 0.5 =
16_000_000` and `1.9 - 0.3 + 0.3 != 1.9`. D372's path copied the first width into a both-sizes answer.
- Fix: both branches return `v`.
- Other width-alone branches checked:
  - the column (its known width branch), the row's min-content, the general row end and the stack end all go
    through `outer()`, which returns `v` for an `Exact` limit;
  - the column's hugging width does `(inner + pb) - pb` and then `outer`. That is lossy, but its layout and
    both-sizes paths compute the same expression, so all three agree;
  - `list_column` asks only layouts.
- Tests:
  - Codex's repro is kept as `an_exact_width_with_a_fractional_padding_is_answered_exactly` (row and stack). It
    failed before the fix (16000000 vs 16000001).
  - The question generator (`node`, `question`) gained typed rows, columns and stacks with fractional padding
    (0.3, 0.5 or 0.7 on the left, 0 or 0.5 on the right), exact style widths 1.9 and 16_000_001, an optional
    height of 30, and question widths 1.9 and 16_000_001. Before the fix it failed at seed 30 (B at a known width
    1.9 and known height 60). It passes now.

**L2 (taken): the whole change, 91 and 92 both off.** A runtime switch cannot remove code, so "before" was a build
of this tree with these temporary edits, all reverted afterwards (`git diff` has no `if true` left):
- `Reads::at` returned `self` (91's per-mode select);
- `has` and `get` made no D372 call;
- a typed container's `known` was false;
- a leaf's `heights_read` returned the old flag, `m.width_reads_height || ratio`, with `known` false and no style
  checks.

What still differs from HEAD: two bools on `Node`, the `Heights` struct compare in settle, and L1's two returns,
which are cheaper than HEAD's. Binary `l2a_bench_before2`.

First measure: the r1 code against it was x1.021, which fails (log `l2-counts-a-bench-r2.log`). Bisecting (log
`l2-counts-a-bench-r2-bisect.log`) put the cost in two places:
- 91's `Reads::at` on every lookup: about 40M;
- the D372 test on every miss: about 46M.

The leaf style checks cost about 8M. The r2 changes:
- `Reads` holds one `width_reads_height`, the flag of the mode asked. `Node::reads(mode)` picks it where the
  `Reads` is built, and `Reads::at` is gone. `Node::has_answer` keys the mode after `asked`.
- The D372 test is split. The first part runs inline (`axis == 3`, a known height, `reads.known_height`). The rest
  runs out of line (`width_at_known_height`): the probe check, a height above zero, the width flag, and one scan
  for an entry at the same width (`Key::same_width`, with the axis being width alone or both sizes).
  `Key::answers` is `same_width && answers_at_width`.
- A leaf's zero padding and border check is one compare with `LengthPercentage::ZERO`. A zero percent now counts
  as not flat, so it runs (safe). The style-width check is lazy.

Two variants were tried and rejected:
- one fused scan: x1.0107;
- the whole D372 tail out of line: x1.016, a call on every miss.

**Gate (5), r2**, `<bin> 5000 cold1 7` under `/usr/bin/time -l`, 7 interleaved runs, load 4.8-5.2 (below 10):
- Whole change (`before2` against `r2e`): medians 6,688.15M and 6,750.78M, x1.0094.
- D372's own definition, the tree right before 92's edit (`r2e` with the D372 test off, against `r2e`): medians
  6,702.77M and 6,749.34M, x1.0069.

Both are within x1.01.

**Gate (3), r2.** `layout_bench 5000`, `before2` against `r2e`, `GUI_LAYOUT_THREADS=1` and the default pool: 170,007
misses each, 315,011 / 330,011 calls, 60,000 measures (log `l2-counts-a-bench-r2-misses.log`). Bridge-scaling lines
are identical to r1's (log `l2-counts-a-bridge-r2.log`; their shapes contain no ratio leaf with a length width, so
91 changes no node there).

**L3 (taken): allocations of a first layout.** New test `a_first_layout_allocates_no_more_with_the_known_height_answer`
(typed_layout). A fresh column of 200 rows, each holding:
- a hugging column around a typed row that sets both sizes,
- a ratio leaf with a length width,
- a fit text.

One layout warms the thread first, then equal fresh trees are counted:

| Build | Allocations | Misses | Measures |
|---|---|---|---|
| Path off (`Precision::Off`) | 2,407 | 2,401 | 800 |
| Path on | 2,207 | 2,001 | 800 |
| Whole change off (the L2 temporary build) | 2,407 | 2,401 | 800 |

The path answers 2 questions per row there, and the test asserts allocations `on <= off`, misses `on < off`,
measures `on <= off`, and the same root size. In the earlier hug-only shape the path never fires, and the counts
were equal under all three builds (2,407 / 2,201 / 800).

**L4 (done).** ADR-0027 has an amendment paragraph after "The generator covers it", for D372 and issues 91 and 92,
including L1's exact width.

**N (kept as stated).** Gate (1)'s class-11 proof is the engine-level question generator
(`the_question_generator_catches_a_known_height_answer_where_the_width_reads_the_height`). The tree-level generators
cannot see `Precision::Broken`.

**Question for performance-dx-lead** (from the orchestrator's brief): the whole-change "before" is this tree with
91 and 92 edited out, not a HEAD build, because HEAD cannot be built under the one-checkout rule. The residue is
listed above. Do you accept it as gate (5)'s substitute? Both readings are within x1.01, so the answer changes
nothing unless the substitute itself is rejected.

**Check.** `tools/check.sh` on the paths below: PASS.

**Merge paths (L5):**
- crates/gui/src/layout/engine/cache.rs
- crates/gui/src/layout/engine/mod.rs
- crates/gui/src/layout/engine/typed.rs
- crates/gui/src/layout/engine/inline.rs
- crates/gui/src/layout/engine/cache_precision_tests.rs (new)
- crates/gui/tests/typed_layout.rs
- docs/adr/0027-a-typed-container-lays-out-in-one-pass.md
- docs/research-2026-12-11-l2-counts-a.md (new)
- docs/m10/l2-counts-a-handoff.md

contract-tests: gui lib `layout::engine` 38/38 plain and cold (incl. `layout::engine::retained::cache_precision_tests`
7/7: `the_third_question_of_the_seed_250_shape_is_a_hit`, `a_node_whose_width_reads_its_height_runs_each_question`,
`a_leaf_whose_height_is_not_the_known_one_runs_the_question`, `seeded_questions_get_a_fresh_nodes_answers`,
`the_question_generator_catches_a_known_height_answer_where_the_width_reads_the_height`,
`a_ratio_leaf_with_a_length_width_reads_no_height_in_its_inherent_size_only`,
`an_exact_width_with_a_fractional_padding_is_answered_exactly`); typed_layout 69/69 plain and cold (incl.
`a_first_layout_allocates_no_more_with_the_known_height_answer`,
`a_ratio_leaf_said_to_read_no_height_has_one_width_at_every_height`,
`the_leaf_referee_catches_a_content_size_said_to_read_no_height`,
`a_ratio_leaf_with_a_length_width_passes_the_strict_counts`, `the_bridge_region_scales_by_a_constant_factor`);
layout_measure_count 3/3, chrome_layout 6/6, typed_elements 14/14, lay_dirty 6/6, overflow_measure 4/4,
relocate 7/7, taffy_fixtures 1/1, block 3/3, flex_rows 8/8, flex_columns 3/3, grid_rows 8/8, flex_wrap 3/3, all
plain and cold (issues 91, 92; review r1 Codex FAIL L1, Claude PASS).
