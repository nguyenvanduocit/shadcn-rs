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
