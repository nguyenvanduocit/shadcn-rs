You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library on wgpu; crates gui ← primitives ← shadcn), branch m10-style. The change under review is UNCOMMITTED in the working tree.

STRICTLY READ-ONLY, with one exception for reproducing tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Build only what you need, with CARGO_BUILD_JOBS=4. Other agents' uncommitted work shares the tree:
- scroll / input routing (ADR-0033): compositor/*, outbox.rs, scroll.rs input path, input_log.rs, replay.rs, window.rs ui_loop;
- F1 check/fork registry (ADR-0034): engine.rs fork/registry/release, engine/frame.rs, engine/log_key.rs, engine/release.rs, engine/r14.rs, engine/verify.rs, engine/disposal_cost.rs, tests/fork_*.rs, tests/obligations.rs.
Judge only the dispatch-turn hunks listed below. If the build breaks briefly, wait and retry. Known red, not this round's: compositor::replay::a_fault_before_any_input_loses_and_moves_no_wheel_and_replays (hop latency under machine load). Other reviewers may have a crates/*/tests/repro_*.rs file present; ignore it.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A reproducing test: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro test, with the observed output pasted. To run it, you may create ONE file `crates/<crate>/tests/repro_<your-tag>.rs` (an integration test using the public API), run only that target (`cargo test -p <crate> --test repro_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the repro test as a unit test (with the module it belongs in) and mark it "repro test not run: needs private API"; it still needs the full code path.
A finding without a repro test is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number. Say so plainly when a repro test did not reproduce; drop that finding.

SCOPE. Dispatch turn (ADR-0015 rules 6 and 7, dispatch section): all work that enters the UI thread from outside runs in a turn of its window; user code reached from there is gated and its panics ordered by one arbiter; scheduled work carries and is owned by its window; a failing component keeps its last good output without switching off the cold check. Rank IMPORTANT only real bugs (wrong state, lost or reordered panics, work run in the wrong window or after its window closed, a check silently not run, blank or stale output that never recovers) and real perf/alloc problems in scope. Others OUT-OF-SCOPE one line each. Minor = NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding systemic / architectural / long-term / minor; one-line root cause for systemic/architectural.

REVIEW ROUND 17. Read docs/adr/0015 (rules 6 and 7 and the dispatch section, including the alternatives) first.

Claims of this round:
1. Turn capability: engine::commit and every engine-owned signal write, environment::put_window_size/put_window_visible/put_reduced_motion, interact::set_window_active and Scenario::take_told require &Turn. The public setters (set_window_size/visible, set_reduced_motion, focus::set_focus), reach/call_out with no turn under way, and reactive::flush open a turn through in_turn, so nothing runs bare. The live loop's resize/visibility go through a turn; app setup runs in the window's first turn (turn_aside in Pipeline::made).
2. Window-owned work: Stored keeps its window for Timer, Mail, AfterLayout (incl. on_mounted/on_updated and stage hooks), Effect and Cleanup (incl. on_unmounted). Closing a window is a turn of that window: Root::close and dispose_effects run before window.close(); a closed window's timers are cancelled at close. Here(None) means the thread's own window (documented), never "whatever is current".
3. Arbiter: the panic whose unwind began first is kept; a Drop that panics during another unwind loses.
4. A contained getter runs once per pass; bound style/text/drawing with no last value contribute nothing rather than re-running.
5. Holds are per root; the cold rebuild treats held instances and held binding values as opaque; Skipped is counted and a checker that only skips fails.
6. Stored kinds are discovered by type; Derive registers its kind; a lint (KEPT_CLOSURES in tests/window_owns_work.rs, ~60 entries keyed by file and line text, stale entries fail) covers every closure the engine keeps; CATCHES allowlist covers catch_unwind/resume_unwind sites.

YOUR MAIN JOB: judge whether the class "outside work or scheduled work reaches user code outside its window's turn, a panic is lost or misordered, or a hold hides a fault or a check" is closed by construction. Single-site nits are secondary. Areas to examine:
- in_turn opening a turn implicitly: which window does it pick when called from a callback of window A while no turn is under way? Can it silently run in the thread window instead of A? Does implicit opening hide a missing entry that should have been explicit?
- Entries still outside a turn: accessibility actions, IME, clipboard, file drop, async/mail wake, window scale change, renderer loss/recovery, app quit, Drop of user values when the app shuts down.
- Close order: work scheduled DURING the close turn (a cleanup that schedules a timer or effect); a window closed during another window's turn; a window closed during a check.
- Arbiter: ordering across nested turns of different windows; a CancelUnwind from a cancelled check reaching the arbiter.
- Opaque cold rebuild: can a held instance hide a missed dependency in its own subtree forever? Does recovery (a held instance rendering again) get checked?
- The KEPT_CLOSURES lint: can a closure stored in a new place escape it (e.g. stored in a struct field via a generic, or in primitives/shadcn)?
- Cost: turn and commit overhead per input/frame (compose_alloc, interaction zero-allocation hover).

Files (crates/gui/src/ unless noted): engine/turn.rs, engine.rs (ONLY turn/dispatch/call_out/reach/caught/commit/arbiter parts), reactive/runtime.rs (flush, effect runs, cleanups), reactive/mod.rs, focus.rs, app.rs (Pipeline::made, close, Live), window.rs entry paths (WindowHandler resized/visible), mailbox.rs, clock.rs, devtools.rs, component.rs (Holds, contain, hold, Root::check, Root::close), layout/binding.rs, layout/patch.rs, element.rs, interact.rs, environment.rs; tests window_owns_work.rs, dispatch_turn.rs, dispatch_kinds.rs, dispatch_rules.rs, dispatch_faults.rs, components.rs.

You may run: cargo test -p gui --test window_owns_work --test dispatch_turn --test dispatch_kinds --test dispatch_rules --test dispatch_faults --test components --test interaction --test compose_alloc ; GUI_COLD_CHECK=1 on the same; cargo test -p gui --lib -- component engine::turn reactive app:: ; your one repro_ target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro test code, repro test output (or "not run: needs private API"). Confirm your repro_ file is deleted. Be concise. Return the report as your final answer (do not write files other than the repro_ file).
