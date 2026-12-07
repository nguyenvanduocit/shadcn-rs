You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for reproducing tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Build only what you need. Other agents' work shares the tree and may briefly break the build (wait and retry):
- scroll/input routing (ADR-0033): compositor/*, outbox.rs, scroll.rs, input_log.rs, replay.rs, window.rs, edit.rs FieldView;
- dispatch turn (ADR-0015): engine/turn.rs, focus.rs CURRENT/Here, app.rs Pipeline drop/close, mailbox.rs delivery, component.rs FAULTS/HELD/contain, tests/window_owns_work.rs, dispatch_*.rs. That agent is mid-change (a Turn capability, window-owned Stored work).
Known red, not this round's: compositor::replay::a_fault_before_any_input_loses_and_moves_no_wheel_and_replays; dispatch_rules/interaction/window_owns_work/process_state(Here, CURRENT)/obligations(FocusRoot owner call in app.rs) failures from the dispatch agent's in-progress work; clippy in window_owns_work.rs. Reviewers for those may have a crates/*/tests/repro_*.rs file present; ignore it.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A reproducing test: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro test, with the observed output pasted. To run it, you may create ONE file `crates/<crate>/tests/repro_<your-tag>.rs` (an integration test using the public API), run only that target (`cargo test -p <crate> --test repro_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the repro test as a unit test (with the module it belongs in) and mark it "repro test not run: needs private API"; it still needs the full code path.
A finding without a repro test is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number. Say so plainly when a repro test did not reproduce; drop that finding.

SCOPE. F1 (ADR-0028 registry, redesigned by ADR-0034): a check runs on the UI thread in a separate world; switching back is structural and calls no app code; disposal faults fail-stop; live obligations end with their live owner; identity per world; sealed storage. Rank IMPORTANT only real bugs/perf problems inside that scope. Others OUT-OF-SCOPE one line each. Minor = NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding: systemic / architectural / long-term / minor; for systemic/architectural name the root cause in one line.

Review F1 round 16. Round 15's findings (both reviewers) shared one root: the fork machinery held, dropped or replaced things that were not made by the fork. This round claims to enforce, structurally, "the fork machinery may only ever own what the fork made":
- (1) live obligations end with their live owner: Views registers with its scope (owned_by_scope); an audit of all 47 library Drop impls; lint tests/obligations.rs fails on an unlisted/misclassified Drop or a lost owner registration; owner table in ADR-0034 S4.
- (2,10) Parts recurse (Vec, maps, sets, Option, tuples); key and value are separate boxes; maps/sets drained, the empty container (hasher) its own box; app types in [Fresh] need `impl FreshValue` and become one opaque box; Parts sealed.
- (3) cancel_point does nothing while panicking.
- (6) the drain reaches a fixed point under the switch's watch; a displaced value is dropped only when Snapshot::same says it is the live value itself, else quarantined + Faulted.
- (7) [Fork(log)] keys produce LogKey (engine/log_key.rs): no take/set/replace; LogMut has no DerefMut; compile-fail fixtures; backstop Faulted if a container is replaced.
- (8) a plain [Fork] cell the check never wrote contributes nothing to the drain.
- (9) Root::drop queues its unmount via engine::dropped even during the body's unwind.
- (5) font faces and variation sets first used by a check are forgotten at exit; the cold check runs after the live paint.
- (4) V2 generates teardown faults and owner drops, compares worker closure/wakes/loans/claims/all id counters/chunk ids/face ids.
- Mutants caught: last-Rc release, drain boxes live handle, watch after first round, Root::drop in place, backstop removed.
Admitted open: Views made with no scope end only when the last live handle drops; mailbox senders with no scope forgotten by a faulted check keep their handler registered; V2 compares id counters modulo 2^16.

YOUR MAIN JOB: judge whether the class "the fork owns, drops, or replaces something it did not make, or a check changes later live behaviour" is CLOSED BY CONSTRUCTION. Find any case the design still does not cover. Single-site nits are secondary. Ideas:
- Anything live reachable from a value the fork made (opaque FreshValue boxes, closures, Rc captured in a check-made closure) that a quarantine pins, where the live obligation is not owner-bound (beyond the two admitted cases — and judge whether those admitted cases are real defects that need a fix now).
- Snapshot::same: can a live value be judged "not same" (quarantined, pinned live) or a speculative one "same" (dropped live)? Rc pointer reuse after free (ABA)?
- Fixed point: termination bound, a hook that keeps writing; a hook that writes a LogKey or a [Shared] piece; drain order dependence.
- LogKey: any remaining path to move or replace the container (interior API, Clone of LogCell, panic during with_borrow_mut leaving overlay half-written, nested borrows).
- Parts recursion: deep or cyclic structures (Rc cycles), cost at a million-element map in a check (time/allocation per drain — measure).
- Root::drop queued during unwind: ordering against the release queue and shutdown; a root dropped in a check and again referenced.
- Font id forgetting: a face first used in a check then used live in the same frame; glyph atlas entries made in the check.
- Oracles: what V2 still does not compare; any mutant caught only incidentally.

Read first: docs/adr/0034-a-check-switches-worlds-without-running-app-code.md.
Files: crates/gui/src/engine.rs, engine/{frame,frame_report,release,r14,verify,log_key}.rs, component.rs (Root::drop, Root::check), list/view.rs, holder.rs, interact.rs (Handles split), text/fonts.rs, text/mod.rs, app.rs (check placement after live paint), primitives number_format.rs/context.rs, tests/{fork_owns_only_its_own,fork_doom,process_state,obligations}.rs.

You may run: cargo test -p gui --lib -- engine:: holder list::view text:: component:: ; cargo test -p gui --test fork_owns_only_its_own --test fork_doom --test obligations ; cargo test -p gui --doc ; cargo test -p gui --release --lib -- engine:: ; GUI_COLD_CHECK=1 on the gui lib filters; your one repro_ target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro test code, repro test output (or "not run: needs private API"). Confirm your repro_ file is deleted. Be concise. Return the report as your final answer (do not write files other than the repro_ file).
