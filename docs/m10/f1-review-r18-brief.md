You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for reproducing tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Build only what you need, with CARGO_BUILD_JOBS=4. Other agents' work shares the tree and may briefly break the build (wait and retry):
- scroll/input routing (ADR-0033): compositor/*, outbox.rs, scroll.rs input path, input_log.rs, replay.rs, window.rs, edit.rs;
- dispatch turn (ADR-0015): engine/turn.rs (Turn capability, Here, Stored), app.rs Pipeline close, focus.rs, mailbox.rs delivery, component.rs FAULTS/HELD/contain, list/view.rs owned_by_window, tests/window_owns_work.rs, dispatch_*.rs.
Known red, not this round's: compositor::replay::a_fault_before_any_input_loses_and_moves_no_wheel_and_replays; primitives tests/blocks.rs (dispatch agent's thread-window rule, in progress). Other reviewers may have a crates/*/tests/repro_*.rs file present; ignore it.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A reproducing test: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro test, with the observed output pasted. To run it, you may create ONE file `crates/<crate>/tests/repro_<your-tag>.rs` (an integration test using the public API), run only that target (`cargo test -p <crate> --test repro_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the repro test as a unit test (with the module it belongs in) and mark it "repro test not run: needs private API"; it still needs the full code path.
A finding without a repro test is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number. Say so plainly when a repro test did not reproduce; drop that finding.

SCOPE. F1 (ADR-0028 registry, redesigned by ADR-0034): a check runs on the UI thread in a separate world; switching back is structural and calls no app code; disposal of what the check made happens in the check's world; live obligations end with their live owner; identity per world; sealed storage. Rank IMPORTANT only real bugs/perf problems inside that scope. Others OUT-OF-SCOPE one line each. Minor = NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding: systemic / architectural / long-term / minor; for systemic/architectural name the root cause in one line.

Review F1 round 18. Read docs/adr/0034-a-check-switches-worlds-without-running-app-code.md first (S1–S11, "What a check isolates", and "Built so far").

Claims of this round:
1. Engine handles hold only an id and fixed data. Root's poisoned flag, instance, down marker and ended flag live in the registry piece ROOTS; Views' state lives in VIEWS. A field lint (tests/process_state.rs, no_gui_field_holds_engine_state_in_a_cell, 68 allowlisted fields with reasons: Plumbing / PerWorld / Immutable) refuses any other Cell-like field in a gui type.
2. Logged values are data: #[derive(ForkData)] (crate gui-derive) requires every field to be ForkData; references, cells, Rc and raw pointers never are. App objects use AppHandle, which forks only the map structure; the app heap behind a handle is outside the check's isolation (render-purity contract, stated in ADR-0034 S7 "What a check isolates").
3. During a check only a Drop listed in the S4 table can queue live work (a LiveDrop token, checked by the obligations lint). Explicit close/dispose/retire inside a check act on the check's world.
4. Every drain splits values through Parts; every audited Parts names every field (lint audited_parts); a drain lint forbids Box::new in drains outside a reviewed list.
5. Root::new, Views::new and mailbox register through one owner path (engine::own/owner): scope, else window, else debug panic.
6. V2 poisons a live root and resolves/closes/disposes it in a check, ends with a speculative close then a live close, refuses ownerless constructors, and compares root and views state from the registry.

YOUR MAIN JOB: judge whether the class "the check owns, drops or replaces something it did not make, or a check changes later live behaviour (engine-owned state only, per the stated boundary)" is closed by construction after this round. Single-site nits are secondary. Areas to examine:
- The field lint: any engine-owned mutable state that escapes it (state in a static that is not a registry piece, in an Rc shared between handle and engine, behind a type the lint does not parse, in primitives/shadcn engine-like types); any allowlist reason that does not hold.
- AppHandle: does any ENGINE path (not app code) mutate or drop what an AppHandle points to during a check?
- LiveDrop: can a listed Drop run during a check for a value that is still live (a clone dropped in the check)? Does the token's construction really only happen in Drop?
- Registry-backed Root/Views state: first-write cost on a large app (many roots/views), identity across worlds, a root created in a check and dropped live.
- Window record shared with the dispatch agent (begin_close/settle_close/finish_close): a check that closes a window and a live close racing in the same turn.
- Oracles: what V2 still does not compare.

You may run: cargo test -p gui --lib -- engine:: holder list:: component:: focus ; cargo test -p gui --test fork_r17 --test fork_owns_only_its_own --test fork_doom --test obligations --test process_state ; cargo test -p gui --doc ; GUI_COLD_CHECK=1 on the gui lib filters; your one repro_ target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro test code, repro test output (or "not run: needs private API"). Confirm your repro_ file is deleted. Be concise. Return the report as your final answer (do not write files other than the repro_ file).

