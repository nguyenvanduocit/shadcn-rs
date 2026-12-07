You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for reproducing tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Build only what you need, with CARGO_BUILD_JOBS=4. Other agents' work shares the tree and may briefly break the build (wait and retry):
- scroll/input routing (ADR-0033): compositor/*, outbox.rs, scroll.rs input path, input_log.rs, replay.rs, window.rs, edit.rs;
- dispatch turn (ADR-0015): engine/turn.rs (Turn capability, Here, Stored), app.rs Pipeline close, focus.rs, mailbox.rs delivery, component.rs FAULTS/HELD/contain, list/view.rs owned_by_window, tests/window_owns_work.rs, dispatch_*.rs.
Known red, not this round's: compositor::replay::a_fault_before_any_input_loses_and_moves_no_wheel_and_replays (cold run). Other reviewers may have a crates/*/tests/repro_*.rs file present; ignore it.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A reproducing test: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro test, with the observed output pasted. To run it, you may create ONE file `crates/<crate>/tests/repro_<your-tag>.rs` (an integration test using the public API), run only that target (`cargo test -p <crate> --test repro_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the repro test as a unit test (with the module it belongs in) and mark it "repro test not run: needs private API"; it still needs the full code path.
A finding without a repro test is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number. Say so plainly when a repro test did not reproduce; drop that finding.

SCOPE. F1 (ADR-0028 registry, redesigned by ADR-0034): a check runs on the UI thread in a separate world; switching back is structural and calls no app code; disposal of what the check made happens in the check's world; live obligations end with their live owner; identity per world; sealed storage. Rank IMPORTANT only real bugs/perf problems inside that scope. Others OUT-OF-SCOPE one line each. Minor = NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding: systemic / architectural / long-term / minor; for systemic/architectural name the root cause in one line.

Review F1 round 17. Read docs/adr/0034-a-check-switches-worlds-without-running-app-code.md first (S1–S11 and "Built so far").

Claims of this round:
1. Disposal continues past a fault: each box is dropped under its own catch in the check's world; the first fault is the report and later ones (including later drain faults and a runaway's final drain) are listed in order; only a runaway beyond the round bound sets values aside. The check is still Faulted and checks are switched off afterwards.
2. Obligations never wait on a reference count: Root::new registers its unmount with the current scope, else the current window; the pipeline root uses Root::of_pipeline; the obligations lint has a class for "ends on last Rc", which is refused.
3. Logged values are sealed: ForkMap/ForkSlab values must implement ForkValue, whose seal module is private. Allowed: Copy types, gui::engine::Copied<T: Copy>, Rc<dyn Fn()>, and audited engine states. Interior-mutable values and nested logged collections do not compile (compile-fail fixtures with positive controls).
4. Disposal cost: values whose drop cannot run app code (String, Box<str>, containers of those, Copy) are dropped whole; app values one box each. Measured: 1M-entry HashMap<u64, String> teardown within 0.89–1.04× of a plain std drop; app-Drop values 2.5–2.9× (one box per value, by design).
5. V2/V3 generate two faults per run and engine-copied logged Rc values; deliberately broken variants ("stop at the first fault", "keep one drain fault per round", "forget the result after a fault", "Root::new without owner") are each caught.
Admitted open: the S4 table still says a Views or mailbox made with no scope ends on its last handle; the dispatch agent's window ownership is meant to close it.

YOUR MAIN JOB: judge whether the class "the check owns, drops or replaces something it did not make, or a check changes later live behaviour" is closed by construction after this round. Single-site nits are secondary. Areas to examine:
- Continuing disposal after a fault: can a later Drop observe engine state left inconsistent by the earlier fault? Can it write live state (it runs before the switch, under the watch)? Does the watch catch it? Can continuing turn a single fault into an abort (a Drop that panics while another unwinds)?
- Runaway bound: what is still set aside, and can it hold a live obligation now that Root/Views/Sender are owner-bound? Is the admitted Views/mailbox gap real today? If so, show it.
- The seal: any remaining way to put interior mutability behind a logged value (Rc<dyn Fn()> capturing a Cell and mutated through a call in the check? engine states with shared Rc fields), or to reach live interior state through a read.
- Root::new owner: a root made with neither a scope nor a window; a root moved between windows; a root owned by a window that closes during a check.
- inert(): TypeId recognition correctness; a type wrongly treated as inert whose Drop runs app code.
- Oracles: what V2 still does not compare.

You may run: cargo test -p gui --lib -- engine:: holder list::view component:: ; cargo test -p gui --test fork_owns_only_its_own --test fork_doom --test obligations --test process_state ; cargo test -p gui --doc ; GUI_COLD_CHECK=1 on the gui lib filters; your one repro_ target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro test code, repro test output (or "not run: needs private API"). Confirm your repro_ file is deleted. Be concise. Return the report as your final answer (do not write files other than the repro_ file).
