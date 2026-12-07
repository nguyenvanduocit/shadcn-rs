You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-ER-<your tag>` (own build dir). Build only what you need. Other agents are editing right now: ENGINE-COMMIT (crates/gui/src/gpu, compositor, paint.rs, layout/write.rs, layout/patch.rs, layout/mod.rs, motion.rs, chunk/, tests/engine_cost.rs, layers_alloc.rs) and GUI-A11Y-SET (crates/gui/src/element.rs, access.rs, access/, shadcn button.rs, chatcn files). Failures in those areas (e.g. clippy in access/set.rs, the window vblank test) are not this round's.

EVIDENCE. Every IMPORTANT finding must carry: (1) the code path, file:line for each step; (2) a repro test given in full with inputs, expected and actual; (3) a run of it with output pasted. You may create ONE file `crates/gui/tests/repro_<tag>.rs` (integration test, public API), run only that target, paste output, DELETE it before finishing. If it needs crate-private API, give it as a unit test and mark "repro not run: needs private API". Without a repro a finding is at most PLAUSIBLE. Performance findings need a measured number.

SCOPE. GUI-EARLY-READ: a tracked read of an Interaction handle that is not yet bound to a node registers a waiter on that handle only; binding the handle wakes only its own readers; no global history or cap (nothing evicted); untracked reads record nothing; unread waiters are swept with a doubling rule; nothing is swept inside a cold check; a disposed reader leaves no waiter after a sweep. IMPORTANT = a real bug or perf problem in this contract (stale UI, cold mismatch, lost wake, leak, extra re-runs, steady-frame cost).

USER CODE threat model (AGENTS.md): ordinary wrong app code (panic in a reader, re-entry, disposal mid-flight, a handle bound then unbound/rebound, a handle moved between nodes) is in scope.
CLASS each finding: systemic / architectural / long-term / minor (root cause in one line for systemic/architectural).

Review GUI-EARLY-READ round 1 (first review). Files: crates/gui/src/interact.rs, crates/gui/src/interact_early_tests.rs, crates/gui/src/focus_selector_tests.rs, crates/gui/src/reactive/mod.rs (`git diff` / read them; interact_early_tests.rs is new).

Claims:
1. Per-handle waiters replace the 64-entry history and the shared BIND signal; binding wakes only that handle's readers. Tests: first_of_65_early_readers_observes_its_node; readers_of_never_bound_handles_rerun_zero_times_when_others_bind (50 unrelated readers re-run 0 times when 10 handles bind).
2. Generator seeded_early_readers_wake_only_on_their_own_handle_and_match_a_cold_rebuild: 0..200 early readers, handles bind late, never bind, or reader disposed first; seeds 0-31 pass, red on the old code.
3. early_readers_that_go_leave_no_waiter (150 readers → baseline after disposal+sweep); a_sweep_keeps_the_waiters_that_are_read (100 live readers survive a sweep).
4. Issue 384: a_show_reading_focus_visible_follows_a_click_then_arrow_down; focus generator seeded_focus_moves_match_a_cold_rebuild_and_rerun_only_the_two_nodes (seeds 0-31).
5. menu_highlight_measure: focus move 2 bindings, filtered move 3, 0 setups/unmounts.

Look for: lost wake when a handle binds, unbinds and rebinds, or moves to another node; a waiter swept while its reader is still live (sweep keyed on is_alive correctness); sweep during a cold check or during a turn that reads; re-entry (a reader that binds another handle while woken); growth when readers are created and dropped repeatedly without binding; whether the generator's model is independent of the live path; whether each test fails without the fix; every class in docs/failure-classes.md touched (say which you probed).

You may run: `cargo test -p gui --lib -- interact:: focus::` style filters, each also with GUI_COLD_CHECK=1, and your repro. Never a full suite.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important: class, code path, repro code, repro output. Confirm your repro file is deleted. Be concise.
