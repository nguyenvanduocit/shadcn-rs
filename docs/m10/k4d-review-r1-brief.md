You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree on master.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, switch branches, create worktrees or copies, run cargo clean, or use another target dir. Write nothing outside the repo (no /tmp). Another engineer (K4e round 3) is rewriting crates/gui/src/layout/*, element.rs and motion.rs right now. If the build breaks briefly, wait and retry. Failures in those areas are not this round's.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted. To run it, you may create ONE file `crates/gui/tests/repro_<your-tag>.rs` (an integration test using the public API), run only that target (`cargo test -p gui --test repro_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the repro as a unit test (with the module it belongs in) and mark it "repro not run: needs private API"; it still needs the full code path.
A finding without a repro is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number (a counter, a timing or an allocation count), not an estimate. Say so plainly when a repro did not reproduce; drop that finding.

SCOPE. This task's original scope is K4d: exit and presence under control nodes (ADR-0026 "Leaving", "Teardown", "Cold") — a row or branch removed from `each`/`show`/`dynamic_view` whose output declares a timed exit stays frozen and inert in place until its exit ends, then is torn down; a key that returns while leaving is revived (same instance); the cold check and referee agree. Rank a finding IMPORTANT only if it is a real bug or real performance/allocation problem INSIDE that scope. Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. Verdict is PASS when there are no IMPORTANT findings.
Known and deliberately staged (not findings): leave mark and frozen bindings in element.rs/layout (one scenario test ignored for this), motion sampling of a revived row from its exit progress, exits given through a binding closure (`exit_animation(closure)`), the ADR "Leaving" As-built text. Hiding a node (display:none) will no longer play an exit after K4e round 3; exits only on leaving the tree.

CLASS. Also tag every finding with a class: systemic / architectural / long-term / minor. For each systemic or architectural finding, name the root cause in one line.

TINY NUMERIC DIFFERENCES far below what can be seen are NIT at most, unless they accumulate, break determinism or flip a discrete outcome.

Review K4d round 1 (first review). Files: crates/gui/src/component.rs, crates/gui/src/component/control.rs, crates/gui/src/component/presence.rs, crates/gui/src/component/presence/k4d.rs, crates/gui/src/app.rs (pass()), crates/gui/src/motion.rs (two readers only: Motion::exits_play, MotionStyle::exit_end), crates/gui/src/reactive/{runtime,scope,mod,tests}.rs (freeze/thaw, parking, end_structure from D037), crates/gui/tests/k4d_presence.rs.

Claims:
1. Reactive (D037): Scope::freeze drops an effect's/render node's reads but keeps child scopes; Scope::thaw re-queues each parent first; a part frozen by its own freeze stays frozen when its owner thaws (FREEZE_ROOT); effects created under a frozen owner get no first run until thaw; STRUCTURE-marked notified nodes park (structure_pending) until end_structure. Seeded test vs the recompute-everything oracle (1000 graphs).
2. component.rs: Root::resolve ends with end_structure(); expand_control marks scope control() and render node structure(); Callback::call returns None when its owner is frozen; run_post holds a frozen owner's hooks in place and take_due ignores them.
3. control.rs: a removed row with a timed exit (while exits play) is frozen and kept in range, inert, at its old place; rows without exits tear down at once (no extra cost for lists with no exits); a returning key while leaving is thawed and gets item/index rewritten (same instance); an ended exit tears the row down in the next commit of that frame, rows ending together in reverse node order; one pending end per node, ends of gone nodes dropped; a control node inside a leaving row neither reads its source nor commits, live or cold; the cold frame replays the leaving list from live state; PresenceStats counters; test-only faults Suppress::{Revive, DropExit, NoLeave}.
4. app.rs pass(): publishes whether exits play and marks nodes whose exits ended before resolve; releases captures of rows frozen this pass.
5. Failure-class tests in component/presence/k4d.rs (classes 1,2,3,4,7,8,11,13), all failing under NoLeave except 13; referee catches Suppress::Revive and Suppress::DropExit (the "missed revival" check reads the commit's own leaving list — admitted partial independence).
6. Checks: fmt, clippy -D warnings clean; gui lib plain 1400 pass; GUI_COLD_CHECK=1 1398/2 (both attributed to K4e/load); k4d_presence 8 + 1 ignored; process_state, kept_closures, component_lints, primitives, shadcn lib pass.

Look for:
- Every class in docs/failure-classes.md that this change touches. Say which ones you probed. If a finding fits no class there, propose a new class: its name, the question it asks, and this finding as its example.
- Panic in a cleanup/exit callback mid-teardown; re-entry (a cleanup writing the source, disposing the owner, opening a check) while rows are leaving; disposal of the whole control node or window while rows leave; a key leaving, returning, leaving again within one frame and across frames; nested control nodes in leaving rows (each in show in each); revival vs index/item rewrite ordering; frozen state leaking (a frozen effect that never thaws or never disposes; held hooks never released); unbounded growth of the leaving list or pending ends; per-commit cost for lists with no exits (allocation on steady frames); determinism live vs replay vs cold; the referee's partial independence (can a wrong leaving list pass it?).
- Whether the tests prove their claims (would each still pass with the fix removed?).

You may run: cargo test -p gui --lib -- component:: reactive:: presence; GUI_COLD_CHECK=1 for the same filters; cargo test -p gui --test k4d_presence; your one repro file. Use CARGO_BUILD_JOBS=4 and the repo's target/ only.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro code, repro output (or "not run: needs private API"). Confirm your repro file is deleted. Be concise.
