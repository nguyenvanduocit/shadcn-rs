# IMA-INTRINSIC r1

## Peer research before implementation

The engine owns width contributions. A height-independent subtree should
answer min, max and fit at any height with one traversal, including chains
64 nodes deep. Reject a change that moves a fixture or adds work to the
60,003-node table.

I searched with refx and checked the sources under `references/`. The
Chromium index missed the Blink layout symbols. In Chromium under
`third_party/blink/renderer/core/layout/`, `block_node.cc:1056-1069,1098-1137`
separates a definite ratio transfer from the cached pair. Only dependent
answers need initial block size. `min_max_sizes_cache.h:17-62` stores that
LayoutUnit and cites a grid requiring ten entries despite the eight-entry
LRU. `block_layout_algorithm_test.cc:1515-1552` checks both ordinary maxima
and float accumulation. `flex/flex_layout_algorithm.cc:2888-2915,2960-3104`
sums row contributions, uses the largest minimum on wrap and the largest
pair in a column, and reserves line formation for wrapping columns.

Taffy's checkout has no compute_content_size symbol. Its equivalent path
is `taffy/src/compute/block.rs:1119,1195-1207` through
`taffy/src/tree/traits.rs:397-424`. Horizontal requests carry the general
layout input. `taffy/src/compute/grid/mod.rs:419-449` stops after columns.
`taffy/tests/hand_written/measure.rs:336-357` checks the requests themselves.
`taffy/CHANGELOG.md:1206` records depth blowup with insufficient cache slots.
Compose separates the side-effect-free interface in
`androidx/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/layout/IntrinsicMeasurable.kt:19-50`.
Only commonMain is present. Its height argument alone does not bound the
number of traversals. D416 additionally requires projecting away unread
heights and retaining the pair across changes of question kind.

## Changes

The adapter routes horizontal probes to `intrinsic.rs` in serial calls,
worker batches and paragraph children. The retained value is the inner
min/max pair. Min, max and fit select from it. Only a subtree consuming
block size keys it by its own resolved inner height. Changing the sizing
mode preserves the pair. A real invalidation clears it, and verification
propagates edits if the parent's contribution would escape replay.
An item whose style supplies its width needs no content query.

`IntrinsicCx` exposes styles and child contributions. Typed rows use
the line's clamps, gaps, floors and hug widths. Columns and stacks take
maxima. Text uses `measure_pair`. Blocks account for margins, floats
and clear. Flex rows add contributions with the wrap minimum taken
separately. Single-line columns take maxima. For a wrapping column the
exception forms lines at the widest item's contribution. A column's
automatic block minimum uses the indefinite basis constraint for ordinary
CSS children (Blink `flex/flex_layout_algorithm.cc:799-810`). The grid
adapter runs the pinned column sizer with baseline placement unavailable.
Ratio transfer and automatic minimum settlement use `ratio.rs` outside
the retained pair.

The observer records the root request after the viewport adapter. A
subtree replay receives that request. A width probe is horizontal, and
a size request at an intrinsic limit is distinct from a request made
inside the traversal. D084–D095 and D397 are still in force.

## Failure evidence

- Before the pair store, twelve generated padded blocks of typed rows
  and text made 48 excess width runs. The descendant edit made another.
  A keyword followed by its exact equivalent missed. Height changes
  doubled the runs for a block whose text child ignored its percentage
  height. The height-dependent leaf needs both entries.
- A baseline-aligned two-column grid ran two child size probes in the
  ordinary grid view. The column-only adapter answers 35 and 63 px with
  no child size or placement. Flex placement previously retained an open
  keyword instead of the resolved 89 px width.
- The observer counts executions in the generated tree separately from
  checking the numbers. `IntrinsicHeight` keys on available height and
  causes repeat traversals. `IntrinsicLayout` executes a real placement
  in the width path. Both mutations fail the work check.
- Issue 1125 reproduced in the release `overflow_measure::hoisted_edits`
  harness. The first boundary job allocated two one-byte diagnostic
  flags. Reading existing slots only leaves all four schedules at
  3 calls, 2 misses, 2 overflow steps and 5 allocations for a shrinking
  label at 100, 1,000 and 10,000 rows. The assertion is unchanged.
- Atomic inline objects initially used 49 px on both shaping passes.
  The fixture now observes 21 px for min, 49 for max and one child run.
  A debug assertion rejected a wrapping column entering preliminary
  layout. It shares only line formation and sizing with placement. At
  heights 25, 40 and 25 the maximum widths are 54, 30 and 54, with two
  runs and no child placement.
- The edit generator caught unnecessary height entries at seeds 248,
  290 and 2000032. A child's own dependence on height propagates only
  where the parent can actually pass a height by percentage or stretch.
  A style-fixed contribution also stopped the old 1033 fixture from
  creating a boundary. Only a contribution reading content prevents
  that boundary now. The size-only mutation is still caught.

## R2 and R3

The model traces the default 18 seed trees on four schedules, with no
seed waiver. The original flow-root at seed 1000000 ran seven distinct
measures, four originating in width work. The seed 1 row-wrap overrun
had already stopped reproducing on the RATIO base. A separate test
requires both target shapes to exist, have a model bound of two, run
at most two measures and have zero intrinsic-origin measures on each
schedule. The model also rejects any overrun with an intrinsic origin
or on any row-wrap or flow-root. Issues 1111 and 1112 are resolved.

The report reads `[32, 0, 256, 0, 0, 0]`. Across the four schedules
there are 32 over-bound nodes, no second layouts, 256 repeated requests
or equal splits, no unequal merges, no overrun involving intrinsic
measures and no over-bound row-wrap or flow-root. Eight unequal answers
in the starting replay came from feeding raw viewport inputs directly
to ratio subtrees on seeds 1000003 and 3000001. The observer and replay
now start at the same node input. The uncached available-width observer
test uses D430's cold precision, which judges raw identity. Live D397
still rejects two runs in the same projected cell.

Eight nodes per schedule run three actual size proposals against two.
IMA-KEYS has the raw inputs in issues 1126 and 1127.

| Seeds | Requests to investigate |
| --- | --- |
| 3, 1000000 | Single-line columns at inline sizes 66 and 6 see different available block keywords and a both-axes measure. |
| 2000001 | A block gets widths 60, 40 and 158. A ratio wrapping column gets widths 44, 44 and 112. |
| 3000000 | A grid, leaf and two typed columns each see three height proposals under baseline ancestors. |

## Verification and workload

Built locally on macOS with `SHADCN_RS_AGENT=IMA-INTRINSIC` on
`a3f9ba7b`. The 5,000-row release `layout_bench` measured 60,003 nodes
with a seven-thread pool. Sequential and parallel each ran 145,006
misses against the 170,007 ceiling and exactly 60,000 leaf measures.
These are deterministic counts. No timing or instruction claim is made.

The edit generator covers 674 seed trees with 24 edits on each of four
schedules, plain and with `GUI_COLD_CHECK=1`. The same filter includes
the scaling gate, baseline and allocation checks, and the IMA observer.
The pre-existing ignored 1085 slope diagnostic belongs to IMA-KEYS.
The focused release overflow checks include the shrinking-label budget,
hoisted edits, row edits and initial containing block edits. All four pass.

In both modes all 6,688 Taffy cases agree. Chrome layout has 57 matches
and the existing intentional CoreText advance difference on
`text_single_line`. All 23 one-pass fixtures and the 661-case ratio
matrix pass. The scoped `tools/check.sh` passed with the paths below.
No full suite, component verdict or git write was run.

The CSS adapter resolves intrinsic limits before size lookup. An unbounded
typed hug is also carried as MaxContent. In typed placement and inherent
leaf placement without a CSS keyword it stays open, preserving fill
semantics and the single label measurement in 1125. A definite ratio
transfer, block-dependent grid or height-reading leaf keeps its own
sizing path. No components or demos changed.

## Merge paths

```
crates/gui/src/layout/engine/block.rs
crates/gui/src/layout/engine/cache.rs
crates/gui/src/layout/engine/flex.rs
crates/gui/src/layout/engine/grid.rs
crates/gui/src/layout/engine/inline.rs
crates/gui/src/layout/engine/intrinsic.rs
crates/gui/src/layout/engine/mod.rs
crates/gui/src/layout/engine/row.rs
crates/gui/src/layout/engine/trace.rs
crates/gui/src/layout/engine/typed.rs
crates/gui/src/layout/engine/typed/tests.rs
crates/gui/tests/typed_layout.rs
docs/m10/ima-intrinsic-handoff.md
```

contract-tests: typed_layout::{intrinsic_pair_runs_once_across_keywords_and_heights, intrinsic_generator_catches_layout_and_height_key, intrinsic_keyword_is_exact_before_measure_lookup, intrinsic_pair_invalidates_on_a_descendant_edit, intrinsic_flex_contributions_resolve_before_placement, intrinsic_width_never_asks_for_a_line_height, intrinsic_wrapping_column_sums_line_widths_at_its_own_height, intrinsic_inline_uses_the_corresponding_atomic_contribution, intrinsic_grid_columns_skip_baseline_placement, intrinsic_block_uses_height_only_when_a_child_consumes_it, intrinsic_row_wrap_and_flow_root_stay_within_two_measures, ima_trace_seeded_model_report, ima_trace_ratio_chain_diagnosis, typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit, the_bridge_region_scales_by_a_constant_factor, work_is_the_same_on_every_schedule, a_boundary_whose_baseline_moves_moves_what_aligns_on_it, the_referees_catch_a_boundary_judged_by_its_size_only, a_panic_in_a_measure_leaves_the_next_pass_whole, layout_allocates_nothing_steady_and_a_constant_on_change}, cache_precision_tests::seeded_questions_get_a_fresh_nodes_answers, typed::tests::intrinsic_flags_skip_the_leaf_pair_shortcut, overflow_measure::hoisted_edits, chrome_layout::{layout_matches_chrome, one_pass_fixtures_match_chrome, class58_ratio_matrix}, taffy_fixtures::taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree

## r2

### D437

A child's intrinsic width must predict the width used for placement. Flex
uses one `construct_items` with a statically dispatched `Asks` context.
Both paths use the same stretch eligibility, border-box basis, hypothetical
main size and limits. The column basis and the main-size contribution
also use the same cross-axis keyword limit. The intrinsic context can read
styles and request child widths. The wrapping column alone needs line
formation at the widest contribution. It does not call `preliminary`.

Grid runs the pinned track sizer in horizontal mode, including explicit
tracks on an empty grid. Block keeps its own float accumulator, sharing
`clears`, `shares_bfc` and `margins` with placement. An indefinite margin
basis contributes zero to the percentage term of a calc. Root keywords
resolve before viewport stretch. Ratio transfer, including the content
floor in the reverse direction, stays in `ratio.rs`. A ratio container's
vertical content probe with an indefinite block basis uses the same
block limit as the flex basis. Ordinary columns again ask for the
min-content main-size suggestion.

The additional Blink sources under the r1 prefix are
`flex/flex_layout_algorithm.cc:277-288,2920-2943,2967-3038,3056-3085`,
`grid/grid_layout_algorithm.cc:263-280,617-620` and
`block_layout_algorithm.cc:384-545`. Taffy's stretch preconditions differ
between `references/taffy/src/compute/flexbox.rs:1054-1067` and
`:1668-1673`. Its block size shortcut at
`references/taffy/src/compute/block.rs:479-492,650-655` can omit a float
whose clearance is still read by a sibling.

### Red to green

The 13 original review regressions failed in both modes on the r1 code.
The checked-in Rust tests exercise direct requests and actual boxes.
The HTML control was run with local Chromium 145.0.7632.109 in headless
mode with `--dump-dom`. Each endpoint of `cold_pair` uses a fresh
`TaffyTree` laid out at an extreme. It never invokes the retained engine.
Assertions pin both the raw Taffy control and the Chrome result. The
observer's replay of individual questions remains a cache check.

| Chromium control | Chrome min / max in px | Taffy when different |
| --- | --- | --- |
| block, flex, grid and positioned root keywords | 40 / 60 | |
| min-content and max-content item in block, row, column and grid | 40 / 40 and 60 / 60 | row max-content 40 / 60 |
| max, min, padded and basis | 30 / 30, 50 / 50, 50 / 50, 70 / 70 | max 100 / 100, min 80 / 80 |
| keywordBase, preferredBase and basisFloor | 40 / 40, 40 / 40 and 35 / 35 | preferredBase 80 / 80 |
| auto, calc | 0 / 0 and 35 / 35 | |
| clear, bfc | 80 / 80 and 70 / 120 | 80 / 130 and 70 / 70 |
| tracks | 94 / 94 | 0 / 0 |
| ratioblock, ratioflex | 120 / 120 | 60 / 60 |

The text cases give 21 and 77. A definite 10 px flex basis with a
max-content preference originally gave 60 instead of the 40 px automatic
minimum. The shared item construction now requests its content floor
before capping it by the preferred width.

A height-reading leaf uses the ordinary proposal cache with the height
it actually receives. Finite widths go directly to the leaf. Endpoint
requests retain both computed answers under their respective proposals.
The alternating 20, 80, 20 px test gets widths 84, 21, 84 for both the
horizontal and both-axis requests. Seed 3 originally ran the same open
width twice below a wrapping column. It now runs once.

The pair store keeps one entry per projected inner block size, with a
single inline entry for a height-independent node. It uses second chance
on a new input and protects every key used in the current pass. The
wrapping-column test makes 1,000 viewport changes. A separate test holds
20 simultaneous proposals, reuses the first, then checks a maximum of
16 retained entries on each of 1,000 subsequent changes. That test
first failed at height 21 because the synthetic parent lacked a pass ID.

The 64-seed control varies item and root keywords, content-box bases,
auto cross margins, clear, empty tracks and calc margins. The stale-rule
test first failed its positive detection assertion. With the mutation
enabled, ignoring an item's keyword now disagrees with fresh Taffy
layout. The two r1 mutations still detect placement during a width
question and keying an independent width on available height.

### Seeded Taffy comparisons

All five F2 tests failed before this round. Their seeded trees, edits,
schedules and bitwise box comparisons remain intact. The test-only
adapter asks Taffy for item sizes at the two extremes, then supplies the
Chrome inline constraint to Taffy placement. The unmodified TaffyTree
comparison for trees with no exception also passes.

The additional controls in `crates/gui/tests/typed_layout/intrinsic_chrome.html`
record the exception classes. A nowrap row and an auto grid give 85 / 125,
a wrapped row 40 / 125, a column 40 / 60 and a wrapping column 30 / 54.
Its outer limit clamps the latter to 30 / 48. Cyclic percentages give
70 / 90 in the row and 40 / 60 in the block. A hidden item leaves a
single gap, giving 73 / 73. Chrome 145 does not implement balanced flex
lines. The small generated cases use exhaustive partitions to check
Taffy's existing minimum squared line-size rule.

In the rectangle controls, text wraps at its capped 40 px width to
20 px tall. A column's max-content child is 60 × 10 inside a 30 px
column, and the auto-margin child is 60 × 10 inside 80 px. A 50 px
fit-content root is 20 px tall. A block with 5 px padding on each side
has a 10 px floor. A float inside a 5 px box still clears a sibling,
giving the outer flow root a height of 15 px. The oracle runs that
shared-context placement when Taffy's size shortcut would skip it.

Block seed 4, edit 8 kept stale text overflow below a float. An uncached
placement in a shared context has no answer for local verification.
Deferred edits now propagate that obligation to the parent. The new
regression compares the resulting box with a cold tree.

### Measures and merge scope

The first release benchmark was one miss over budget at 145,007. The
small table reproducer exposed distinct min and max block probes
returning 20 px each. In the stretched-column fast path a vertical
answer can ignore available height when each item actually gave equal
endpoint measurements at the same width and the definite-space sum
also agrees bit for bit. The negative control gives 40, 10 and 40 px.
The general flex algorithm and the independent oracle still issue the
automatic minimum separately.

The 5,000-row release workload has 60,003 nodes and a seven-thread pool.
On `8d460a05` at load 4.65 on 10 CPUs it repeated the pre-merge result
of **145,005 misses and 60,000 leaf measures**
in each of sequential and parallel. The ceiling is 145,006. Issue 1125
still has 3 calls, 2 misses, 2 overflow steps and 5 allocations on the
hoisted shrink at 100, 1,000 and 10,000 rows. Issue 1128 has 3 layout
misses for span hover, 2 setups, 1 unmount, no bindings and 3 anchor
visits. Steady has zero for each. Issue 1129 is resolved. Temporary
diagnostic panics and tree dumps are gone.

The four-schedule model reads `[28, 0, 260, 0, 0, 0]`. There are **zero
intrinsic-origin overruns**, zero overruns on row-wrap or flow-root,
zero extra layouts and zero unequal merges. The remaining 28 overruns
are ordinary measure proposals in the IMA-KEYS scope of 1126 and 1127.
The older D084–D095 and D397 rules remain in force.

The scoped check caught an unintended public API snapshot change when
the pass ID lived in `Stats`. Private `RunStats` carries the ID alongside
the counters through worker jobs. The public statistics type and its
snapshot stay unchanged.

### r2 verification

The final base is `8d460a05` (HANDLE-WORKLIST). The merge did not
touch any of the 21 paths below. The run uses macOS with
`SHADCN_RS_AGENT=IMA-INTRINSIC`. The release build reports 18 warnings
in five unrelated files. GUI issue 1130 records the reproduction.

Plain and `GUI_COLD_CHECK=1` both passed the 19 intrinsic regressions,
the five seeded F2 comparisons and the 25 focused unit tests. The
generator checked 674 trees with 24 edits on all four schedules in
each mode. The existing ignored 1085 diagnostic remains with IMA-KEYS.
Both modes passed all 6,688 Taffy fixtures, all 23 Chrome one-pass
fixtures and the 661-case ratio matrix. Of the 58 Chrome layout
fixtures, 57 match and `text_single_line` retains the documented
CoreText advance difference.

The scoped `tools/check.sh` passed on these 21 paths, including the
public API check and all-target Clippy with warnings denied. Both
generator runs reported 63 passes and one ignored diagnostic. Two
additional checks, `rows_with_absolute_items_lay_out_as_taffy_after_every_change`
and `grids_with_absolute_cells_lay_out_as_taffy_after_every_change`,
also passed plain and cold. Their Cargo launches stalled while Clippy
was running (FORGE 1115). I stopped those launches and ran the two
filters with `--exact` on the same binaries built for F2.

### r2 merge paths

```
crates/gui/src/layout/engine/block.rs
crates/gui/src/layout/engine/cache.rs
crates/gui/src/layout/engine/cache_precision_tests.rs
crates/gui/src/layout/engine/flex.rs
crates/gui/src/layout/engine/grid.rs
crates/gui/src/layout/engine/inline.rs
crates/gui/src/layout/engine/intrinsic.rs
crates/gui/src/layout/engine/mod.rs
crates/gui/src/layout/engine/position_tests.rs
crates/gui/src/layout/engine/ratio.rs
crates/gui/src/layout/engine/row.rs
crates/gui/src/layout/engine/stack.rs
crates/gui/src/layout/engine/trace.rs
crates/gui/src/layout/engine/typed.rs
crates/gui/src/layout/engine/typed/tests.rs
crates/gui/tests/block.rs
crates/gui/tests/common/oracle.rs
crates/gui/tests/typed_layout.rs
crates/gui/tests/typed_layout/intrinsic_chrome.html
crates/gui/tests/typed_layout/intrinsic_chrome.rs
docs/m10/ima-intrinsic-handoff.md
```

contract-tests: retain the r1 line and add typed_layout::intrinsic_chrome::{review_root_abs, review_calc, review_wrap_history, review_flex, review_keyword, review_float, review_grid, review_ratio, review_available, review_auto_margin, review_basis_content_box, review_text_keyword, review_tall, intrinsic_automatic_minimum_uses_content_for_a_definite_basis, intrinsic_height_dependent_contribution_and_width_do_the_work_once, intrinsic_generator_checks_fresh_layout_and_detects_a_stale_keyword_rule, intrinsic_resize_history_respects_active_height_queries, intrinsic_table_body_does_not_repeat_an_indefinite_probe, intrinsic_column_keeps_distinct_block_limits_when_an_item_reads_them}, flex_rows::flex_rows_lay_out_as_taffy_after_every_change, flex_columns::flex_columns_lay_out_as_taffy_after_every_change, flex_wrap::wrapping_flex_lays_out_as_taffy_after_every_change, grid_rows::grid_rows_lay_out_as_taffy_after_every_change, block::block_flow_lays_out_as_taffy_after_every_change, flex_rows::the_oracle_is_taffy_where_no_exception_applies, block::intrinsic_text_edit_below_a_float_reaches_the_placed_box, span_measure::gui_span_measure, position_tests::{equal_relayout_answers_are_unchanged_on_each_miss_path, seeded_layout_unchanged_matches_fresh_layout_diffs}

## r3

### Shared main-axis sizing (D438)

On `54b7767f`, the general flex algorithm and the single-line row use
the same inline arithmetic in `crates/gui/src/layout/engine/flex_item.rs`.
The functions have no tree access, child calls, allocation or dynamic
dispatch. The row keeps its scratch buffers and issues its own probes.
A definite auto basis now stores the adjusted preferred size in the
row item, so planning and execution read the same value.

| Rule | Shared functions | General flex and intrinsic | Single-line row |
| --- | --- | --- | --- |
| Content-box adjustment and used basis | `adjustment`, `adjusted_basis`, `flex_basis` | `flex.rs:834,1032,1323` | `row.rs:586,630,747` |
| Need for a content probe and resulting minimum | `minimum`, `resolved_minimum` | `flex.rs:1108,1330` | `row.rs:709,753` |
| Inner and outer hypothetical size | `hypothetical` | `flex.rs:1337` | `row.rs:774` |

The same module owns contribution limits, the line-length floor and the
final target clamp. The row still distributes free space. Its container
constraints and cross-axis sizing are separate from the item's main
size. Ratio transfer stays in `ratio.rs`. The intrinsic context's set of
child questions did not change.

Blink uses the hypothetical border-box size for an inflexible item
(`flex/flex_layout_algorithm.cc:2969-3019` under the Chromium path above).
Servo resolves the preferred size and basis before clamping
(`references/servo/components/layout/flexbox/layout.rs:2403-2416,2472-2474,2643-2689`).
Taffy uses different addition orders for the basis floor and the minimum
floor. We preserve both (`references/taffy/src/compute/flexbox.rs:1207-1222,1251-1268`).
Its basis test checks the placed items themselves
(`references/taffy/tests/hand_written/measure.rs:283-310`).

### Red to green

`intrinsic_chrome::d437_item_construction` keeps the reviewer's 800 × 600
block, max-content row, 20 px item, 100 px basis, zero minimum, 30 px
maximum and keyword control. A test-only mutation observes the call
path through the result. This works even when the compiler inlines
the functions and the stack has no symbol for the call.

Both tests first failed plain and cold with the mutations unwired.
After general flex adopted the shared function, before changing the
fast row, disabling the maximum moved the pair and parent to 100 px
but left the item at 30 px. The test exited 101 in both modes.

| Path | Pair | Row | Placed item |
| --- | --- | --- | --- |
| Chrome 145 and ordinary execution | 30 / 30 | 30 | 30 |
| Shared `UnclampedFlexItem` with the r2 row | 100 / 100 | 100 | 30 |
| Shared `UnclampedFlexItem` with the r3 row | 100 / 100 | 100 | 100 |
| `StaleRowBasis` only in the fast row | 30 / 30 | 30 | 100 |
| Keyword control with the stale row enabled | 40 / 40 | 40 | 40 |

`intrinsic_generator_rejects_a_stale_row_basis` checks the original
case and 32 seeded maximums. The local copy fails the placed-item
golden even when the parent and both endpoints still agree.
Chromium 145.0.7632.109 ran the checked-in HTML with `--dump-dom`.
For every maximum from 21 to 99 px at both limits, the row and child
matched the maximum. The 158 comparisons returned `inflexibleRows: []`.

### Measures

I used the 1.01 multiplier proposed in open PERF-DX issue 1097.
The release builds used default features on the same macOS checkout.
The before build includes GUI-HYGIENE and all r2 changes. GUI-HYGIENE
resolved issue 1130. Both release builds compiled without the r2 warnings.

| 5,000 rows, 60,003 nodes | Before | After |
| --- | ---: | ---: |
| Median retired instructions per seven cold layouts | 7,311,703,049 | 7,275,554,566 |
| Misses per cold layout | 145,005 | 145,005 |
| Leaf measures per cold layout | 60,000 | 60,000 |

Each median uses seven uninterrupted invocations of
`GUI_LAYOUT_THREADS=1 /usr/bin/time -l <layout_bench> 5000 cold1 7`.
The ratio is **0.99506**, below 1.01. The one-minute load on 10 CPUs
was 4.86 before and 4.87 to 4.80 after. I used separate before and
after sets. An attempted interleaving with suspended before processes
undercounted instructions, so I discarded that trial. The independent
`5000 measure` run confirmed the same counts on both schedules with
one and seven threads.

### r3 verification

The generator checked 674 seeds × 24 edits × four schedules, plain
and with `GUI_COLD_CHECK=1`. Each run passed 65 tests and left the
existing 1085 diagnostic ignored. The IMA report stayed at
`[28, 0, 260, 0, 0, 0]`, with **zero intrinsic-origin overruns** and
zero row-wrap or flow-root overruns. The 28 ordinary measure overruns
remain with IMA-KEYS (1126 and 1127).

Both modes passed the 21 intrinsic tests, the 25 focused unit tests,
the five F2 oracle comparisons, all 6,688 Taffy fixtures, all 23 Chrome
one-pass fixtures and the 661-case ratio matrix. Chrome layout had
57 matches and the existing `text_single_line` CoreText difference.
Both `row.rs` and `flex.rs` call the same nine entries in `flex_item.rs`.
The r3 edits leave D084–D095 and D397 in place.
The scoped `SHADCN_RS_AGENT=IMA-INTRINSIC tools/check.sh` passed with
all 22 paths below, including all-target Clippy with warnings denied.

### r3 merge paths

The complete task has 22 paths including the new shared module.

```
crates/gui/src/layout/engine/block.rs
crates/gui/src/layout/engine/cache.rs
crates/gui/src/layout/engine/cache_precision_tests.rs
crates/gui/src/layout/engine/flex.rs
crates/gui/src/layout/engine/flex_item.rs
crates/gui/src/layout/engine/grid.rs
crates/gui/src/layout/engine/inline.rs
crates/gui/src/layout/engine/intrinsic.rs
crates/gui/src/layout/engine/mod.rs
crates/gui/src/layout/engine/position_tests.rs
crates/gui/src/layout/engine/ratio.rs
crates/gui/src/layout/engine/row.rs
crates/gui/src/layout/engine/stack.rs
crates/gui/src/layout/engine/trace.rs
crates/gui/src/layout/engine/typed.rs
crates/gui/src/layout/engine/typed/tests.rs
crates/gui/tests/block.rs
crates/gui/tests/common/oracle.rs
crates/gui/tests/typed_layout.rs
crates/gui/tests/typed_layout/intrinsic_chrome.html
crates/gui/tests/typed_layout/intrinsic_chrome.rs
docs/m10/ima-intrinsic-handoff.md
```

contract-tests: retain the r1 and r2 lines and add typed_layout::intrinsic_chrome::{d437_item_construction, intrinsic_generator_rejects_a_stale_row_basis}. Keep flex_rows::flex_rows_lay_out_as_taffy_after_every_change, flex_columns::flex_columns_lay_out_as_taffy_after_every_change, flex_wrap::wrapping_flex_lays_out_as_taffy_after_every_change, grid_rows::grid_rows_lay_out_as_taffy_after_every_change, block::block_flow_lays_out_as_taffy_after_every_change, typed_layout::{typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit, ima_trace_seeded_model_report}, chrome_layout::{layout_matches_chrome, one_pass_fixtures_match_chrome, class58_ratio_matrix} and taffy_fixtures::taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree.
