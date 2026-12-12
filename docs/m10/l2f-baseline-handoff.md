# L2F-BASELINE r1

## Contract

A nested baseline row uses the provisional child proposal to measure the line. It
places each child once, at the final proposal. The same bound covers grid shims,
ratio sizing, absolute children and edits while a verification is pending.
This implements ADR-0055 §2 under D402, D418 and D430.

- `SizeAnswer` preserves both optional baselines. Verification compares the
  complete answer. The cold observer compares both offsets by their bits.
  A matching final answer supplies a later measure without a run. Placement
  movement still distinguishes a first-line change from a last-line-only change.
- Typed lines and stacks, blocks, inline boxes and CSS flex use measured lines
  and resolved offsets. Stretch can change the line after the content probe.
  The grid adapter uses Taffy 0.15.1's alignment arithmetic in a dry view,
  translates provisional child requests to measures and suppresses placement
  and track writes. Its recognition of the two min-content limits in
  `resolve_item_baselines` should be checked on a Taffy upgrade.
- A ratio measures at its tentative height before placing at the settled one.
  The early stop protocol, D398 exception and issue 1084 waivers are gone.
  An invalidated parent defers pending jobs on dirty paths until it supplies
  the new proposal. The viewport pass owns root placement. A verification
  with several candidate measures of the same kind asks the parent for
  current proposals. This trades a possible parent visit for avoiding
  replay of stale widths.
- D430 keeps height on a both-sizes answer when width or line offsets depend
  on it. CSS containers are conservative. Typed parents account for affected
  slots as children settle. D372 needs a complete measure at the same width.
  The zero-height collapse-through guard stays. A width-only question to a
  non-wrapping flex column can skip main sizing when its width ignores height.
- The pass referee checks the projected live cells and counts finite heights.
  The sequential `Precision::Off` rebuild retains independent raw repetitions,
  strict counts, tripwires and layout counts. It has no live cell or region budget.
  Retained edits and fresh production passes both run the full gate.

## Peer evidence

Blink's LayoutNG box fragment exposes both offsets in
`references/chromium/third_party/blink/renderer/core/layout/physical_box_fragment.h:152-163`.
Its wrapping flex test compares the two baselines on each line
(`flex/flex_layout_algorithm_test.cc:1073-1092` in that directory).
Compose returns alignment lines on the measure result and reads them from it
in `references/androidx/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/layout/MeasureResult.kt:22`
and `node/LayoutNodeAlignmentLines.kt:213-214` under the same UI directory.
The parent can query the measured child in
`references/androidx/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/layout/Measured.kt:32-35`.
Taffy checks the sum of placement and measured baseline in
`references/taffy/tests/hand_written/baseline.rs:32-75`.

## Evidence

All commands use `SHADCN_RS_AGENT=L2F-BASELINE` on macOS. The engine tests use
`cargo test -p gui --features testing` with named filters.

- Red before the change, the unignored issue 1084 filter failed on 31 seeds.
  Nested rows reached four layouts. Seed 2000009 repeated its width and
  min-content probes at height 15. The percentage-item repro also failed
  its one-layout assertion.
- Class 35 initially reported a missing 8 px line on the padded fixture.
  The cache lost both 5 and 15, and the matching layout missed. Grid shims
  placed a child twice. A stretch case measured 5 instead of 21.
- Seed 3000007 exposed the unsafe height substitution, with y 59 versus 99.
  The centered line at heights 20 and 40 must move from 11 to 21. The broken
  D372 variant delivers two wrong answers. The initial cell counter also
  merged exact and at-most widths of 56. The H pair is distinct under
  rule (a) and merges in the width-only cell under (b), as issue 1088 requires.
- The retained tree initially placed the root twice on seed 1, step 0.
  Seed 157, step 1, replayed widths 374 and 274 against an idle region
  root. Seed 445 in the typed projection unit test lost the percentage
  basis on a second projection. The width-only projection now drops that
  basis before resolving the limit. The cache test for a height-independent
  size with a height-dependent line also failed before the final guard.
- The generator detects provisional placement, placing during a ratio probe
  and dropping cached lines. The first two produce duplicate layouts. The
  last yields a wrong cached answer against an uncached execution even
  with identical sizes. The boundary variant detects a lost first-line change.
- The absolute child in issue 1087 records one layout at each of widths 400
  and 300. IMA-TRACE had already closed that issue under D420.

The live generator now checks the retained tree, a fresh tree on the
current schedule and a separate sequential referee after every edit.
`TYPED_ALL=1` covers 637 seeds, 24 edits per tree and four schedules.
The #1084 filter checks 2000009 and all 75 seeds in 3000000..3000075
with no ignored case or subtree exception.

Green in both modes, all 45 selected `typed_layout` tests passed with
zero ignored, including both generator filters, the depth and width
scaling gate and the deliberately broken variants. Guard shows 1084,
1087 and 1088 fixed and no open L2F-BASELINE issues.

The 19 focused library tests passed plain and with `GUI_COLD_CHECK=1`,
including the 20,000 projection inputs. All three selected `chrome_layout`
checks and the retained-tree `taffy_fixtures` comparison passed in both
modes. Existing Chrome boxes stayed unchanged. The new nested fixture
uses Chrome 145 boxes from `node crates/shadcn/verdict/layout.mjs nested_baseline --stdout`.

The scoped `SHADCN_RS_AGENT=L2F-BASELINE tools/check.sh` with every
merge path below exited 0, including formatting, Clippy, public API
checks and scoreboard ratchets.

## Measurement

`python3 tools/score.py --measure --only layout_bench` reported two cases,
zero regressions and zero failed commands. The release harness used 5,000
rows and 60,003 nodes. Both sequential and parallel runs had 170,007 cold
misses and 60,000 leaf measures, equal to the starting count.
The D372 allocation fixture retains the original ratio leaves and adds
a start-aligned row with a complete measure to reuse. It recorded 5,809
allocations with precision off and on, 4,001 versus 3,601 misses and
1,400 leaf measures in both runs.

## r2

### Deferred work and complete answers

The pending jobs run locally when the parent can rely on the previous
proposals. An invalidated parent, or one with several jobs where an
in-flow sibling can change the proposal, waits for the next top-down
placement. Both paths collect the child's positioning requests, anchor
moves, overflow changes and hoisted slots. The owner receives that work
even if every flow answer compares equal. Independent fixed boundaries
still run locally.

A leaf gets the same inset-adjusted content constraints for a measure and
a layout. An assigned size can mask the content's extent. Placement asks
for the intrinsic extent in the final space, and a zero-height block checks
for line content before allowing margins to collapse through it.
`MeasureReads::baseline_reads_height` defaults to true for undeclared
custom measures. Text, Input and Image declare false. Stretch propagates
a custom leaf's dependency to its parent.

The live cell gate charges each execution of the projected question.
`Precision::Off` still checks raw repetition. ADR-0027 has the original
two-column usage count and the current rule in the three-column table.

For #1116, the trace showed the label and its fixed row each replaying
both a measure and a placement. A placement verifies the B answer once
when the key, mode, context and full measure agree and it covers at least
the same available heights. A distinct probe keeps its own check.

### Red then green and broken variants

The new seeded tests in `typed_layout/baseline_edits.rs` and
`overflow_measure.rs` first ran against the r1 engine. Each regression
failed plain and with `GUI_COLD_CHECK=1`. The same filters pass in both
modes on r2.

| Broken behavior exercised | Red evidence | Passing check |
|---|---|---|
| Place sibling jobs before a growing hug settles | The fill ran two layouts in one pass | 24 paired edits in both edit orders across four schedules. A 20 to 40 change leaves 60 for the fill, placed once |
| Clear a pending inset with the old proposal | Equal-width text left the absolute child at x 10 | 24 paired text and inset edits across four schedules. The first reaches x 30 and the boxes and overflow match cold |
| Shape at the border width for a measure | Height 24 vs 48, and a fixed-height last line 5 vs 13 | Both orders wrap real text at 50 in a padded 80 box and report lines 18 and 42. 32 generated padding cases check the last line |
| Derive a baseline from the old height | 10 vs a fresh 20 | 24 height pairs check stretch with live and cold keys. `Precision::Broken` must disagree. The default custom measure also keeps both lines |
| Count one slot for two executions | The trace showed B(=80 × =20) ran twice and accepted it | The direct counter and 16 generated mode switches fault live. Off faults only when the raw proposal also repeats |
| Replay a B already covered by placement | Hoisted shrink took 6 calls and 4 misses | 16 generated shrinks compare geometry to cold and hold the original budget of 4 calls and 2 misses |

During the fix the Taffy comparison caught clipped content, then four
zero-height margin cases. A direct leaf test reproduced an extent of
20 instead of 90. The intrinsic extent and zero-height checks now pass.
All 6,688 Taffy cases and the three filtered Chrome checks agree in both
modes, with no golden changes. All 25 selected library tests pass in both
modes.

### Measurements and issues

On macOS with `SHADCN_RS_AGENT=L2F-BASELINE`, both
`python3 tools/score.py --measure --only layout_bench` and
`python3 tools/score.py --measure --only overflow_measure` reported zero
regressions and zero failed commands across 2 and 24 cases respectively.
The release 5,000-row harness reported 170,007 cold misses and 60,000
leaf measures for both sequential and parallel placement. The release
`hoisted_edits` filter passed all nine rows plain and cold. Shrink took
4 calls, 2 misses and 2 overflow walks on all four schedules at 100,
1,000 and 10,000 rows. Both adorned cases took 2 calls and 1 miss.
Guard already recorded #1084, #1087 and #1088 as fixed. #1116 is now
fixed and the task has no open issues.

### Additional peer evidence

Compose retains child placement work when its parent is pending in
`references/androidx/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/node/MeasureAndLayoutDelegate.kt:316-350`.
Taffy compares relayout against fresh layout and checks padded constraints in
`references/taffy/tests/hand_written/relayout.rs:430-451` and
`references/taffy/tests/hand_written/measure.rs:60-90`.
Blink exercises padding in
`references/chromium/third_party/blink/renderer/core/layout/layout_box_test.cc:1403-1451`.

### Merge paths

The additional r2 claims are `crates/gui/src/layout/leaf.rs`,
`crates/gui/tests/typed_layout/baseline_edits.rs` and
`crates/gui/tests/overflow_measure.rs`. The two ADRs include the architect's
D430 changes. The Taffy version caveat from r1 still applies.

- `crates/gui/src/layout/engine/block.rs`
- `crates/gui/src/layout/engine/cache.rs`
- `crates/gui/src/layout/engine/cache_precision_tests.rs`
- `crates/gui/src/layout/engine/flex.rs`
- `crates/gui/src/layout/engine/grid.rs`
- `crates/gui/src/layout/engine/inline.rs`
- `crates/gui/src/layout/engine/leaf.rs`
- `crates/gui/src/layout/engine/mod.rs`
- `crates/gui/src/layout/engine/row.rs`
- `crates/gui/src/layout/engine/sizing.rs`
- `crates/gui/src/layout/engine/stack.rs`
- `crates/gui/src/layout/engine/trace.rs`
- `crates/gui/src/layout/engine/typed.rs`
- `crates/gui/src/layout/engine/typed/tests.rs`
- `crates/gui/tests/typed_layout.rs`
- `crates/gui/tests/typed_layout/ima.rs`
- `docs/adr/0027-a-typed-container-lays-out-in-one-pass.md`
- `docs/adr/0055-a-node-answers-three-questions-each-bounded-by-construction.md`
- `docs/failure-classes.md`
- `crates/gui/tests/chrome_layout/nested_baseline.html`
- `crates/gui/tests/chrome_layout/nested_baseline.chrome`
- `docs/m10/l2f-baseline-handoff.md`
- `crates/gui/tests/typed_layout/baseline_edits.rs`
- `crates/gui/src/layout/leaf.rs`
- `crates/gui/tests/overflow_measure.rs`

contract-tests: typed_layout::{typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit, issue_1084_baseline_rows_lay_each_node_out_once, baseline_generator_catches_provisional_placement, baseline_generator_catches_a_dropped_answer, baseline_at_a_new_height_must_match_a_fresh_measure, baseline_after_stretch_uses_the_resolved_line_height, baseline_grid_shims_measure_items_before_placement, baseline_cells_use_the_projected_proposal, baseline_height_probes_collide_only_under_rule_b, an_out_of_flow_child_of_a_baseline_row_is_held_to_one_layout, the_bridge_region_scales_by_a_constant_factor}, cache_precision_tests::seeded_questions_get_a_fresh_nodes_answers, chrome_layout::layout_matches_chrome, typed_layout::baseline_edits::{pending_siblings_use_the_final_proposal_once, pending_inset_and_equal_width_text_share_a_frame, padded_text_uses_content_width_in_either_order, padded_wrap_preserves_last_line_at_fixed_height, stretched_custom_leaf_reads_height_for_its_baselines, undeclared_custom_leaf_keeps_both_lines}, leaf::tests::a_known_content_height_does_not_cap_scrollable_overflow, overflow_measure::{hoisted_shrink_keeps_the_fixed_row_budget, hoisted_edits}, taffy_fixtures::taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree
