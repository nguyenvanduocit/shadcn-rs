You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for proofs of concept (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Build only what you need. Other agents are editing the scroll gesture (crates/gui/src/compositor/* incl. outbox.rs, scroll.rs, latch.rs, clock.rs scroll parts, interact.rs scroll parts, app.rs input loop, window.rs, list/virtual_list.rs jump/keep/poke, gui-display) and the GPU clip tree (clip.rs, gpu/*, scene.rs, devtools.rs, app.rs hover/converge, compositor mod/thread/compose, tests/presented_routing.rs) right now. If the build breaks briefly, wait and retry. Failures in those areas are not this round's; known: clippy in compositor/*, process_state ALIVE (compositor/mod.rs) and CANDIDATES/PLACED (clip.rs).

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A proof of concept: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that PoC, with the observed output pasted. To run it, you may create ONE file `crates/<crate>/tests/poc_<your-tag>.rs` (an integration test using the public API), run only that target (`cargo test -p <crate> --test poc_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the PoC as a unit test (with the module it belongs in) and mark it "PoC not run: needs private API"; it still needs the full code path.
A finding without a PoC is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number, not an estimate. Say so plainly when a PoC did not reproduce; drop that finding.

SCOPE. F1 (ADR-0028 registry): process state is forked/shared/fresh by declaration; ids a caller can hold never repeat across a fork/cold check and rollback; fork handles are generation-checked and dead after rollback; list height loans and reorder commits are compare-and-swap; nothing of the outside world (callbacks, queues, live state) runs or is written inside a fork. Rank IMPORTANT only real bugs/perf problems inside that scope. Report others as OUT-OF-SCOPE one line each. Minor = NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding: systemic / architectural / long-term / minor; for systemic/architectural name the root cause in one line.

Review F1 round 9 (fix round 8 after review r8). Round 8 DELETED suspension (engine::live inside forks, Suspension, all swap code) and replaced it with doom-and-rerun. Decision brief: /tmp/m10/f1-fix-r8.md. Files: crates/gui/src/{engine.rs, reactive/runtime.rs, reactive/signal.rs, reactive/mod.rs, component.rs, component/tests.rs, mailbox.rs, holder.rs, element.rs, clock.rs (timer parts), interact.rs (Interaction/Handles only), app.rs (check_cold only), value/source.rs (PROBE)}, crates/gui/src/list/virtual_list.rs (reorder/loan/commit_reorder lines), crates/primitives/src/tooltip.rs, crates/gui/tests/process_state.rs, docs/adr/0028-a-frame-can-fork-in-release.md. Use git diff (F1 hunks only in shared files).

Claims:
1. A [Shared] piece first touched in a fork gets a fork-local stand-in dropped with the fork; the fork is marked Doom::Rerun; after rollback each piece is made live under its own catch, then the fork reruns; reruns capped at gui_tls::CAPACITY (in_cold_frame, now FnMut, and Pipeline::check_cold). ColdFrame::finish() reports the result's worth. Test a_shared_piece_a_check_touches_first_dooms_it_and_is_made_live_after (keys and ids equal a no-check run).
2. A live init that panics is raised once, no rerun: a_shared_init_that_panics_live_is_raised_once_and_not_rerun. Nested first touches converge: nested_first_touches_in_a_fork_converge.
3. InFork::Refuse dooms the fork with Doom::Dropped via engine::drop_fork; check_cold skips the sample; in_cold_frame panics naming the site. Test a_fork_dispatching_a_consumed_flag_is_dropped.
4. WHEN_LIVE is no longer Shared. TooltipProvider::window is Shared with a fixed init + WINDOW_OPTIONS cell; PROBE plain init; holder test uses a Shared memo. No engine::live callers remain.
5. reorder_with whose `to` disposes the list returns the caller's tree in the refusal: a_to_that_disposes_the_list_gets_the_callers_heights_back.
6. Interaction ids minted through unique_id(&INTERACTIONS): a_forks_interaction_is_never_one_live_code_makes. New lint hand_rolled_logged_counters over Logged structs and [Fork(log)] entries (COUNTS allowlist: Handles.reads, list State.shape, scroll State.wheels/generation).
7. Closure lint now catches HRTB, impl-only bounds, multi-line fields/aliases, pub(in path); 8 more sites allowlisted in CLOSURES.
8. OwnerId thread check by per-thread arena serial; Effect compile-fail doctest.
9. Mailbox: one batch per delivery, each handler under its own catch plus one around the batch end: an_effect_two_handlers_wake_runs_once_per_delivery.
10. Cold gui lib: 1092 pass.

Look for:
- Doom/rerun soundness: can the rerun see state the doomed run left behind (live writes, queued effects, timers, mailbox messages, a11y deltas, ids consumed)? Is the rerun result truly equal to a no-check run? What if the fork's input is not replayable (input consumed, clock read)? Does the cap ever fire in normal use (many Shared pieces first touched in one check)?
- A stand-in leaking out of the fork (a handle to it held by live code, or registered somewhere that survives rollback).
- Live init after rollback running while some other cold/fork state is open, or in a different order than a no-check run would (ids/slots diverge).
- Refuse → Dropped: does a sampled check that's always dropped mask a real divergence (false negative)?
- Lint false negatives and allowlist entries that hide real counters/closures.
- Steady-frame allocation/cost added; whether each test fails with its fix removed.

You may run: cargo test -p gui --lib -- engine:: reactive:: clock:: focus:: component:: mailbox holder list::view list::columns ; cargo test -p gui --test process_state ; cargo test -p gui --doc reactive ; cargo test -p primitives ; GUI_COLD_CHECK=1 on the same gui lib filters; your one poc_ target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), PoC code, PoC output (or "not run: needs private API"). Confirm your poc_ file is deleted. Be concise. Return the report as your final answer (do not write files other than the poc_ file).
