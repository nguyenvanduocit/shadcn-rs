# Handoff: GUI-EARLY-READ (engine lane, round 1, cap 3)

Previous engineer (Claude subagent) stopped on a weekly usage limit mid-implementation. Continue from the working tree; do not discard its edits.

## Task
Issue: `python3 .claude/guard/guard.py issues GUI-EARLY-READ` (full text in docs/issues.tsv). Origin: ENGINE-BUGS r1 review of issue 384.
- Codex r1 (repro run): Interaction kept a 64-handle history of unbound handles; the 65th tracked early read evicted a mounted reader's handle; its bind skipped the wake; live UI stale, structural referee fails cold.
- Claude r1 (repro run): all early readers shared one BIND signal, so binding any handle re-ran every reader of every unbound handle (50 unrelated re-runs per 10-row mount).

## Decision (orchestrator, owned in crates/gui/src/interact.rs)
No global history, no shared signal. A tracked read of an unbound handle registers a waiter on THAT handle only (lazily made per-handle signal, like `Selector::is` in reactive/selector.rs with its sweep). Binding a handle wakes only its own waiter. No cap, so nothing is evicted; waiters nobody reads are swept with the doubling rule (O(1) amortized); nothing is swept inside a cold check (waiters belong to the live world). Untracked reads record nothing. A disposed reader leaves no waiter after the next sweep.

## State of the tree (2026-12-07 ~14:30)
- crates/gui/src/interact.rs: per-handle WAITERS table, `sweep_waiters`, `waiters_held()`, lookup and bind partly rewritten (~lines 150-260, 460-480, 570-585). The previous engineer's last note was "Now `lookup` and `bind`" — verify both are complete and the old 64-entry history / shared BIND are fully gone.
- crates/gui/src/interact_early_tests.rs (new, `mod early_tests` at the end of interact.rs): `first_of_65_early_readers_observes_its_node` (Codex repro), `seeded_early_readers_wake_only_on_their_own_handle_and_match_a_cold_rebuild` (generator: 0..200 early readers; handles bind late, never bind, or reader disposed first), `readers_of_never_bound_handles_rerun_zero_times_when_others_bind` (Claude's counted case). All three were shown RED on the r1 code.
- crates/gui/src/focus_selector_tests.rs: the r1 384 test `a_show_reading_focus_visible_follows_a_click_then_arrow_down` and the focus generator's show(focus_visible) hint (not committed with ENGINE-BUGS; carried here).
- crates/gui/src/reactive/mod.rs: small additions for the waiter (check).
- Known clippy errors in these files (tools/check.sh): interact_early_tests.rs:232 `let _ =` on a #[must_use] result; focus_selector_tests.rs:576 redundant clone. Fix them.

## To do
1. Make gui compile; finish lookup/bind per the decision.
2. Add the missing test: a reader disposed before its handle binds leaves no waiter after a sweep (`waiters_held()`).
3. Run, plain and with GUI_COLD_CHECK=1: the three early tests, the generator at a raised seed count (report seeds/iterations), the r1 384 test, the focus generator, and the `interact::` and `focus::` filtered modules. Never a full suite.
4. Measures: bindings must not rise (`python3 tools/score.py --measure` is heavy; at least the counted test above plus any MEASURE harness touching interaction).
5. `tools/check.sh crates/gui/src/interact.rs crates/gui/src/interact_early_tests.rs crates/gui/src/focus_selector_tests.rs crates/gui/src/reactive/mod.rs` — failures only in other tasks' files are acceptable; list them.
6. Resolve the GUI-EARLY-READ issue with evidence (`guard.py resolve <row> fixed "..."`). Do NOT commit (it goes to a two-family review).

## Rules
AGENTS.md Principles; edit only with your file-edit tool, no stash/restore/reset/clean/branch/worktree, no /tmp, no hand-set target dir. Prefix every cargo/check command with `SHADCN_RS_AGENT=GUI-EARLY-READ`. Other agents edit gui now: ENGINE-COMMIT (gpu/, compositor/, paint.rs, layout/write.rs, layout/patch.rs, layout/mod.rs, motion.rs, chunk/, tests/engine_cost.rs, layers_alloc.rs — under review, do not touch) and GUI-A11Y-SET (element.rs, access.rs, access/). Stay in your four paths.

## Report
Per item: change, test name, red-before yes/no, files, command results with output, generator seeds, anything left.
