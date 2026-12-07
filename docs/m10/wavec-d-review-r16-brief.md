You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library on wgpu; crates gui ← primitives ← shadcn), branch m10-style. The change under review is UNCOMMITTED in the working tree.

STRICTLY READ-ONLY, with one exception for reproducing tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Build only what you need. Other agents' uncommitted work shares the tree:
- scroll / input routing (ADR-0033): compositor/*, outbox.rs, scroll.rs, input_log.rs, replay.rs, window.rs input path, list/virtual_list.rs;
- F1 check/fork registry (ADR-0034): engine.rs fork/registry/release parts, engine/log_key.rs, engine/frame.rs, engine/release.rs, engine/r14.rs, reactive fork parts, tests/fork_*.rs, tests/process_state.rs.
Judge only the dispatch-turn hunks listed below. If the build breaks briefly, wait and retry. Red tests in those other areas are not this round's (known: compositor::replay::a_fault_before_any_input_loses_and_moves_no_wheel_and_replays; process_state MARKERS_DROPPED/HOOK_WROTE). The user's rule: every reproduced finding gets a root fix, so report everything real.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A reproducing test: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro test, with the observed output pasted. To run it, you may create ONE file `crates/<crate>/tests/repro_<your-tag>.rs` (an integration test using the public API), run only that target (`cargo test -p <crate> --test repro_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the repro test as a unit test (with the module it belongs in) and mark it "repro test not run: needs private API"; it still needs the full code path.
A finding without a repro test is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number. Say so plainly when a repro test did not reproduce; drop that finding.

CLASS. Tag each finding systemic / architectural / long-term / minor; one-line root cause for systemic/architectural.

REVIEW ROUND 16. Fix round 15 decisions: /tmp/m10/wavec-d-fix-r15.md. The implementer's report: /tmp/m10/wavec-d-r15-report.md (read it; it lists every claim, the entries into turn, and the lint allowlists with reasons). Research behind the design: /tmp/m10/research-dispatch.md.

This round claims to make opting out impossible:
1. `engine::turn(window, work)` is the only entry from the outside world (platform input incl. the compositor pull hand-off, mail on both paths, timers, frames, devtools, window creation, accessibility actions). dispatch and window entering are crate-private.
2. One arbiter, total over unwinds: any unwind reaching turn/dispatch is ordered as one more caught panic; Close never drops a held panic; losing payloads are dropped outside the borrow. Local catch/resume sites are removed, with a lint and an allowlist.
3. Window context is captured where work is scheduled and restored where it runs (timers, effects, mail handlers, deferred callbacks); FocusRoot::new does not switch CURRENT; CURRENT is written only by the guard.
4. Ungated user code (render, Bound values, drawing make, a11y bound text, list row recipes, Derive): defined behaviour per kind. 15b: a panicking render keeps the last good output and state and re-renders on change; props-compare panic keeps props/output; setup panic tears down only the half-made instance; layout bindings keep their last value; a cold check is skipped while anything is held; outside a turn the root is torn down. A render panic during input routing does not drop the input.
5. The harness site list is structural (a registry of every stored user-closure kind; a test fails if a kind has no harness case). 15b adds Site::Effect and Site::Cleanup via engine::reach.
6. commit is the only writer of engine-owned signals (sealed writer type).

Your main job: judge whether the class is closed by construction. Look for:
- any path where outside work reaches user code without turn (e.g. a11y actions, window resize/scale, IME, clipboard, file drop, async wake, Drop of user values at unmount or window close, app shutdown);
- any catch_unwind/resume_unwind or panic swallow outside the allowlist, or an allowlist reason that does not hold;
- arbiter ordering errors: a panic lost, resumed twice, or reordered across nested turns/windows; interaction with a Check (fork) inside a turn;
- window context: work running under the wrong window (timers or effects scheduled in window A running in B; a window closed before its timer fires);
- last-good-output holds (15b): stale output that never recovers, a held instance that leaks or pins state, holds that mask a real fault forever, divergence from what the ADR says, cold-check skip that hides a real mismatch indefinitely (does skip have a bound/report?);
- the structural registry: a user-closure kind constructed without the registering constructor (primitives/shadcn included);
- the sealed writer: an engine signal written outside commit;
- cost per input/frame (compose_alloc, interaction zero-allocation hover budget).

Files (crates/gui/src/ unless noted): engine/turn.rs, engine.rs (ONLY turn/dispatch/call_out/reach/caught/commit/arbiter parts), reactive/runtime.rs (flush, effect runs, cleanups), reactive/mod.rs, focus.rs, app.rs, window.rs entry paths, mailbox.rs, clock.rs, devtools.rs, component.rs (Fault/FAULTS/HELD/contain/hold, Root::check skip, Root::resolve), layout/binding.rs, layout/patch.rs, element.rs, interact.rs, environment.rs; tests dispatch_turn.rs, dispatch_kinds.rs, dispatch_rules.rs, dispatch_faults.rs, components.rs; docs/adr/0015 rules 6 and 7.

You may run: cargo test -p gui --test dispatch_turn --test dispatch_kinds --test dispatch_rules --test dispatch_faults --test components --test layers --test interaction --test shown_frames --test presented_routing --test compose_alloc ; GUI_COLD_CHECK=1 on the same; cargo test -p gui --lib -- component engine::turn reactive ; your one repro_ target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro test code, repro test output (or "not run: needs private API"). Confirm your repro_ file is deleted. Be concise. Return the report as your final answer (do not write files other than the repro_ file).

