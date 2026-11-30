You are an independent QA reviewer for a port-lane task (AGENTS.md D112). Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library: crates gui ← primitives ← shadcn). The working tree is uncommitted.

READ-ONLY, with one exception for check tests (below). Do not edit any other file. Do not change git state, run cargo clean, or create extra target dirs. Other agents are editing at the same time:
- PORT-base: shadcn/src base components, primitives blocks.
- POPFIX: element.rs, placement.rs, layout/write.rs, layers.rs, popper.rs, k4green_identity.rs.
- LAY-OVERFLOW: gui/src/layout/engine, overflow_measure.rs.
- FIELD-REPLAY: gui field/replay files.
If the build breaks briefly in their files, wait and retry. Failures in their files are not this review's.

TASK. PORT-rest round 1 moves legacy-render call sites in gui tests, gui-internal tests, shadcn tests, the docs example shell and the stress example to the run-once API, `Lay` and typed parts.
- Report: docs/m10/port-rest-r1-report.md.
- Claimed files: the PORT-rest row of `python3 .claude/guard/guard.py status`. Review only the diff in those files (`git diff -- <files>`).
- Known stops:
  - Issue 154 (RELOCATE): moving a layer.
  - Issue 161 (PORT-base): the stress grid_button variant.
  - The docs gallery and component wrappers depend on page output.
  - message_scroller belongs to PORT-content.
  - Issue 155 is the scoreboard false positive.

RANK A FINDING IMPORTANT ONLY IF it is one of these:
- A ported test that no longer proves what the old one proved: a weakened or dropped assertion, or an assertion that would still pass if the behaviour broke.
- A behaviour change in the docs or stress examples a user would see: lost state, a remount, a stale value read once at setup (failure class 18).
- A run-once body that captures a value which must follow a signal.
- A deleted test.
- A scoreboard ratchet broken by this task.

EVIDENCE. Every IMPORTANT finding needs:
- The code path (file:line).
- A check test, given in full.
- Its run output, pasted.
To run one, you may create ONE file `crates/shadcn/tests/qa_portrest.rs` (or `crates/gui/tests/qa_portrest.rs`), run it with `cargo test --locked -p <crate> --test qa_portrest`, and DELETE it before you finish. A finding with no run is at most PLAUSIBLE.

Other findings:
- Legacy-only defects are OUT-OF-SCOPE with the note "bridge, K8".
- Engine contract gaps are OUT-OF-SCOPE, naming the owning task.
- Sub-visible numeric differences are NIT.

You may run:
- The touched test targets, plain and with GUI_COLD_CHECK=1: typed_elements, sources, cold_focus_within, interaction, fork_doom, dispatch_kinds, window_owns_work, components, theme_groups, theme_reactive, callbacks, initially_open.
- `cargo check --locked -p shadcn --example stress --example docs`.
- `python3 tools/score.py`.
Do not run the workspace test suite.

Write your result to docs/m10/port-rest-r1-codex.md:
- Verdict PASS or FAIL.
- Findings ranked important / plausible / nit / out-of-scope.
- For each failure class you probed, its number.
- Confirm that your check test file is deleted.
Be concise.
