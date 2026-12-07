You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for proofs of concept (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Build only what you need. Other agents' work shares the tree: scroll/input routing (ADR-0033: compositor/thread.rs, outbox.rs, scroll.rs, input_log.rs, replay.rs, window.rs input path, app.rs input loop, paint.rs mount_scrollers, list/virtual_list.rs jump/poke) and GPU clip tree (clip.rs, interact.rs route_in/text hits, compositor/mod.rs timeline/hover, paint.rs texts, tests/shown_frames.rs). Reviewers for those may have a crates/*/tests/poc_*.rs file present; ignore it. Known not F1's: process_state CLOSURES stale `outbox.rs Observer.0` entry, clippy process_state.rs:1862, release clippy reactive/runtime.rs:2077 (check whether that one IS F1's).

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A proof of concept: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that PoC, with the observed output pasted. To run it, you may create ONE file `crates/<crate>/tests/poc_<your-tag>.rs` (an integration test using the public API), run only that target (`cargo test -p <crate> --test poc_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the PoC as a unit test (with the module it belongs in) and mark it "PoC not run: needs private API"; it still needs the full code path.
A finding without a PoC is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number, not an estimate. Say so plainly when a PoC did not reproduce; drop that finding.

SCOPE. F1 (ADR-0028 registry): process state is forked/shared/fresh by declaration; ids a caller can hold never repeat across a fork/cold check and rollback; fork handles are generation-checked and dead after rollback; list height loans and reorder commits are compare-and-swap; nothing of the outside world (callbacks, queues, live state) runs or is written inside a fork. Rank IMPORTANT only real bugs/perf problems inside that scope. Others OUT-OF-SCOPE one line each. Minor = NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding: systemic / architectural / long-term / minor; for systemic/architectural name the root cause in one line.

Review F1 round 10 (fix round 9). After a research phase (/tmp/m10/research-f1.md — judge whether it supports the design and whether its citations say what it claims), round 9 DELETED doom-and-rerun. New model: a [Shared] piece first touched in a fork gets a stand-in that lives and dies with the fork; live code makes the real piece at its first live touch; fork outcome is Kept or Dropped only; a Shared init that reads forked or engine state is forbidden (lint + debug panic naming the piece). Decision text: ADR-0028 round-9 section; prior findings /tmp/m10/f1-codex-r9.md.

Files: crates/gui/src/engine.rs, app.rs (check_cold), crates/gui-tls/src/lib.rs (noting, initing), crates/gui/tests/{process_state.rs, fork_doom.rs}, crates/primitives/src/tooltip.rs (WINDOW_OPTIONS [Fork]), pieces changed by the Shared-cell lint (BY_CONTENT → Fork; RESOLVED and diagnostics sets → Fresh — find them with grep), release-gated tests across gui (cfg(debug_assertions)), docs/adr/0028*. Use git diff (F1 hunks only in shared files).

Claims:
1. Stand-in dies with the fork; no rerun; no Doom::Rerun, due list, live-make at rollback or cap. Codex r9 PoCs in tests/fork_doom.rs (late_doom, cached_stand_in, failed_enter, nested_order, caught_stand_in_panic, nested_failure) pass under the new model.
2. no_forked_read: a Shared init reading forked state panics naming the piece (engine::a_shared_init_reading_forked_state_panics_naming_the_piece).
3. "Never made" undo (`unmade`) for slots first made inside a fork.
4. begin builds its guard before entering pieces; keep/settle drop a doomed result inside the fork (a_fork_its_drain_dooms_drops_its_result_inside_it); check_cold keeps a build panic when the fork is Dropped.
5. initing recursion guard (no stack overflow); Shared pieces hold no cells (lint the_lint_catches_cells_in_shared_pieces) — five pieces changed, four allowlisted.
6. Counter lint: two-line advances, pub(...) fields, integer cells, tuple structs; dotted COUNTS staleness fixed.
7. gui lib 1104 pass plain and cold; release lib 1014 pass (fork API stays debug-only; tests needing it gated).

Look for:
- A stand-in identity escaping a kept fork and being compared/used by live code (handles, ids in content compared by the cold check, caches keyed by stand-in identity) — does the cold check get false mismatches or false matches?
- A Shared piece whose init legitimately must read engine state now panicking in real apps (primitives/shadcn) — run primitives/shadcn tests.
- Pieces moved from Shared to Fork/Fresh (BY_CONTENT, RESOLVED, diagnostics): behaviour change on live paths (lost caching, duplicated reports, cost per frame).
- Release gating hiding real release bugs: is any gated test actually about release behaviour?
- Lint false negatives/positives; allowlisted entries hiding real problems.
- Steady-frame allocation/cost added; whether each test fails with its fix removed.

You may run: cargo test -p gui --lib -- engine:: reactive:: clock:: focus:: component:: mailbox holder list::view list::columns app:: ; cargo test -p gui --test process_state --test fork_doom ; cargo test -p gui --doc reactive ; cargo test -p gui --release --lib -- engine:: ; cargo test -p primitives ; cargo test -p shadcn --lib ; GUI_COLD_CHECK=1 on the gui lib filters; your one poc_ target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), PoC code, PoC output (or "not run: needs private API"). Confirm your poc_ file is deleted. Be concise. Return the report as your final answer (do not write files other than the poc_ file).
