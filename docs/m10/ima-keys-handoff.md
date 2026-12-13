# IMA-KEYS r1

Base `b622107f`, D439, ADR-0055 §§3–5. The question is whether a
measure can be reused without changing the box, margins or baselines.
The cache owns projection. The layout algorithms own their reads. R3
compares the original question with the answer of a fresh subtree.

**Blocked under ADR-0055 §§5–6.** Four issues (#1085, #1110, #1126 and
#1132) are resolved. #1127 and the additional cases filed under #1133
need an architect ruling on proposal sources. The structural count
misses acceptance even though the test processes exit successfully.

## K0 before editing the engine

I ran the diagnosis, the D403 bridge test and the IMA report on the base.
The diagnostic's M1 label includes horizontal questions. None of those
requests asked for a height. The inner column's M3 partner was already
a hit on this chain. A separate keyword test below reproduces the split.

| CSS-first ratio depth | Horizontal requests tagged M1 | Horizontal runs | M3 hits | Actual runs |
| --- | --- | --- | --- | --- |
| 8 | 19 | 6 | 39 | 50 |
| 12 | 29 | 10 | 59 | 77 |
| 16 | 39 | 14 | 79 | 103 |
| 20 | 49 | 18 | 99 | 129 |
| 24 | 59 | 22 | 119 | 155 |

At depth 8 the successive inner widths were 112, 84, 56 and 28 px,
with 28 px side labels. Each level added one horizontal traversal and
two or three size or placement runs at a resolved width. Extending
the chain added the same groups. On #1110 the grid resolves the
columns first, the row asks for cross sizes at the item width and
the column asks for the basis and automatic minimum. Neither chain
had positive marginal growth at this revision.

The historical `ima_trace_seeded_model_report` uses
`generator_seeds(8)`, 18 trees on four schedules. Its base vector
was `[28, 0, 260, 0, 0, 0]`. The old third field combined repeats and
equal splits. The full edit sweep uses `generator_seeds(300)`, 674 trees.

Blink filters block limits and percentage bases in
`third_party/blink/renderer/core/layout/layout_utils.cc:66-111`,
with cache tests in `layout_result_caching_test.cc:891-918`.
Taffy's fixed slots and reuse tests are in
`taffy/src/tree/cache.rs:272-300,343-351,485-511`.
Projection permits a direct equality check. Pass-local overflow keeps
the first proposal available even after all 16 slots fill.

## Changes and red → green evidence

* K4 landed first in the working tree. Both the single-line row and
  general flex path use `flex_item::content_main_size`. Before wiring
  the stale-row mutation the row and control both gave [20, 20]. The
  permanent test varies the basis on each side of the preferred width
  and now distinguishes a stale local basis from the Taffy pair.
* K1 uses `Key::project(input, reads)` in lookup, insertion, history,
  the column's retained placement, D397 cells and the trace identity.
  The 24-byte key includes sizing mode and margin collapse. A positive
  exact B proposal on a node satisfying D372/D430 uses the natural
  answer, substituting the exact height only on delivery. A known-first
  request populates the same entry. The old predicates and per-answer
  free flag are gone. D397, D403 and the earlier budget checks still run.
* K2 normalizes an unused open block limit to MaxContent. A single-line
  column sizes from its hypothetical line. The custom-measure exception
  remains observable through a child that explicitly reads the limit
  (the retained [40, 10, 40] test). The grid still declares a block
  limit. When an auto row cannot grow, track sizing produces both
  keyword answers in one traversal. Debug checks record consumption
  at the algorithm boundary and propagate percentage block reads.
  The checks cover the inputs delivered by the engine. A custom
  callback still owns the accuracy of its `MeasureReads` declaration.
* K3 stores overflow in the tail of the size vector. The second-chance
  hand runs on invalidation or first access in the next pass. A duplicate
  projected insert now faults. Previously the duplicate variant did not
  fault and asking the first of 20 widths again missed. The test now
  checks every width for each of 1,000 resize passes and the 16-entry trim.
* Failure class 62 covers both errors. At 66 and 6 px, the ordinary
  column first ran twice with one equal split. It now runs once and
  hits once. KeyHeight recreates the split. Dropping the column-wrap
  limit and dropping a centred line's height originally produced zero
  detected merges with the mutations unwired. R3 now detects one
  wrong answer in each case. A forced undeclared read faults by node
  and field. The mid-pass eviction variant repeats the first question.
  These exercise classes 11, 13, 35, 58 and 62.
* Chrome 145 `columnBasis` measured [30, 30] for the column and child
  under auto, min-content and max-content with growth 0 and 1. The old
  grow-1 keyword case returned 100. The oracle independently freezes
  Taffy's flex factors for a trial line and restores them before
  placement. Automatic minimums and negative margins are covered by
  the unchanged fixture corpus.

## Work and verification

All four schedules have zero per-node and marginal slopes at depths
8, 16, 32 and 64. The CSS-first #1085 samples (depth, nodes, questions)
are (8,21,151), (16,41,311), (32,81,631), (64,161,1271).
The typed-first #1110 samples are (8,25,198), (16,49,422),
(32,97,870), (64,193,1766). The #1085 tail is 3.42 to 3.51 misses
per node (×1.03) and 1.39 to 1.39 measures. Both #1085 tests are active.

New chain cases at 8, 12, 16, 20 and 24 and percentage changes below
baseline and ratio nodes compare settled transfers with the independent
style model. Each R3 question starts with a new subtree. In the chain
test only, repeated descendant subproblems share results within that
one replay by bit-identical raw inputs. This avoids exponential replay.
No projected keys or placements are reused. The broad seeded referee
still uses full uncached replay.

Seven interleaved pairs on macOS arm64, `GUI_LAYOUT_THREADS=1`,
`/usr/bin/time -l layout_bench 5000 cold1 7`, load 6.24 to 6.22 on
10 CPUs. Median instructions were 7,273,676,151 at b622107f and
7,228,813,599 after (×0.993832). `layout_bench 5000 measure`
reported 145,005 misses and 60,000 leaf measures on both schedules,
with both the one-thread and default seven-thread pools.

## Open structural report for the architect

**#1127 is still open.** The original 18-tree report now shows
`[8, 0, 0, 0, 0, 0]` on four schedules, with repeats separated from
equal splits. The 232 equal splits comprise 40 inline, 52 available
block, 100 known block and 40 intrinsic pair cases. Per-event
`IMA split` lines name the pass, node and first differing retained
field. `IMA_REPORT=1` also reports the proposals on each overrun.

* #1126's two named columns are within two. The four nodes under the
  baseline row in 3000000 are within the block-sensitive allowance.
  The 50% typed column's ratio-2 leaf really returns heights 21, 20 and 5.
* In 2000001 the root FlexColumn measures at 60 and places at 158.
  Two typed stacks forward those widths into a FlexColumn. Its block
  receives V(60), B(40,40), V(158). Its other branch uses a matching
  stack child and sends a ratio-2 wrapping column V(44), B(44,96),
  V(112). Each V asks for height, the B includes both lines. No
  proposal-introducing ancestor in §5 covers these two paths. Each
  runs three measures on all four schedules. Neither has a repeat.
* **#1133** records the wider sweep with ARCHITECT. A single initial
  schedule over all 674 seeds has 87 over-bound nodes in 49 seeds.
  In 66 of those nodes the third measure crosses the bound. Seed 45's
  RowWrap → Column → Column → ratio leaf gets an open height, then 98
  and 70 at the same 10 px inline limit. It returns 49 × 98, 49 × 98
  and 49 × 70. In seed 250
  three typed columns give a tall text leaf an open height, 50 and
  0.0001999996 at inline limit zero. It returns (42,60), (84,50) and
  (126,0.0001999996). In seed 25 a nested wrapping column gets width
  203 in a column-wrap traversal, then 100 and 155. Nine of the 87
  over-bound nodes have intrinsic-origin measures. All nine have a
  column-wrap ancestor. Their 19 intrinsic-origin measures (18 vertical
  and one both-axis) all supply a known width. This check covers the
  initial schedule. The table below also counts edited trees. The
  remaining cases need a source ruling or a change to which questions
  are asked. I left the D439 cap intact.

## Gate results

| 674 seeds, initial layout and 24 edits, four schedules | Plain | `GUI_COLD_CHECK=1` |
| --- | ---: | ---: |
| Scheduled states | 67,400 | 67,400 |
| Seeds with at least one overrun | 59 | 59 |
| Scheduled states with at least one overrun | 4,772 | 4,772 |
| Over-bound node occurrences | 9,132 | 9,132 |
| Of which intrinsic-origin | 964 | 964 |
| Of which row-wrap or flow-root | 1,168 | 1,168 |
| Second layouts | 0 | 0 |
| Repeated projected measures | 0 | 0 |
| Unequal merges | 0 | 0 |

The same seeds failed in the same number of states per seed in each
mode. Equal-answer splits grouped by the first differing field in
each run were 28,604 inline, 42,836 available block, 54,180 known
block, 220 percentage block and 31,748 intrinsic pair. A retained
field identifies the declared dependency. It does not prove that a
particular answer would change if only that field changed.

Both modes passed 23 cache tests and 76 focused typed-layout tests.
The macOS linker warned about the size of the debug unwind table
when building the cache tests. The 58 Chrome fixtures had 57 matches
and the existing intentional `text_single_line` font-advance difference.
All 23 one-pass fixtures and the 661-case ratio matrix passed. The
6,688 Taffy fixtures had zero differences. All five Taffy edit oracles
passed in both modes.

`SHADCN_RS_AGENT=IMA-KEYS tools/check.sh` on the 20 paths below
passed, including GUI Clippy with all targets and warnings denied.
The scoreboard warned that workspace engine debt rose from 20 to 38
since its last row. It had no verdict file. No full verdict was run.
The scoped check does not enforce the structural count yet (D417).

## Reproduction and paths

Use `SHADCN_RS_AGENT=IMA-KEYS` and `cargo test --locked -p gui --features testing --test typed_layout --`
with the named filters. With `IMA_REPORT=1` and `--nocapture`,
`ima_trace_seeded_model_report` prints the original report,
`keys::generated_proposal_sources` lists the initial paths across 674
trees, and `typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit`
prints one report per schedule and state. Optional `TYPED_SHARD=i/n`
selects every nth seed from zero-based index i. I ran all indices.
The 67,400 states include the initial layouts and 24 edits on four schedules.
The numeric columns count over-bound nodes, excess placements, repeats,
unequal merges, overruns with an intrinsic-origin measure, and overruns
on row-wrap or flow-root nodes. The last two are subsets of the first.

Merge paths for the merger after the architect decision and both reviews

```text
crates/gui/src/layout/engine/cache.rs
crates/gui/src/layout/engine/flex.rs
crates/gui/src/layout/engine/flex_item.rs
crates/gui/src/layout/engine/grid.rs
crates/gui/src/layout/engine/inline.rs
crates/gui/src/layout/engine/intrinsic.rs
crates/gui/src/layout/engine/mod.rs
crates/gui/src/layout/engine/ratio.rs
crates/gui/src/layout/engine/reads.rs
crates/gui/src/layout/engine/row.rs
crates/gui/src/layout/engine/stack.rs
crates/gui/src/layout/engine/trace.rs
crates/gui/tests/common/oracle.rs
crates/gui/tests/typed_layout.rs
crates/gui/tests/typed_layout/ima.rs
crates/gui/tests/typed_layout/intrinsic_chrome.html
crates/gui/tests/typed_layout/intrinsic_chrome.rs
crates/gui/tests/typed_layout/keys.rs
docs/failure-classes.md
docs/m10/ima-keys-handoff.md
```

contract-tests: gui::layout::engine::retained::{cache::tests,cache_precision_tests}, typed_layout::keys::{unread_column_keyword,wrapped_column_reads_available_height,centred_line_reads_height,undeclared_column_read_faults,generated_proposal_sources,generated_chains,generated_block_basis_edits,chain_slopes}, typed_layout::intrinsic_chrome::{keys_column_main_size_uses_the_flex_basis,intrinsic_generator_rejects_a_stale_row_fraction,intrinsic_column_keeps_distinct_block_limits_when_an_item_reads_them}, typed_layout::{ima_trace_variant_eviction,ima_trace_seeded_model_report,ima_trace_ratio_chain_diagnosis,ima_trace_1085_marginal_slope,issue_1085_*,the_bridge_region_scales_by_a_constant_factor,typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit}, chrome_layout::{layout_matches_chrome,one_pass_fixtures_match_chrome,class58_ratio_matrix}, taffy_fixtures::taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree, flex_rows::flex_rows_lay_out_as_taffy_after_every_change, flex_columns::flex_columns_lay_out_as_taffy_after_every_change, flex_wrap::wrapping_flex_lays_out_as_taffy_after_every_change, grid_rows::grid_rows_lay_out_as_taffy_after_every_change, block::block_flow_lays_out_as_taffy_after_every_change

## r2

D441 replaces the r1 declaration and D372 shortcut. D440 assigns the
edge law and #1127/#1133 to IMA-EDGE. The r1 blocker and projected
height rules above are historical. `guard.py issues IMA-KEYS` lists
no open issues.

### What a run actually uses

* `reads.rs` keeps the raw proposal private in `In`. Seven getters mark
  a byte in a run-local `Cell`. Passing a value to a child marks it.
  The outer Taffy root and positioned-box adapters construct proposals.
  Where Taffy sees the full proposal inside a cached algorithm, the
  adapter records every bit. Leaf callbacks receive `None` and
  `MaxContent` for undeclared heights, including during pair and inline
  measurement.
* The cache keeps the six coordinates in 24 bytes, the tags separately,
  and the producing run's mask alongside them. The same projection
  serves insertion, lookup, retained column placements, D397 and the
  observer. Known and available dimensions have independent values and
  tags. A matching placement answers B first. A natural B cannot borrow
  its imposed height. A centred baseline keeps the height it actually
  used. The old style-based flag aggregation and consume check are gone.
* The adapter resolves typed limits before lookup. Length-only terms do
  not request a percentage basis. Single-line columns size an open line
  unless an atomic measure requests a block limit. Terminal row items
  with height-independent callbacks receive an open cross limit when
  no limit is needed. Nested row formatting contexts still receive the
  forwarded limit. An empty, non-grid box needs only its insets and
  limits. These changes took the five-cell case from 41 to 34 misses
  and the 5,000-row case from 195,005 to 145,005.
* The D397 B cell keeps both collapse flags and the observed parent
  dimensions. R3 compares the two complete margin sets and through
  flag, even when the resolved sums agree. The cold callback runs a
  fresh subtree on the original request.

### Red → green

On the r1 code the first 20 key tests gave 12 failures and 8 passes
both plain and cold. The complete group now passes 22/22 in each
mode. The direct 40 px wrap probe leaves width open with an 80 px
limit to expose the intrinsic width. The retained cases edit only
the parent and compare against a fresh tree on all four schedules.

| Regression | Evidence |
| --- | --- |
| Claude F1 and Codex basis / wrap | At height 40 the width changes from 10 to 20. The retained max-height → height edit wraps. The 50% basis yields a 10 px word instead of the stale 20, and the definite 100 px proposal yields baseline 50. |
| Generated transitions | Height, max-height and definite basis above wrap, ratio and percentage basis, in both orders. The direct B and placement probes change only definiteness. |
| Inline forwarding | A 50 px paragraph forwards 10 then 40 and its retained child follows 60 → 90. The block control consumes one column request across the two keywords. |
| Margin modes | All four pairs in one pass, no repeat or cell fault. The copied hit in `margin_oracle` previously escaped R3. It now reports one unequal answer. |
| Exact B | The word placed at 80 × 50 costs zero additional measures for the exact B. A subsequent open B runs once. |

`corrupted_hits` requires one unequal answer for each mutation on each
schedule. These omit the definiteness or limit getter bit, ignore the
entry mask, store a +5/−5 zero-sum top margin, or invert only through.
The private-field compile-fail doctest passes with `--features testing`.
The 39 filtered engine tests pass in both modes, including all 128
subsets of the getters with complementary masks on two stored answers.

The seed-250 checks now require independent open and imposed answers
and hits on the repeats. The old mode-switch eviction repro explicitly
injects eviction because K3 keeps both modes. The issue 96 test
distinguishes an observed known height from an equal available value
and still rejects a repeated proposal. The boundary fixture initializes
the parent use record for its directly built column. The allocation
control uses a leaf with alternate block keywords and keeps the strict
work saving (6,813 allocations either way, 4,403 → 4,402 misses).

### Gates and measures

On macOS arm64 with `SHADCN_RS_AGENT=IMA-KEYS`, the Chrome checks
passed in both modes (58 fixtures including one pre-existing intentional
difference, 23 one-pass fixtures and the 661-case ratio matrix). All 6,688
Taffy fixtures matched and all five change oracles passed plain and cold.

R5 on each schedule at depths 8, 16, 32 and 64 gave zero per-node
slope and zero marginal growth for every chain.

| Chain | Work in increasing depth order |
| --- | --- |
| Ratio column over column | 175, 367, 751, 1519 |
| fr grid over row over column | 223, 479, 991, 2015 |
| Column over row over column | 202, 430, 886, 1798 |

The original 18-tree model report is `[24, 0, 0, 0, 0, 0]`. For the
full run I used `IMA_REPORT=1 TYPED_STEPS=24 TYPED_SHARD=i/8` for all
eight indices. Each state includes uncached replay. D440 makes the old
model counts informational. The counts include every occurrence across
edits and schedules.

| Mode | States | Over | Extra layouts | Repeats | Unequal merges | Over with intrinsic origin | Over on row-wrap or flow-root |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Plain | 67,400 | 15,448 | 0 | 0 | 0 | 1,296 | 1,860 |
| GUI_COLD_CHECK=1 | 67,400 | 15,448 | 0 | 0 | 0 | 1,296 | 1,860 |

Both modes completed all 674 seeds × (initial + 24 edits) × four
schedules. Each reported 210,000 equal pairs of distinct proposals.
The first differing field was inline (33,268), available block (57,584),
definiteness (1,608), intrinsic pair (24,700), parent width (3,852),
known block (58,096) or parent height (30,892). The two rightmost
columns are subsets of the over count. They do not establish the edge
law, which IMA-EDGE owns.

With `layout_bench 5000 measure`, sequential and parallel each cost
145,005 misses and 60,000 leaf measures on both the default seven-thread
pool and a one-thread pool. I compared the retained b622107f binary with
the final release build in seven interleaved pairs, reversing order each
time. `GUI_LAYOUT_THREADS=1 /usr/bin/time -l layout_bench 5000 cold1 7`
gave median instructions of 7,273,139,587 before and 7,288,647,264
after (×1.002132). The one-minute load went from 6.82 to 6.46 on
10 CPUs. The scoped check initially flagged two generic calculation
parameters. Both helpers now take the same calculation function pointer
as the typed resolver. The generic scan found zero violations on rerun.

The scoped `SHADCN_RS_AGENT=IMA-KEYS tools/check.sh` passed on all 26
paths below, including all-target gui Clippy with warnings denied. The
scoreboard reported the existing workspace engine-debt warning (38 open).
I also repeated all 674 seeds without trace reporting in both modes on
the final helper signatures, using six disjoint shards per mode.

### r2 merge paths

The list includes the unmerged r1 paths.

```text
crates/gui/src/layout/engine/block.rs
crates/gui/src/layout/engine/cache.rs
crates/gui/src/layout/engine/cache_precision_tests.rs
crates/gui/src/layout/engine/flex.rs
crates/gui/src/layout/engine/flex_item.rs
crates/gui/src/layout/engine/grid.rs
crates/gui/src/layout/engine/inline.rs
crates/gui/src/layout/engine/intrinsic.rs
crates/gui/src/layout/engine/leaf.rs
crates/gui/src/layout/engine/mod.rs
crates/gui/src/layout/engine/ratio.rs
crates/gui/src/layout/engine/reads.rs
crates/gui/src/layout/engine/row.rs
crates/gui/src/layout/engine/stack.rs
crates/gui/src/layout/engine/trace.rs
crates/gui/src/layout/engine/typed.rs
crates/gui/src/layout/engine/typed/tests.rs
crates/gui/tests/common/oracle.rs
crates/gui/tests/typed_layout.rs
crates/gui/tests/typed_layout/baseline_edits.rs
crates/gui/tests/typed_layout/ima.rs
crates/gui/tests/typed_layout/intrinsic_chrome.html
crates/gui/tests/typed_layout/intrinsic_chrome.rs
crates/gui/tests/typed_layout/keys.rs
docs/failure-classes.md
docs/m10/ima-keys-handoff.md
```

contract-tests: gui::layout::engine::retained::{cache::tests,cache_precision_tests,typed::tests,leaf::tests,stack::tests,reads::In (compile_fail)}, typed_layout::keys::{basis_measure_and_layout,wrap_layout,wrap_known_height,retained_root,retained_wrap,generated_definiteness,retained_inline,inline_limit,margin_cells,margin_oracle,after_layout,corrupted_hits,leaf_receives_only_declared_fields,unused_block,table_cell_requests,unread_column_keyword,wrapped_column_reads_available_height,centred_line_reads_height,generated_chains,generated_proposal_sources,generated_block_basis_edits,chain_slopes}, typed_layout::{baseline_cells_use_the_projected_proposal,an_at_most_and_a_known_height_are_distinct_when_observed,a_first_layout_allocates_no_more_with_recorded_reads,a_boundary_whose_baseline_moves_moves_what_aligns_on_it,ima_trace_*,intrinsic_*,issue_1085_*,the_bridge_region_scales_by_a_constant_factor,typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit}, chrome_layout::{layout_matches_chrome,one_pass_fixtures_match_chrome,class58_ratio_matrix}, taffy_fixtures::taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree, flex_rows::flex_rows_lay_out_as_taffy_after_every_change, flex_columns::flex_columns_lay_out_as_taffy_after_every_change, flex_wrap::wrapping_flex_lays_out_as_taffy_after_every_change, grid_rows::grid_rows_lay_out_as_taffy_after_every_change, block::block_flow_lays_out_as_taffy_after_every_change
