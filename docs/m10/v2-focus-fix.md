# V2 finish: the cold-frame focus_within bug, then close V2

Read /tmp/m10/rules.md first and follow it exactly.

Root cause (diagnosed by the V2 agent): a cold tree starts with no focused path, and the path is only set when the focused node is visited (crates/gui/src/layout/patch.rs, the focus-path code). An ancestor visited before its focused descendant gets `focus_within = false`; the live tree finds the path from the previous frame's focus map, so its ancestors get `true`. Regression test: crates/gui/tests/cold_focus_within.rs (fails today). Also fails: two shadcn `callbacks.rs` tags_input tests under GUI_COLD_CHECK=1.

Decision: `focus_within` is a function of the focused node's identity alone, resolved before descent — the focused path is computed once from the focus owner (the same way for live and cold builds), not discovered during the walk. One rule in one place; no ancestor fix-up after the fact. Check that K2's flag sources (handle-owned waiter lists, crates/gui/src/value/source.rs, interact.rs) are woken correctly by the new path.

Then finish V2 (its uncommitted files: .github/workflows/ci.yml, gui/src/testing.rs (Pass/both_passes), gui/tests/{drag_alloc,layers_alloc,compose_alloc,text_alloc,interaction,seeded}.rs, reactive/tests.rs, primitives/tests/laid_out_alloc.rs, stress main.rs --cold, ADR-0012):
- fix the clippy errors in primitives/tests/laid_out_alloc.rs;
- give the 9 remaining `check_cold(false)` scenarios a cold twin through `both_passes` (layout/phases.rs 8 sites, component/tests.rs:1134);
- `GUI_COLD_CHECK=1 cargo test --workspace --no-fail-fast` must be fully green.

Other agents now: gpu/* (V3 fixes). Reviewers read code concurrently (read-only).
Checks: fmt on your files, clippy --workspace --all-targets -D warnings, cargo test -p gui -p shadcn -p primitives, the cold workspace run, bench.sh 0 SLOWER, stress --run threads.
Report briefly per rules.md (test names, fail-without-fix, files, results).
