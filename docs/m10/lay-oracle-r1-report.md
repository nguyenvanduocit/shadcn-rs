# LAY-ORACLE round 1

## Issue 240

All seven original failures crossed an absolutely positioned box. When a content edit (including a descendant's style change) reaches `Node::finish_settle` and `NodeCache::take_check` cannot supply every old answer, the box invalidates its cache and returns `Change::Outer`. Its declaration parent can verify unchanged because it only handed a candidate to the containing block. The positioned box then had neither a verify job nor a reposition request. The containing block could keep the previous placement, including its descendants' geometry.

The regression originates in **1b473264 (LAY-OVERFLOW)**. Previously, `relayout` propagated a verification across an out-of-flow subtree even when its answers agreed (`|| node.oof`). The commit substituted an explicit obligation (`|| node.reposition`) but omitted the incomplete-verification fallback. No intervening commit through the parent of 3dae0ce5 changed the layout engine. LAY-DIRTY later indexed these obligations and added single-slot placement. The fix sets the existing reposition flag on an out-of-flow box in that fallback. The containing block's existing invalidation and slot-routing paths handle it.

### First observed difference

Each named test reconstructs the seed's declarations, starts a fresh retained tree at the indicated step, then exercises the shortest contiguous suffix found to reproduce the original failure. Resetting the retained tree one step later through the failing step made each case pass on broken code. The earlier edits establish cache history.

| Oracle | Seed | Retained steps (inclusive) | Edit | First different fields, retained → Taffy |
|---|---:|---|---|---|
| block | 13 | 10–15 | text | overflow bottom 62.5 → 42.5 |
| flex column | 31 | 3–4 | descendant style | overflow bottom 91.5 → 110.5 |
| flex row, absolute | 1 | 6–10 | text inside nested absolute box | overflow right 70 → 59.45, bottom 111 → 51 |
| flex row, baseline-enabled | 1 | 6–10 | same edit | same fields |
| wrapping flex | 9 | 3–13 | positioned text | y 234.54999 → 214.54999, height and overflow bottom 80 → 100 |
| grid, absolute | 5 | 1–16 | descendant style | height 80 → 86, overflow right 70 → 42, bottom 80 → 91 |
| grid, baseline-enabled | 5 | 1–16 | same edit | same fields |

Other reported fields at those first mismatching nodes agreed. Fresh layout is correct under CSS Positioned Layout §4 and CSS Overflow 3 §2.2. No fixture translation or comparison exception is needed. Peer implementations and spec links are in [the research note](../research-2026-12-01-lay-oracle.md).

### Failure classes and referee

| Class | Coverage |
|---|---|
| 7, nesting | An edit to a nested positioned box or its descendant crosses in-flow wrappers and nested containing blocks. |
| 9, introduced after mount | The wrapping-flex generator converts a selected leaf to absolute positioning, varies the available width, then changes its text. |
| 11, independent referee | Every generated step compares actual output with a newly built Taffy oracle. With the assignment to `reposition` removed, the added generator failed at seed 0. The live box was 63 × 60 at (101, 100.25), versus 21 × 40 at (122, 110.25). |
| 13, bounded discovery | The fix uses the existing dirty-child queue and positioned slot. It introduces no sibling walk. |

Classes 1–6 concern callbacks, ordering and setters, 8 and 10 concern identity and visibility, and 12 concerns fork isolation. Classes 14–27 concern lints, ownership, external resources, detectors and binding contracts. The positioning change touches none of those mechanisms.

## Issue 235

The unoptimized cold stress tree reproduced the main-thread stack overflow (exit 134) with the existing 120-deep chain and zero cycles/monkey steps. The new `mounting_120_nested_boxes_fits_the_main_thread_stack` test also aborted on an 8 MiB thread stack before the fix (exit 134). The orchestrator assigned the fix after the SNAPSHOT-READ claim transfer.

## Verification

* All five oracle files passed via Cargo plain and with `GUI_COLD_CHECK=1`, 21 tests each.
* The layout library run aborts on the new issue 235 regression. Running the same binary with just that case filtered out gave 177 passed and one previously ignored.
* Both `score.py --measure` runs had zero regressions in reported cases. Every `layout/*` counter matched the 18:32 pre-task measurements exactly. The full score was incomplete (49 cases and two failed commands, then 45 cases and four failed commands). A direct retry of the missing menu harness failed to compile at the shared shadcn code-block re-exports, E0365/E0432.
* `tools/check.sh` failed in the concurrent shadcn code-block changes, including the unknown `testing` cfg, a large enum variant and an arithmetic lint. Dependency bans passed. The touched layout files passed rustfmt check.
* Applied the requested API comments. `cargo doc -p gui` succeeded. A separate documentation build with `-W missing-docs` and JSON diagnostic filtering found zero missing-docs warnings in the five named files.

### Rerun after the shared shadcn build recovered

At `013a9bb4`, the full `score.py --measure` run and a second run capturing each failed command both reported **57 cases, zero counter regressions and one failed command**. All 117 `layout/*` values exactly matched the 18:32 pre-task baseline. The failing command was the release `content_measure` harness. Appending to a partially written code line produced zero setups and one unmount, where the assertion at `crates/shadcn/tests/content_measure.rs:88` requires zero of each. Filed under API in `docs/issues.tsv`.

`tools/check.sh` exited 1. During the all-target build Cargo lost the temporary `gui/tests/poc_r7_codex.rs` target. Formatting and GUI/primitives clippy also flagged temporary SNAPSHOT-READ and R7 review fixtures. Shadcn clippy, dependency bans and the static scoreboard passed.

### Issue 235 after the claim transfer

After SNAPSHOT-READ committed at `9b71bb81`, the fix moved child reuse, construction, offstage transfer and release into calls that finish before the next recursive patch. In-flow nodes stay in their existing heap-backed lists. An unplaced retained layer temporarily owns its node in a box while its subtree is patched. The existing panic path returns that node to its holder before resuming the unwind.

ARM64 disassembly of the unoptimized stress executable gives the following stack reservations per call, excluding saved registers.

| Function | Before (bytes) | After (bytes) |
|---|---:|---:|
| `LayoutTree::patch_children` | 53,728 | 8,512 |
| `LayoutTree::patch` | 19,648 | 2,560 |
| `LayoutTree::hold_layers` | 15,264 | 976 |

The 120-level regression test passed with the original 8 MiB stack. The rebuilt debug executable passed `GUI_COLD_CHECK=1 stress --run tree --cold --cycles=0 --monkey=0`, including the 1,600-entry tree and 120 nested boxes.

After the stack fix all five oracle files passed plain and cold (21 tests per run). The layout library suite passed with 178 tests and one prior ignore. All 117 layout counters matched the 18:32 baseline exactly. The first full scoreboard run reported 59 cases, zero regressions and one failed command.

### API visibility audit

A recursive grep across the crates found only integration-test callers. Besides the flex tests, `set_memo_min` has callers in the block, grid and Taffy fixture tests. The Chrome layout integration test also calls `check_passes`. The three definitions and re-exports, the pass-check traversal and its imports are now gated by `any(test, feature = "testing")`. The two public docs requested by API use plain code spans for the private items `inline` and `Node::heights_read`.

`cargo build --locked -p gui` and `cargo doc -p gui --no-deps` both passed without warnings. Cargo compiled all eight affected integration-test targets with the dev-dependency's testing feature. The repeat of the full scoreboard completed at 20:22 with 60 cases, zero regressions and zero failed commands. All 117 layout counters again matched the pre-task baseline.

The final `tools/check.sh` rerun built all workspace targets. It exited 1 on temporary reviewer files: rustfmt flagged `poc_lay_oracle_codex.rs`, `poc_r7_codex_verify.rs` and `repro_r7c.rs`, and the R7 Codex target disappeared during GUI clippy. Primitives and shadcn clippy, dependency bans and the scoreboard ratchets passed. No commit was made.

## Round 2

**Issue 244.** The parent's flow item list depends on the direct child's own position. A child with an absolutely positioned descendant already contributes a positioned subtree, so switching that child's own position left the old aggregate true in both states. The retained parent could verify using the old item list. The reviewer's original executable reproduced the 300 × 40 live root versus 40 × 20 cold for both Block and Grid, with bulk and indexed settle, at max-content and definite available width.

The node now remembers its own settled out-of-flow membership. A transition clears its former placement and marks a membership change for the immediate parent. Both `settle` and `settle_child` consume that change when accounting for the slot and invalidate the owning parent's item memos. Indexed settle reads one child. The count of child subtrees containing positioned boxes continues to serve the containing-block and boundary checks.

| Former use of `Node::oof` | Meaning used now |
|---|---|
| Node initialization and `recount` | Initialize the box's own membership. Derive the subtree answer from that membership and the existing count of positioned child subtrees. |
| `account_child` in bulk and indexed settle | Add the child's subtree contribution to the parent's total. Consume the child's own membership change independently. |
| `finish_settle` placement and `goes_up` | Propagate an own switch even when the aggregate stays true. An aggregate transition also propagates. |
| `finish_settle` content edits and relayout boundary, and the boundary in `relayout` | A positioned descendant can require placement outside a boundary. These checks need the subtree answer. |
| Grid fast-path eligibility | Exclude a child carrying positioned descendants. The separate direct-style check still covers its current position. |
| `typed.rs` and `stack.rs` local uses of `oof` | These contain actual candidate lists. They retain, translate and append geometry. |

**Failure classes and referee.** Class 7 exercises a nested absolute box under Block and Grid. Class 9 switches the containing box after initial layout and switches it back. Class 26 runs both settle entry points against a fresh tree built from the description. Every generated edit compares each node's full layout and child count. Before the fix, the first fixture failed for Block with bulk settle, and its generator failed at seed 2, step 4. After matching the review fixture's sibling placement, temporarily restoring the old subtree comparison failed the fixed case and the generator at seed 3, step 7. [Fixed repro and seeded generator](../../crates/gui/src/layout/engine/position_tests.rs) · [Taffy and Blink membership rules](../research-2026-12-01-lay-oracle.md#flow-membership-after-a-position-switch).

**Issue 240 coverage.** Each of the five integration targets now chooses a text leaf, makes it absolute, lays it out at two widths, and changes its text. Each runs 120 seeds serially, in parallel and in reverse order against its own Taffy referee.

**Held-layer allocations.** The nested hidden-layer identity test counted allocations around the hide operation with the same input prebuilt in both versions. The two reveal orders each measured 20 allocations before and 19 after. Hidden patches now borrow nodes in the existing layer vector and return the vector to the owner before propagating a panic. This removes the transient box per retained hidden layer.

**Verification.** The layout library passed plain and with `GUI_COLD_CHECK=1`, with 180 passing tests and one existing ignore in each run. These runs include 4,800 generated edits each and the 120-level, 8 MiB stack regression. The debug cold tree stress command also exited zero.

All five Taffy files passed in both modes, 25 tests per run (3 block, 3 columns, 8 rows, 3 wrap and 8 grid). The release layout harness reproduced all 117 recorded counter values at the 18:32 baseline, including the 10,000-sibling cases.

The full `score.py --measure` run at 21:21 recorded 55 cases, zero counter regressions and one failed command. All 117 layout values in that run's TSV rows matched the baseline. The missing five cases belonged to `content_measure`. A direct retry failed to compile `crates/primitives/src/splitter.rs:1265` with E0061 because the new two-argument setter shadowed `Default::default()`.

After the splitter setter was renamed, the 21:31 repeat recorded 25 cases, zero counter regressions and 11 failed commands. All 117 layout values again matched. A direct retry of `layer_policy` passed. A direct retry of `content_measure` hit E0451 in `primitives/src/tabs.rs:336`, where a struct literal set the newly private `Linked::points` field.

Once `Linked::points` became visible within its crate, the release `content_measure` retry passed all four measurement tests and emitted the five cases missing from the 21:21 run.

**API visibility.** Recursive grep across the crates found `Node::passes` callers in `gui/tests/typed_layout.rs`. `NodeCache::passes` is called by that accessor and the test-gated traversal in `engine/typed.rs`. Both accessors and the `engine::Passes` re-export now require `cfg(any(test, feature = "testing"))`. The cache still records passes internally.

`cargo build --locked -p gui` completed without warnings. The typed-layout integration target compiled with the dev-dependency's testing feature, and `the_pass_gate_catches_a_second_layout` passed. The newly generated production rustdoc JSON contains zero public methods named `passes` in the GUI crate. The API gate read older checked-in snapshots that still listed both accessors.

**Workspace gate.** Two invocations of `tools/check.sh` exited 2 when concurrent edits changed the script while Bash was reading it. The second invocation also recorded stale public API snapshots, three E0639 errors in `primitives/tests/overlays.rs`, formatting differences outside the claim, and clippy errors in GUI text, scene, canvas, chunk and figure code. The claimed Rust files passed a separate rustfmt check. The final two steps, dependency bans and static scoreboard ratchets, both passed when run directly. A final default `cargo build --locked -p gui` also passed without warnings.

## Round 3

### Layout API

Of the 17 deferred declarations, `typed::Anchor`, `Offset` and `Place` remain closed geometry values. `typed::Row`, `Column` and `Stack` are opaque markers. `Asks` and `Stats` are non-exhaustive reports. `Stats` retains the existing `Default` used by `FrameReport`. The default public module omits the nine engine details `Answer`, `Reads`, `CalcSum`, `Measured`, `InlineBox`, `MeasureReads`, `Schedule`, `Item` and `Typed`. Test builds expose the retained engine for the existing integration tests.

The locked workspace build passed with all targets, and the default GUI library check emitted no warnings. The API agent received the layout handoff. The first snapshot comparison started before the resolver update and reported three shorter aliases as unapproved. Running the updated resolver over the pinned GUI, primitives and shadcn JSON returned zero unapproved literals in all three crates. [Layout classification](api-r1-report.md#layout-engine-declarations)

### Issue 248

An intrinsic single-line row reads every direct child's style to decide whether to run its final layout at a known width. An absolute child's first percentage width can switch that decision while its position, flow membership and static alignment stay the same. The original placement-only comparison missed this input. The retained placement now records the same width-dependency predicate used by the row and general flex implementations. Both the settle fast path and the indexed placement pass compare it before accepting a placement-only update. [Intrinsic sizing rule](../research-2026-12-01-lay-oracle.md#intrinsic-flex-rows-and-a-child-that-stays-absolute)

| Failure class | Evidence |
| --- | --- |
| 9, an edit after initial layout | Seed 212 step 17 left the first in-flow sibling at 60 × 146 instead of 43 × 146. The fixed test runs bulk and indexed settle. It isolates percentage width, inset and flex basis, checks the other captured style changes together, and compares every box with the independent Taffy oracle including its documented Chrome sizing rule. |
| 26, retained answers versus a fresh tree | Across 1,000 seeds the original path also failed at seed 470 step 23, with a width of 235.32388 instead of 216. The generator preserves the reviewer's sequence, then edits an absolute leaf under a min-content or max-content root through pixel, percentage and auto widths with varying overflow and inset. It compares position, size and scrollable overflow for the entire tree after every edit. |

For the negative control, the placement snapshot recorded a constant `false` for the width dependency. This restored the old placement-only decision while the row still read its actual child styles. The extended generator failed on both reported seeds at the original steps. Restoring the predicate made all 1,000 seeds pass.

### Issue 246

The two-frame reproduction and the seed-10 structural generator both failed before the referee fix. In the reduced case a three-row `each` precedes two unkeyed deferred declarations. When the earlier declaration moves from in-flow to a layer, its physical index is 4 and its declared static place is 2. The old referee reported that the node at `Key(900002)/Index(4)` belonged at `Index(2)`. The engine emitted the distinct declared segments.

The referee now derives each declaration's segment once from its component key, key, static place or fallback index. It pairs both flow children and layer roots against that segment and their content kind. Each declaration can claim at most one frame node. The reduced test attaches a separate `NodeRef` to each declaration and reads both segments and IDs directly from the committed frames.

The independently attached references retained distinct IDs at `Index(2)` and `Index(4)` across the transition. The negative control `the_referee_sees_a_layer_take_an_in_flow_childs_id` also passed. It injects `merge_layer_lists`, confirms from the frame that a layer actually took an in-flow child's ID, and requires the referee to reject that frame. With the fault disabled, it requires a fresh ID and an accepted frame.

### Verification

`python3 tools/score.py --measure` completed at 00:03 on December 2 with 60 cases, zero regressions and zero failed commands. Comparing the 117 layout counters by case and key against the December 1 18:32 baseline at `7836f9e7` found identical key sets and values. The 17 changed Rust files in this task's claim passed rustfmt.

| Test run | Plain | `GUI_COLD_CHECK=1` |
| --- | --- | --- |
| `cargo test --locked -p gui --lib layout` | 183 passed, one existing ignore | 183 passed, same ignore |
| Taffy integration targets `block`, `flex_rows`, `flex_columns`, `flex_wrap`, `grid_rows` | 25 passed | 25 passed |
| Issue 248, 1,000 seeds and the fixed Taffy fixture (included in the library run) | Passed | Passed |
| Issue 246, structural generator seed 10, reduced two-frame case and injected layer-ID fault | Passed | Passed |

`tools/check.sh` passed on the restored implementation, including the regenerated public API comparison, all seven API fixtures, ten compile-fail doctests, the locked all-target workspace build, formatting, Clippy with warnings denied, dependency bans and scoreboard ratchets. The macOS linker reported the size of the unwind table for the large test binary. A separate default `cargo build --locked -p gui` passed without warnings.

## Round 4

### Issue 248

Round 3 made the live tree reproduce an incorrect cold result. Seed 212 showed why cold agreement alone was insufficient. Editing only the absolute child's width from 60 px to 50% shrank its first in-flow sibling from 60 px to 43 px. The flipped regression failed on that first edit, before the engine or oracle changed.

The intrinsic row's second pass is needed when a flex item reads the row's width. The engine and its test oracle now independently exclude out-of-flow children and children that generate no box from that decision. The absolute child resolves its percentages against the resulting containing block during placement. Its style no longer needs the round 3 `reads_row_width` field in the placement snapshot. The issue 244 membership transition and issue 246 identity pairing remain covered by the layout library tests. [CSS Flexbox §4.1](https://www.w3.org/TR/css-flexbox-1/#abspos-items) · [Taffy and Blink source references](../research-2026-12-01-lay-oracle.md#intrinsic-flex-rows-and-a-child-that-stays-absolute)

| Container path | How it chooses the children that affect size |
| --- | --- |
| CSS row, optimized and general flex | Both call `row::items_read_width` for the intrinsic-width decision. Its new filter matches flex-item membership. The optimized row's item collection falls back on a direct positioned child. General flex already excludes positioned and hidden children in `generate_anonymous_flex_items`. It collects positioned candidates separately. |
| CSS column and wrapping flex | The optimized column in `stack.rs` declines an out-of-flow item in `item_style`. General flex sizes its lines from the filtered items. Wrap balancing uses the lengths of those items. |
| Typed row, column and stack | ADR-0027 represents an out-of-flow child with an overlay slot. `Member::in_line` excludes hidden cells and overlays from the line and stack size calculations. `overlays` places the overlay after the container size is known. |
| Block and flow-root | `determine_content_based_container_width` filters out-of-flow items. `perform_final_layout_on_in_flow_children` records their static positions and skips them before advancing the normal-flow cursor. The collapse-through check also excludes them from the requirement on in-flow children. |
| Grid | The optimized grid declines a positioned child or a child carrying positioned descendants. The Taffy fallback skips out-of-flow and hidden children when collecting track-sizing items, then handles positioned grid areas separately. |
| Retained parent dependencies | `account_child` already restricts the CSS row and grid height-dependency summaries to direct, visible in-flow children. The ordinary subtree count continues to identify boxes whose descendants need placement. |

### Regression evidence

The fixed seed 212 fixture exercises bulk and indexed settle. At each edit it compares every node's location, size and scrollable overflow with a fresh raw `TaffyTree` and with the repository oracle. It checks that the in-flow sibling remains 60 px wide and that the absolute box's 50% width and 20% left inset resolve against its containing block. The reviewer's Chromium 156 run measured an unchanged 42.984375 px before and after with real text. [Chromium measurements](lay-oracle-r3-codex.md)

The 1,000-seed generator retains the pre-edit cold tree. For an edit confined to a box that stays absolute, it checks every visible in-flow rectangle outside the edited subtree against that baseline, including siblings inside an enclosing positioned container. The separate post-edit live/cold comparison still checks every box, including positioned geometry and scrollable overflow. The original 30 draws are replayable. Each seed then chooses an absolute leaf under min-content or max-content available width and exercises size, inset, margin, padding, border, overflow, flex basis, grow and shrink.

After the first green run, the negative control restored the complete round 3 engine predicate and its placement snapshot while retaining the corrected oracle. The generator exited 101. Seed 212 step 17 changed `root/0` from 60 × 146 to 43 × 146, and seed 470 step 23 changed `root/3/0` from 235.32388 × 40 to 216 × 40. Both failed the pre-edit in-flow comparison. The mutation was removed before the final runs.

### Verification

| Tests | Plain | `GUI_COLD_CHECK=1` |
| --- | --- | --- |
| `cargo test --locked -p gui --lib layout`, including 244, 246 and both new assertions for 248 | 183 passed, one existing ignore | 183 passed, same ignore |
| Five Taffy oracle files | 25 passed | 25 passed |
| Pre-edit geometry and post-edit cold comparison, 1,000 seeds, included in the library run | Passed | Passed |

The separate `chrome_layout::one_pass_fixtures_match_chrome` test passed, including the in-flow paragraph in `percent_indefinite`. Formatting and `git diff --check` passed for the round's edits.

At 00:32 on December 2, the first measurement run recorded 39 cases and five failed shadcn commands during the API migration. The full retry at 00:46 recorded 63 cases, zero regressions and zero failed commands. Both runs contained exactly the same 117 layout keys and values as the December 1 18:32 baseline and the round 3 run at 00:03.

The first workspace gate encountered a stale `DateRange` snapshot, calendar examples still reading private fields, and a concurrent edit to the running shell script. After the API owner updated the examples and snapshots and its gate exited, the LAY-ORACLE rerun of `tools/check.sh` exited 0. The API comparison and fixtures, doctests, locked all-target workspace build, formatting, Clippy, dependency bans and scoreboard ratchets all passed. The linker emitted its existing large unwind-table warning for the test binary.
