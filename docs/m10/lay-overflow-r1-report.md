# LAY-OVERFLOW round 1

The reference research is the Peers section of ADR-0042. D127 specifies the CSS clip rule and assigns dirty-child discovery to LAY-DIRTY. D128 sets the rename budgets.

## In-flow edits

Final-answer verification compares size, baselines, collapsing margins and out-of-flow results independently of the scrollable rect. Each placement records the frame for its child's contribution. Each pending job supplies its child index and pre-job rect. On return, a changed contribution replaces the affected edge keys in the parent's ordered sets. The engine patches the parent's layout and final cache entry together. A full run rebuilds the border-box union, sorted escapes and end padding. Stack memo hits read the placed child's overflow.

The measured in-box edit makes four calls. The engine verifies the label, runs its fixed row, looks up the verified label during the row's placement, and reads the root's final answer. Only the first two miss. A same-width edit verifies the label and reads the root.

| Rows | Original in-box calls / misses | In-box calls / misses / overflow visits | Escaping shrink | Equal-width | Child flags inspected |
|---:|---:|---:|---:|---:|---:|
| 100 | 105 / 3 | 4 / 2 / 0 | 4 / 2 / 1 | 2 / 1 / 0 | 101 |
| 1,000 | 1,005 / 3 | 4 / 2 / 0 | 4 / 2 / 1 | 2 / 1 / 0 | 1,001 |
| 10,000 | 10,005 / 3 | 4 / 2 / 0 | 4 / 2 / 1 | 2 / 1 / 0 | 10,001 |

These are local debug harness results across four schedules. Original counts were reproduced on shared master with LAYFIX present. All three original in-box fixtures matched a cold tree at every node, with zero calls on the subsequent steady frame. The original CSS verify fixture cost 207 / 2,007 / 20,007 calls. Removing the widest escape originally cost 205 / 2,005 / 20,005 calls. Ties and removal of the last escape also matched cold.

## Evidence

The release scoreboard recorded all nine in-flow rows. Across the three sizes, it recorded five allocations for the wider rename, three for the escaping shrink and two for the equal-width rename.

## Positioned boxes (D129)

A claimed box records the containing block's run, its slot in the hoisted list and its contribution frame. The job returns the delta through structural ancestors. The owning run applies it to its positioned edge index after the in-flow end padding. Unmatched epochs require layout. The final answer comparison includes unclaimed candidates and their static positions.

The original hoist repro took 20 calls, nine misses and four placements. Routing to the containing block removed three placements. A typed size probe of an auto-height column was still asking its fixed rows for their cross extent after it knew both dimensions. Returning the two known extents removed those redundant dependencies.

| Workload, 100 / 1,000 / 10,000 siblings per level | Calls | Misses | Overflow visits | Scans |
|---|---:|---:|---:|---|
| Hoisted label shrinks, root right 252 → 182 | 4 | 2 | 2 | 301 / 3,001 / 30,001 |
| Equal-width rename beside absolute adornment | 2 | 1 | 0 | 302 / 3,002 / 30,002 |
| Wider text within the adorned row | 2 | 1 | 0 | 302 / 3,002 / 30,002 |

The hoisted shrink placed only the edited row. The two visits updated the absolute column and its containing block. The seeded positioned-tree test switches a containing block between static and relative, moves columns into and out of flow, swaps candidate slots and edits labels. Its separate model assigns contributions from the description and reads cold boxes without consulting the hoisted list.

Changing the absolute box's own width still re-places the containing block. At 100 rows this took 1,007 calls sequentially and 1,107 in parallel, both with 107 misses and 104 placements. The harness prints these diagnostics under `POSITIONED-RESIZE`. The guard lists “Single-box OOF re-placement” under LAY-DIRTY as issue 153 (line 154 of `docs/issues.tsv`, which includes the header).

## Failure classes

| Failure class | Coverage |
|---|---|
| 1, unwind | An early job changes an overflow extent and a later measure panics. The retry compares all boxes and overflow rects to cold. |
| 7, nested wrappers | A clipped fixed column with overflow on the vertical axis. Clip/Visible passes vertical overflow and Hidden/Visible stops it. |
| 9, introduced after mount | Grow, tie, shrink one of two tied labels, then remove the last escape. |
| 11, independent referee | The seeded generator compares live and cold overflow, and checks pure typed cold output against a recursive model of text extents and child boxes. Test-only faults preserve a removed edge or skip the cache patch. |
| 13, scale | Equal-width, width-changing and escaping edits over three row counts and four schedules. |
| 18, stale copy | Cached final answer after shrink, then a sibling edit above the stack memo threshold. |

The remaining failure classes concern user callbacks, retained identity, external work, or process resources outside the overflow dependency. The cold equivalence, cache reuse and unwind safety checks also exercise behavior that already passed before the change. The performance regressions supplied the original red tests.

## Local verification

The final `score.py --measure` run completed 27 cases with zero regressions and zero failed commands. The 14:59 rows in `docs/m10/measures.tsv` contain all 18 layout cases (six workloads × three sizes).

- Typed layout passed all 63 tests plain and cold. The additional 600 seeds (300–899) passed across four schedules. The positioned generator also passed 64 seeds × 24 edits × four schedules.
- Layout unit tests passed plain and cold, 156 passed and one ignored in each mode. Both injected faults produced 250 px where cold gave 180 px. The same edit without a fault gave 180 px on both paths.
- All 26 shadcn slice scenarios passed plain and cold.
- The resize diagnostic at 1,000 rows recorded 10,007 sequential / 11,007 parallel calls, 1,007 misses and 1,004 placements. At 10,000 it recorded 100,007 / 110,007 calls, 10,007 misses and 10,004 placements. Reverse order gave the same results within each schedule.
- Task files passed rustfmt and targeted GUI Clippy. The shared all-target check encountered formatting and Clippy errors in concurrent POPFIX repros, including `crates/gui/tests/poc_popfix_codex_mount.rs`, `crates/gui/tests/repro_popfix_claude_move.rs` and `crates/shadcn/tests/repro_popfix_claude_first.rs`.
- The shared check also reported unrelated Clippy findings in `crates/primitives/tests/support/blocks_a11y.rs`, `crates/primitives/tests/form_time_field.rs`, `crates/primitives/tests/blocks.rs` and the shadcn library. The dependency ban check passed.

## Round 2

The root skips Taffy's initial-containing-block placement pass when the viewport is unchanged, the root's final layout is still placed, and the bottom-up jobs preserved its positioned index. The viewport owns a distinct run and a suffix of the root's hoisted list. An overflow change updates that slot in the viewport's index. A new root layout clears the index, and a real placement replaces the suffix, preserving any boxes claimed by the root element itself. Taffy still computes the positions. This follows Blink's propagation of positioned changes to the containing box in `layout_object.cc`, lines 1704–1715.

The class 13 repro puts an 8 × 8 absolute icon before the label in every static row. The pre-fix test failed plain and cold at all three sizes. The resize variant also caught a duplicate hoisted list, with six entries for three icons. The corrected tests compare every layout, including every overflow rect, and the root's hoisted list with a new tree. They cover both absolute and fixed icons, an icon widening from 8 to 24 px, and its right inset moving with a viewport resize from 300 to 400 px.

| Static rows | Calls before | Calls after | Misses | Overflow visits | Child flags inspected |
|---:|---:|---:|---:|---:|---:|
| 100 | 102 | 1 | 1 | 0 | 102 |
| 1,000 | 1,002 | 1 | 1 | 0 | 1,002 |
| 10,000 | 10,002 | 1 | 1 | 0 | 10,002 |

The sole call verifies the edited label. All four schedules measured two allocations at each size. A separate index test shrinks a viewport-owned column's right edge from 250 to 180 px with one row placement. The positioned generator now switches the root itself between static and relative and checks ownership after edits and reorders against cold geometry and the independent model. An overflow change also patches the live layout when there is no placed cache entry. Issue 159 was closed after the release resize diagnostic passed.

The release harness passed all six tests plain and cold, and typed layout passed all 63 in both modes. The scoreboard recorded all 21 layout cases, including the three new ICB rows, with 30 cases overall, zero regressions and zero failed commands. The task files passed rustfmt and targeted Clippy.

The layout unit suite initially passed plain and cold (172 passed, one ignored). After the concurrent docking generator edit, both runs had 171 passes, one ignored and one failure. Seed 18 also failed in isolation with a frame 60 paint chunk in the wrong order. RELOCATE issue 167 records the repro. All 21 layout engine unit tests passed again in both modes.

The shared `tools/check.sh` failed on a missing `primitives::popper::over` in `crates/primitives/tests/blocks.rs`, formatting in `layout/mod.rs`, `layout/patch.rs`, `layout/write.rs` and `tests/relocate.rs`, and Clippy findings in `crates/gui/tests/presence_exit.rs` and `crates/shadcn/tests/calendar_heading.rs`. The locked GUI library check passed.
