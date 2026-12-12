# SCROLL-OVERFLOW-RANGE round 2 verification

All four round-one scroll ranges match their Chrome 145 measurements. The remaining IMPORTANT finding is class 35 in the seeded CSS referee. It can accept a fabricated leaf overflow as the expected edge of its parent.

## Round-one reproductions

I reran the original four public `ScrollHandle` scenes with a 100 px tall scrollport. Each test also requested a jump past the reachable end. The filtered `round_one_handle_ranges` test produced these values both plain and with `GUI_COLD_CHECK=1`. The Chrome values are the recorded round-one measurements.

| Finding | R1 gui range | R2 gui range | R2 signed endpoint | Chrome range | Status |
|---|---:|---:|---:|---:|---|
| Column-reverse, 200 px nonshrinking child | 0 | 100 | −100 | 100 | FIXED |
| 150 px child shifted down 50 px, 20 px bottom padding | 120 | 100 | +100 | 100 | FIXED |
| 150 px child, −30 px bottom margin, 20 px bottom padding | 70 | 50 | +50 | 50 | FIXED |
| Two explicit 100 px grid rows, one 10 px child in the first row | 0 | 100 | +100 | 100 | FIXED |

## Design verification

| Claim | Production path | Run and result |
|---|---|---|
| (a) One child margin calculation, with a grid track override | Under `crates/gui/src/layout/engine/`, `block.rs:1041`, `flex.rs:2321`, `row.rs:1547`, `stack.rs:1137`, `typed.rs:2096` and `inline.rs:169` all call `overflow.rs:198`. The two grid paths record the aligned first and last track edges at `grid.rs:1673` and `grid.rs:1817`. | PASS. The public repro recovered the empty row. `scroll_inflow_model_matches_chrome_and_judges_seeded_edits` passed, including the assertions that the complete model matches the browser goldens and that deleting each of 15 terms loses at least one comparison. |
| (b) A missing bounds record faults in debug | `overflow.rs:293` records the placing caller. `record_inflow` marks the bounds present at `overflow.rs:311`. `engine/mod.rs:2581` calls `finish`, which emits `missing-inflow-bounds` and triggers the debug assertion at `overflow.rs:365`. | PASS. The filtered omission unit test passed. I also compiled the production overflow module with debug assertions and a test fault receiver. Recording an in-flow scroll child and calling `finish()` delivered the fault with the repro’s filename and phase `layout`, then triggered the assertion. Recording a zero rectangle and calling `finish()` again emitted no fault. |
| (c) Placement consumes the algorithm’s origin | `engine/mod.rs:2516` initializes the forward origin. `engine/flex.rs:404`, `engine/row.rs:1255` and `engine/typed.rs:1131` publish reversals. `layout/place.rs:765` reads `node.scroll_reversed()` and selects the signed endpoints. | PASS. The public column-reverse jump reached −100. `scroll_inflow_rtl_row_reverse_reaches_the_physical_right_edge` and `scroll_inflow_typed_reverse_handles_reach_their_css_twins` passed. |
| (d) Input and programmatic consumers use their designated range | Compositor wheel targeting uses `compositor/mod.rs:2467` and `:2474`. Held wheels use `compositor/scroll.rs:788`. Resampling and flings reach `scroll_node`, which admits and clamps the delta with `user_range` at `:830`. UI routing and wheel application use `interact.rs:3075`, `:3082`, `:3167` and `:1533`. Selection uses `user_range` at `:3976`. Placement publishes `program_range` to handles at `layout/place.rs:826`, and `scroll.rs:557` uses those signed endpoints for jumps. Keyed reveal dispatches at `scroll.rs:1034`. The reveal path identified in §4.3 takes the full range at `interact.rs:4406`, reached by the accessibility action at `:4281`. Handle-requested smooth movement clamps at `compositor/scroll.rs:1281`. | PASS. Both compositor `scroll_permission_` tests passed, covering the 16 permission pairs, wheel admission, resampling, fling and latch revocation. All three public `scroll_permission_` tests passed, covering UI wheels, selection, handle jumps and accessibility reveal on a hidden axis. |

## Class 35

**IMPORTANT — the seeded CSS referee reads gui’s leaf overflow.** At `crates/gui/tests/common/scrollable_overflow.rs:141`, the leaf case returns `layout.scrollable_overflow_rect`. The provenance depends on the caller. The Chrome meta-test supplies a separate Taffy leaf calculation at `taffy_fixtures.rs:137`. The seeded flex-row adapter at `flex_rows.rs:564` instead calls `gui::layout::engine::compute_leaf`, the same implementation used by the live path (`engine/mod.rs:61` and `:2555`). `common/oracle.rs:286` passes that layout to the referee and `flex_rows.rs:579` uses its result as the expected layout. The block, flex-column, flex-wrap and grid-row adapters also call gui’s leaf routine.

I ran `shared_leaf_extent_enters_parent_expectation` with the seeded tests’ actual `Oracle::expected_layout`. A 50 px leaf inside a 100 px scroller produced an expected parent right edge of 50 px. Changing only the leaf callback’s returned overflow edge to 777 px changed the expected parent edge to 777 px. The leaf’s laid-out width stayed 50 px in both runs. This demonstrates a dependency in the referee. The four public geometries above still pass.

**Permission table — independent.** `crates/gui/tests/common/scroll_permissions.rs:3` lists all 16 expectations literally. `scroll_inflow_permission_table_matches_chrome_computed_style_and_jumps` passed against the recorded Chrome values. The compositor test compares production permission bits to those rows and confirms that granting wheel permission from programmatic travel disagrees on nine rows.

The class 35 finding returns to the architect under the repeat-class rule. Both temporary repro files were removed.

**Verdict: FAIL**
