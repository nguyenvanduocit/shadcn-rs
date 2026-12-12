# SCROLL-OVERFLOW-RANGE handoff (engine lane, cap 3)

**Task:** SCROLL-OVERFLOW-RANGE. Issue 148, queue task 18 in docs/m10/issue-burn-2026-12-11.md.

**Canonical:**
- ADR-0042, "Overflow is not a layout answer". Its first "Revisit when" item is this task.
- CSS Overflow 3: the scrollable overflow rectangle.

## The issue (148)
- A scroll container takes its range from its direct children's margin boxes only (`crates/gui/src/layout/place.rs`,
  near lines 318-345 when filed; find the current site).
- So content that overflows a descendant cannot be scrolled to. Example: a label wider than its fixed row inside a
  ScrollArea.
- Chrome includes descendant scrollable overflow (CSS Overflow 3).
- ADR-0042 now gives every node a `layout.scrollable_overflow_rect` that equals a cold layout's. The engine keeps it
  as one accumulator.
- **Goal:** a scroll container's range is its padding box united with its own `scrollable_overflow_rect` (the
  descendants' overflow), as CSS Overflow 3 and Chrome define it. It must stay equal to a cold rebuild after every
  edit.

## What to do
- **Peer research.** Write a short note, docs/research-2026-12-12-scroll-overflow-range.md:
  - How Blink computes a scroll container's scrollable overflow from descendants. Cover `LayoutBox` scrollable
    overflow, padding-end handling, and what a clip or a nested scroll container cuts off.
  - One other peer, for example Servo/Stylo or Taffy's `scrollable_overflow`. Use refx first.
  - The edge cases that matter:
    - a nested scroll container contributes only its own border box;
    - `overflow: clip` / `hidden` descendants;
    - positioned descendants;
    - transforms (none yet, per ADR-0042);
    - inline-end padding;
    - RTL / negative overflow, which is not scrollable to the start side.
- **Red failure-class tests first.**
  - Write them in a new `crates/gui/tests/scroll_overflow_range.rs`: a label wider than its fixed row inside a scroll
    area must give a range that reaches it, matching a Chrome golden if `chrome_layout` has the harness.
  - Add an edit that grows and then shrinks that descendant. Live must equal cold, and the offset clamps as Chrome
    does.
  - Show each test fails on HEAD.
- **Generator and referee.** Extend the layout generator (or the scroll one, if it exists) so the cold referee
  judges scroll ranges with descendant overflow. Prove it with a broken variant, for example "range from direct
  children only".

**Measures:**
- LAYOUT-MEASURE and the scroll measures must not rise.
- A scroll range update must not re-walk descendants. It reads the container's own accumulated rect.

**Verdict:** run verdict on the scroll-area and message-scroller demos in vega only. Report any score change.
Deliberate improvements go in better.tsv.

## Rules
- Edit only with Edit/Write. No git writes. No /tmp. Prefix cargo with `SHADCN_RS_AGENT=SCROLL-OVERFLOW-RANGE`.
- Run filtered tests only, plain and with `GUI_COLD_CHECK=1`. Keep the tree compiling.
- **Collision with L2F-GATES.** L2F-GATES (paused for an architect decision) has uncommitted edits in
  `crates/gui/src/layout/engine/{cache,typed,mod}.rs`, `crates/gui/tests/typed_layout.rs`,
  `crates/gui/examples/layout_bench.rs` and `tools/measures.txt`. Do not edit those files. If the fix needs the
  engine's overflow accumulator changed, stop and tell the orchestrator.
- **Claimed for this task:**
  - `crates/gui/src/layout/place.rs`
  - `crates/gui/tests/scroll_overflow_range.rs`
  - this handoff
  - the research note
- **Handback:** append "Round 1 (engineer)" here with the class → test table, the referee and broken variant, the
  results, the merge paths and a `contract-tests:` line. Do not request the merge.

## Engineer handover, 2026-12-12 (the Claude engineer hit a rate limit mid-edit)

**Scope widened (orchestrator).** The range is right only if the overflow it reads is right, so this task also
covers:
- **Gap 1:** the CSS algorithms pad only the in-flow margin bounds with end padding, as Blink and current Taffy do.
  Descendant overflow is not padded.
- **Gap 2:** overflow is recorded in one frame everywhere, the inline-start frame, mirrored in RTL.
- **Block-end margin:** follow Chrome, which includes an in-flow child's block-end margin in the range. Current
  Taffy's `block_end_margins_do_not_extend_scrollable_overflow` says the opposite.

**Done before the stop (uncommitted, may not compile):**
- **Chrome goldens and harness:**
  - `chrome_layout.rs`: fixtures can set `direction`, and a `.chrome` line may carry `scroll sx sy` (±1 px).
  - `verdict/layout.mjs` writes the scroll ranges.
  - New fixtures `scroll_descendant{,_rtl}.{html,chrome}` (Chrome 145). `overflow.chrome` was regenerated; only its
    `scroll 90 70` changed.
  - `layout_matches_chrome` is red on HEAD: gui gives a range of 0 where Chrome gives 110, 210, 110/210 and 70/70.
- **In progress:** edits in `place.rs`, `flex.rs`, `grid.rs`, `overflow.rs`, `row.rs` and `stack.rs`. The engineer's
  plan:
  1. Use the inline-start frame.
  2. `place.rs` reads the container's own `scrollable_overflow_rect`.
  3. End padding applies to the in-flow bounds only.
  4. Stack and block's mirrored children use the inline-start frame in RTL.
  5. Replace bit-equality with Taffy 0.15.1 by an overflow-model referee.
- **Last note:** "In RTL the gutter is on the left, so it must be subtracted there too."
- **Held files:** `typed.rs` (end padding and a mirrored x origin in RTL) and `mod.rs` (a direction-differs flag in
  `overflow::Frame`) wait until L2F-GATES merges (merge request #39).

**Next:**
- Get the tree compiling.
- Finish steps 1–5.
- Write the red tests and the referee with its broken variant.
- Make chrome_layout, taffy_fixtures and the overflow tests pass. Record each fixture changed on purpose.
- Then do the `typed.rs`/`mod.rs` parts once #39 is merged.

## Round 1 (engineer)

Issue 148 now reads the scroll container's retained overflow. Placement subtracts the client size to get the
reachable distance. The direct-child walk serves tracked handles and virtual-list placement. A plain scroller
reads its range in constant time. The engine stores padded in-flow margin bounds in the stable part of the
union and updates escaping content through ADR-0042's existing index. MR 39 merged at `bd217e5d` before the
typed and positioned paths changed.

| Class | Repro and red result | Fixed result |
|---|---|---|
| 7, nesting | `chrome_layout::layout_matches_chrome` on the new descendant fixtures. The original range was 0 where Chrome measured 110 horizontally or 210 vertically. | The visible descendant reaches both ends. The nested scroller and hidden wrapper contain their own overflow. |
| 7, coordinate frames | Opposing child directions yielded 110 instead of 0. The bordered descendant yielded 100 × 100 instead of 113 × 107. Placement also put a relatively positioned RTL row at x=90 instead of 70 despite its correctly calculated range of 130. | Placement uses the layout algorithm's physical position, including the relative inset. Both mixed-direction cases and the bordered descendant match Chrome. |
| 9 and 11, edits and independent range | `descendant_range_and_offset_follow_seeded_edits` measured 0 instead of 110 with the direct-children-only placement variant. | A growing label extends the range. Shrinking it clamps the live offset. The expected end comes from the input width at every step. |
| 11, end padding | `typed_scroll_row_pads_its_in_flow_end_in_either_direction` measured 250 instead of 260 before the typed change. | Both directions give 260. The descendant fixture also covers the converse case, where padding the entire union would overshoot Chrome. |
| 13, per-row work | `overflow_measure::row_edits` and the scroll-space measures are existing budget checks. | At 100, 1,000 and 10,000 rows the escaping shrink takes four layout calls, two misses, one overflow walk and four scans. |

**Referees and fixture changes**

- CSS Overflow 3 §2.2 and Chrome's `scroll_descendant_rtl` give the typed referee its horizontal origin and
  child-direction reflection. It computes these from the generated directions, sizes and placed boxes. Same-direction
  overflow reaches 110, while the two opposing-direction examples reach 0.
- The typed referee unions the in-flow margin ends plus the container's padding separately from propagated content.
  Chrome's `scroll_descendant` measures 70 × 30 for the margins and 0 × 0 where padding a descendant would
  overshoot. Overlay slots have no in-flow margin bounds. New seeds starting at 4,000,000 put a wide label inside
  a fixed row under a padded scroller and vary the two directions independently. Existing seed streams and the
  1084 waiver keep their inputs. Live and cold overflow are still checked exactly after every edit.
- The Taffy XML and seeded CSS comparisons take placement and size from the independent Taffy tree. Their overflow
  referee walks those boxes, using border offsets, containment and the nearest positioned ancestor, as in Chrome's
  bordered and absolute fixtures. These tests keep Taffy's leaf measurement. The seeded range scenario separately
  checks the public scroll handle against its input geometry and caught the deliberately broken placement variant.
- New browser files are `scroll_descendant{,_rtl}.{html,chrome}`. Existing `overflow.chrome` gained the measured
  90 × 70 range. The border boxes in that existing fixture are unchanged.

**Vega verdict.** The two-page run scored 94/100 over 12 demos with zero FAIL classifications. ScrollAreaDemo
scored 100. PreviousContext scored 64.6 against its committed 69.5 floor, so the command exited 1. A control
run using the original direct-child range also scored 64.6. Existing POST-RELEASE issue 464 records
the same floor miss, and the existing D192 entry already explains the opening-position difference.

The 17 contract tests listed by L2F-GATES passed plain and cold, including the scaling gate and the 1084
waiver check. The generator judged 637 seeds on four schedules with 24 edits per seed. The 5,000-row
layout measure counted 170,007 misses and 60,000 leaf measures on both schedules. The 10,000-transform
scroll measure counted 10,000 resolve visits. The wheel measure recorded one placement and no chunk
recordings for the ordinary 10,000-row scroll.

The scoped `tools/check.sh` passed, including formatting, clippy and the scoreboard ratchets. The filtered
Chrome, Taffy XML (6,688 fixtures), block, flex, grid, typed overflow and scroll-handle tests passed plain
and with `GUI_COLD_CHECK=1`.

**Merge paths** (all relative to the repository root)

- `crates/gui/src/layout/place.rs` and `crates/gui/src/layout/engine/{block,flex,grid,inline,mod,overflow,row,stack,typed}.rs`
- `crates/gui/tests/{block,chrome_layout,flex_columns,flex_rows,flex_wrap,grid_rows,scroll_overflow_range,taffy_fixtures,typed_layout}.rs`
- `crates/gui/tests/common/{oracle,scrollable_overflow}.rs`
- `crates/gui/tests/chrome_layout/{overflow.chrome,scroll_descendant.html,scroll_descendant.chrome,scroll_descendant_rtl.html,scroll_descendant_rtl.chrome}`
- `crates/shadcn/verdict/layout.mjs`, this handoff, and `docs/research-2026-12-12-scroll-overflow-range.md`

contract-tests: scroll_overflow_range::descendant_range_and_offset_follow_seeded_edits,
chrome_layout::layout_matches_chrome, overflow::tests::typed_scroll_row_pads_its_in_flow_end_in_either_direction,
taffy_fixtures::taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree,
typed_layout::{typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit,
issue_1084s_seeds_keep_every_check_but_the_waived_count,the_bridge_region_scales_by_a_constant_factor},
overflow_measure::row_edits, scroll_space_measure, scroll_space_resolve_measure.

## Round 2 (engineer)

Chrome 145 measured the cases below. The two review reports give the round‑1 engine readings.
`chrome_layout::layout_matches_chrome` checks the public layout against all ten browser boxes
and scroll ranges in `scroll_inflow.chrome`.

| Review case | Round‑1 range (px) | Chrome and corrected geometry (px) |
|---|---:|---:|
| Claude F2, block and flex with 30 px relative insets | (30, 40) each | (20, 30) each |
| Claude F2, 300 × 300 grid tracks | (0, 0) | (120, 220) |
| Claude F2, 60 px margin collapsing out of a grandchild | (0, 0) | (0, 30) |
| Codex 1, column-reverse | 0 | 100 vertically, with a signed endpoint of −100 |
| Codex 2, child shifted down 50 px above 20 px end padding | 120 | 100 vertically |
| Codex 3, −30 px bottom margin above 20 px end padding | 70 | 50 vertically |
| Codex 4, unoccupied second grid row | 0 | 100 vertically |
| RTL row-reverse | 0 | 100 horizontally, toward the physical right edge |
| Claude F1, vertical ScrollArea with a 500 px descendant | sideways wheel moved 120 | Chrome kept (0, 0) on a 120 px sideways wheel and reached (300, 0) via `scrollTo(500, 0)` |

**Referee changes.** CSS Position §3.3 gives relative positioning two geometries. The CSS referee
lays out a second independent Taffy tree with relative insets removed to measure the normal-flow
position. The original tree supplies the painted border and descendant edges. CSS 2 §8.3.1 gives
the end strut its largest positive and most negative adjoining margins. The model follows the
adjoining block edges in the fixture tree. Blink's `box_fragment_builder.cc:303-350` and the
−30 px golden pin how far a negative margin retracts the padded edge. The typed referee applies
the same limit to its generated uniform margins.

CSS Grid §5.3 and the two grid goldens give the referee its track bounds. It reads the independent
tree's aligned grid lines, including those around empty cells. CSS Overflow 3 §2.2 and the two
reverse-axis goldens give the reachable side. Chrome reported `scrollTop = -100` and, for
RTL row-reverse, `scrollLeft = 100`. The handle uses inline-start coordinates, so its RTL
row-reverse x offset at that physical edge is −100.

`taffy_fixtures::scroll_inflow_model_matches_chrome_and_judges_seeded_edits` first judges the
model against the browser, then checks the retained tree after 16 edits per shape. Its broken
variant uses only the direct child's final border edge. Both grid cases, the collapsed margin,
the reversed column and the wide descendant reject it. The original seeded generator and
issue 1084's waiver retain their inputs.

**Input checkpoint.** Placement publishes per-axis permission with the signed range, including on
reused native scroll frames. The permissions share storage with the virtual-list band's tag.
The `FrameNode` size assertion remains 1,768 bytes. The layout test checks permission (false, true)
with range (300, 200). The public-handle tests exercise programmatic jumps and the two reversed edges.
The held compositor routing still needs its permission field and input consumers. The UI-thread
wheel fallback in `interact.rs` also reads the full range when choosing a target and applying mixed
deltas. It shares the frame range with programmatic focus reveal. The public UI-wheel repro
received a 120 px horizontal delta and moved to (120, 0) in both plain and cold runs. The fixture
expects (0, 0), then checks that a diagonal wheel preserves a prior programmatic x offset.

**Vega verdict.** The two requested pages scored 94/100 over 12 demos. ScrollAreaDemo scored 100.
MessageScrollerPreviousContextDemo scored 64.6 against its 69.5 floor, the same result as round 1
and issue 464. The floor check exited 1. The run used the existing pinned React and Vue checkouts.

**Round 2 merge paths at the geometry checkpoint.** Use the round 1 paths above plus
`crates/gui/src/layout/frame.rs`, `crates/gui/src/paint.rs`,
`crates/gui/tests/chrome_layout/{scroll_inflow.html,scroll_inflow.chrome}` and
`docs/failure-classes.md`.

**Deterministic measures.** Shrinking the escaping descendant took four layout calls, two misses,
one overflow visit and four scan visits at each of 100, 1,000 and 10,000 siblings. Both 5,000-row
schedules recorded 170,007 layout misses and 60,000 leaf measures. A 10,000-row wheel placed one
node and recorded zero chunks. Resolving 10,000 scroll transforms visited 10,000 transforms.

**Verification.** The filtered geometry suite passed plain and with `GUI_COLD_CHECK=1`, including
the Chrome goldens, 6,688 Taffy fixtures, seeded flex/block/grid edits, public signed offsets and
all 17 L2F-GATES tests. The issue 1084 waiver and the bridge scaling test both passed.
Scoped `tools/check.sh` passed compilation, formatting, motion checks, public API, doctests and
scoreboard ratchets. Strict Clippy passed for the gui library and every test target changed here.
The all-target check exited 1 with 17 diagnostics in the STEADY-LIST-HOOK reviewer's
`crates/gui/tests/repro_slh_claude.rs`, recorded on its card as issue 1090.

contract-tests: round 1 contract list above plus
`layout::place::tests::scroll_inflow_publishes_hidden_axis_range_and_user_permission`,
`taffy_fixtures::scroll_inflow_model_matches_chrome_and_judges_seeded_edits`,
`scroll_overflow_range::hidden_axis_and_reverse_axis_reach_their_programmatic_ends`,
`scroll_overflow_range::scroll_inflow_rtl_row_reverse_reaches_the_physical_right_edge` and
`scroll_overflow_range::sideways_wheel_skips_a_hidden_axis_with_programmatic_range` (F1 routing).

### Architect checkpoint, D405–D409

The placing algorithm now publishes the origin with its retained overflow. Placement, positioned
descendants and the margin clamp read that origin. Block, flex, row, stack, typed and inline use
one pre-inset bounds function. Grid supplies its aligned track span. In debug and test builds the
retained union reports the algorithm's source location if it received an in-flow scroll child but
no bounds. A zero-area fragment counts as recorded bounds.

Chrome 145 supplied 17 more scrollers in `chrome_layout/engine/scroll_inflow.{html,chrome}`.
These raw-layout fixtures cover CSS values the high-level gui style cannot express, including
`wrap-reverse`, `position: static` and `overflow: clip`. The reference corrections are:

| Referee term | Independent evidence |
|---|---|
| Reversed main and cross starts | The four wrapping fixtures have 60 px travel in the reversed cross direction. Their default stretched lines fall back to flex-start on overflow (CSS Align §5.1). Taffy 0.15.1 uses an implicit safe fallback. The seeded Taffy adapter measures free space by comparing the same line at flex-start and flex-end. |
| Typed reversal | The CSS twins give 100 px travel for a fixed 200 px slot in a 100 px port. Both typed handles reach −100. Deleting the reverse origin gives zero travel. |
| Origin-side margin clamp and far padding | Reversed columns with a positive start margin and an over-negative start margin give 40 and 115 px. Blink clamps the latter to minus the fragment size. |
| End strut of an empty block | After a 75 px sibling, the empty block's 20 px top margin is already in its position. Its 30 px bottom margin contributes only 10 more. The result including padding is 20 px of travel. |
| Empty fragment, containing block and RTL alignment | The empty fragment gives 50 px, the absolute child under a static wrapper gives 70 px, and the RTL end-aligned grid has zero travel. |
| Computed permission and programmatic reach | The 16 specified x/y pairs are tabulated from CSS Overflow 3 §3.1. Chrome recorded the two computed keywords and both offsets after a jump. Nine rows reject treating programmatic reach as user permission. |

The CSS mutation test removes 15 terms individually. It compares each variant against Chrome before
using the complete model on the seeded edits. Those edits change padding, margin, relative offset,
child size, flex direction and wrapping. The typed twin test deletes the typed origin separately.
Input routing, fling and selection autoscroll remain at the held D407 checkpoint.

The filtered suite passed plain and cold, including all 17 L2F-GATES checks. The scoped
`tools/check.sh` passed with strict all-target Clippy. The 100/1,000/10,000-sibling measurements,
5,000-row layout counts and 10,000-transform visit count matched the preceding checkpoint.
The repeated Vega run on the pinned references scored 94/100 over 12 demos. ScrollAreaDemo scored
100. The baseline comparison exited 1 for MessageScrollerPreviousContextDemo, 64.6 against 69.5
(existing issue 464).

Additional merge paths are `crates/gui/tests/chrome_layout/engine/{scroll_inflow.html,scroll_inflow.chrome}`.

contract-tests: the round 2 list above plus
`overflow::tests::scroll_inflow_contract_names_the_algorithm_that_omits_its_bounds`,
`scroll_overflow_range::scroll_inflow_typed_reverse_handles_reach_their_css_twins` and
`scroll_overflow_range::scroll_inflow_permission_table_matches_chrome_computed_style_and_jumps`.

### Round 2 (engineer) — D407 input and handback

Placement computes each user-scroll axis from the two specified overflow keywords (CSS Overflow 3 §3.1).
Paint copies those bits to the compositor and checks them on retained updates. On either thread a
denied axis has the user range `[current, current]`, including after a programmatic jump.
Wheel routing, selection dragging, resampled gestures and flings use that range. Both routers release
a latch when its node loses both permissions and can continue on the parent. Handle jumps, accessibility
reveal and handle-requested smooth scrolling use the full signed range. Reconciliation also keeps motion
already accepted before a commit.

| Class 49 evidence | Result |
|---|---|
| Hidden-x UI wheel on the 500 px descendant | The original 120 px sideways displacement is now 0. A diagonal wheel preserves a 42 px programmatic x offset and advances y by 50. A subsequent jump reaches x = 300. |
| Spec table against Chrome 145 | All 16 specified x/y pairs have independently listed permissions. The compositor exercises the raw keywords. Public scenes exercise wheels, selection and handle jumps. For `clip`, public scenes use its computed equivalent because the public style has three keywords. |
| Broken variant | Granting each axis with a nonzero programmatic range to the wheel gives the wrong displacement on 9 of 16 rows. |
| Revocation during a latch | The inner box holds at 20 px when both axes become hidden. The next wheel moves the outer box by 20 px on each routing path. |

The final native Vega render used the same 12 pinned browser captures as the geometry checkpoint.
It scored 94/100. ScrollAreaDemo scored 100 and MessageScrollerPreviousContextDemo scored 64.6
against its 69.5 floor. The baseline comparison exited 1 on that demo (existing issue 464).
The repeated 5,000-row layout, 10,000-transform resolve and escaping-shrink counters matched the
geometry checkpoint in plain and cold runs.

The final filtered suite passed 66 tests plain and the same 66 with `GUI_COLD_CHECK=1`,
including all 17 L2F-GATES checks, the 1084 waiver and bridge scaling. The scoped
`tools/check.sh` passed, including all-target Clippy for gui and shadcn.

**Full merge paths** (repository relative, updated through round 4)

```text
crates/gui/src/compositor/mod.rs
crates/gui/src/compositor/motion.rs
crates/gui/src/compositor/scroll.rs
crates/gui/src/compositor/tests.rs
crates/gui/src/interact.rs
crates/gui/src/interact/shown.rs
crates/gui/src/layout/engine/block.rs
crates/gui/src/layout/engine/flex.rs
crates/gui/src/layout/engine/grid.rs
crates/gui/src/layout/engine/inline.rs
crates/gui/src/layout/engine/leaf.rs
crates/gui/src/layout/engine/mod.rs
crates/gui/src/layout/engine/overflow.rs
crates/gui/src/layout/engine/row.rs
crates/gui/src/layout/engine/stack.rs
crates/gui/src/layout/engine/typed.rs
crates/gui/src/layout/frame.rs
crates/gui/src/layout/place.rs
crates/gui/src/paint.rs
crates/gui/tests/block.rs
crates/gui/tests/chrome_layout.rs
crates/gui/tests/chrome_layout/engine/scroll_inflow.chrome
crates/gui/tests/chrome_layout/engine/scroll_inflow.html
crates/gui/tests/chrome_layout/overflow.chrome
crates/gui/tests/chrome_layout/scroll_descendant.chrome
crates/gui/tests/chrome_layout/scroll_descendant.html
crates/gui/tests/chrome_layout/scroll_descendant_rtl.chrome
crates/gui/tests/chrome_layout/scroll_descendant_rtl.html
crates/gui/tests/chrome_layout/scroll_inflow.chrome
crates/gui/tests/chrome_layout/scroll_inflow.html
crates/gui/tests/common/oracle.rs
crates/gui/tests/common/scroll_permissions.rs
crates/gui/tests/common/scrollable_overflow.rs
crates/gui/tests/flex_columns.rs
crates/gui/tests/flex_rows.rs
crates/gui/tests/flex_wrap.rs
crates/gui/tests/grid_rows.rs
crates/gui/tests/scroll_overflow_range.rs
crates/gui/tests/taffy_fixtures.rs
crates/gui/tests/typed_layout.rs
crates/shadcn/verdict/layout.mjs
docs/failure-classes.md
docs/m10/scroll-overflow-range-handoff.md
docs/research-2026-12-12-scroll-overflow-range.md
```

contract-tests: scroll_overflow_range::{descendant_range_and_offset_follow_seeded_edits,hidden_axis_and_reverse_axis_reach_their_programmatic_ends,scroll_inflow_rtl_row_reverse_reaches_the_physical_right_edge,scroll_inflow_typed_reverse_handles_reach_their_css_twins,scroll_inflow_permission_table_matches_chrome_computed_style_and_jumps,sideways_wheel_skips_a_hidden_axis_with_programmatic_range,scroll_permission_table_controls_ui_wheels_and_handle_jumps,scroll_permission_table_controls_selection_autoscroll,scroll_permission_keeps_accessibility_reveal_on_a_hidden_axis}, compositor_state::tests::{scroll_permission_table_controls_wheel_resampling_and_fling,scroll_permission_change_chains_a_latched_wheel_to_the_parent}, chrome_layout::layout_matches_chrome, taffy_fixtures::{scroll_inflow_model_matches_chrome_and_judges_seeded_edits,taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree}, layout::place::tests::scroll_inflow_publishes_hidden_axis_range_and_user_permission, overflow::tests::{typed_scroll_row_pads_its_in_flow_end_in_either_direction,scroll_inflow_contract_names_the_algorithm_that_omits_its_bounds}, typed_layout::{typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit,issue_1084s_seeds_keep_every_check_but_the_waived_count,the_bridge_region_scales_by_a_constant_factor}, overflow_measure::row_edits, scroll_space_measure, scroll_space_resolve_measure

## Round 3 (engineer) — D423

The six CSS test adapters now measure leaf content from their Text or Ahem data at the final
content-box size. The referee removes borders, padding and scrollbar gutters before asking for
that measurement. It places the result at inline-start and top padding, then includes far padding
for a scroll container. Descendants of a `display: none` ancestor are judged against zero overflow.

| Class 35 repro | Before D423 | Independent result |
|---|---|---|
| A 50 px leaf in a 100 px scroller, with seven 7 px characters and a fabricated 777 px edge | The callback changed the referee's expected parent edge from 50 to 777. | The broken layout reports 777. The referee measures the text at 49 and gives the parent a right edge of 50. The seeded comparison rejects the broken layout. |

The independent measurement also exposes a production disagreement in the block adapter. At seed 0,
step 2, path `/1/0/2/0/5`, the text is `xxxx xxx xxxxxxxx xxxxxxx`. Its longest word measures
56 px. The leaf has `width: min-content`, a 60 px minimum width, and zero padding and border.
Both trees place a 60 × 30 px box. The live right edge is 56 px. The text callback asked at the final
60 px width gives a 60 px edge. In `engine/leaf.rs`, the live path measures before clamping the
box and publishes the earlier measured width. Issue 1099 records this at the round cap.

**Verification.** The filtered runs each had 25 passes and two failures, plain and with
`GUI_COLD_CHECK=1`. The fabricated-edge test, the four flex/grid adapters, the seeded Chrome
referee and all 6,688 Taffy fixtures passed. The block-flow generator reported 84 failing
seed/schedule combinations. The block positioned-edit test first failed at seed 17 on its
initial layout, with a 54 px right edge against 60 px. Both failures remain visible under issue 1099.

Strict Clippy passed on all six changed integration targets. Scoped `tools/check.sh` exited 1
on ten Clippy diagnostics in LIST-OUTPUTS’s `list_outputs.rs` (issue 1100).

**Merge paths.** Round 3 used the 43 paths under round 2 before round 4 added `leaf.rs`. Round 3 changes only
`crates/gui/tests/common/{oracle,scrollable_overflow}.rs`,
`crates/gui/tests/{block,flex_columns,flex_rows,flex_wrap,grid_rows,taffy_fixtures}.rs` and this handoff.

contract-tests: flex_rows::seeded_referee_rejects_a_fabricated_leaf_edge, block::{block_flow_lays_out_as_taffy_after_every_change,positioned_edits::positioned_text_after_two_containing_block_widths_matches_cold} (RED, #1099), flex_columns::flex_columns_lay_out_as_taffy_after_every_change, flex_rows::flex_rows_lay_out_as_taffy_after_every_change, flex_wrap::wrapping_flex_lays_out_as_taffy_after_every_change, grid_rows::grid_rows_lay_out_as_taffy_after_every_change, taffy_fixtures::{scroll_inflow_model_matches_chrome_and_judges_seeded_edits,taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree}

## Round 4 (engineer) — D424, issue 1099

The isolated block regression failed before the production edit. A 56 px longest word gave a
56 px right edge after the leaf had been clamped to 60 px. The corrected leaf publishes a 60 px
right edge. Its three lines still reach 60 px below the origin of its 30 px high box.

The leaf measures overflow at the final content-box constraints and includes the placed padding
box, excluding borders and scrollbar gutters. The CSS and typed referees derive this floor from
the placed box and keep their independent text measurements. For the fabricated-edge test, the
model's 49 px of text in a 50 px box now yields a 50 px edge. It still rejects the live 777 px edge.

The typed generator also exposed a leaf laid out at 20 px and then stretched to 40 px by its row.
The line now keeps the measured content edges and applies the floor at placement. Local relayout
and verification use the same placed box. The focused typed regression varies the line cap through
40, 15 and 35 px. Its visible text ends at 20 px, so the published bottom edges are 40, 20 and 35 px.

**Verification.** All 35 filtered tests passed in each mode, plain and with `GUI_COLD_CHECK=1`.
Both previously red block targets passed. The Chrome scroll comparison, all 6,688 Taffy fixtures,
the typed pass bound, issue 1084's waiver and the scaling test passed. Guard records #1099 as fixed.
Scoped `tools/check.sh` exited 1 on the ten LIST-OUTPUTS Clippy diagnostics in
`list_outputs.rs` tracked by #1100. Strict Clippy passed for the gui library and all eight
integration targets exercised in round 4.

**Merge paths.** The complete 44-file list is under **Full merge paths**. Round 4 changes
`crates/gui/src/layout/engine/{leaf,mod,typed}.rs`, `crates/gui/tests/{block,flex_rows,typed_layout}.rs`,
`crates/gui/tests/common/scrollable_overflow.rs` and this handoff.

contract-tests: block::{min_content_leaf_overflow_covers_its_clamped_width,block_flow_lays_out_as_taffy_after_every_change,positioned_edits::positioned_text_after_two_containing_block_widths_matches_cold}, flex_rows::{seeded_referee_rejects_a_fabricated_leaf_edge,flex_rows_lay_out_as_taffy_after_every_change}, flex_columns::flex_columns_lay_out_as_taffy_after_every_change, flex_wrap::wrapping_flex_lays_out_as_taffy_after_every_change, grid_rows::grid_rows_lay_out_as_taffy_after_every_change, chrome_layout::layout_matches_chrome, taffy_fixtures::{scroll_inflow_model_matches_chrome_and_judges_seeded_edits,taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree}, typed_layout::{stretched_leaf_overflow_uses_the_placed_padding_box,positioned_overflow_follows_its_owner_after_reorders_and_edits,typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit,issue_1084s_seeds_keep_every_check_but_the_waived_count,the_bridge_region_scales_by_a_constant_factor,each_node_is_measured_at_most_twice_and_laid_out_once}
