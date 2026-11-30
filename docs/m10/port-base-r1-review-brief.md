You are an independent QA reviewer for a port-lane task (AGENTS.md D112). Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library: crates gui ← primitives ← shadcn). The working tree is uncommitted.

READ-ONLY, with one exception for check tests (below). Do not edit any other file. Do not change git state, run cargo clean, or create extra target dirs. Other agents are editing at the same time:
- RELOCATE: gui element.rs, layout, access.rs, tests/components.rs.
- PRESENCE-EXIT: gui component, motion.rs, app.rs, turn.rs.
- LAY-OVERFLOW: layout/engine.
Their failures are not this review's.

TASK. PORT-base round 1 ports the base family to run-once, `Lay` and K6 typed parts (base legacy sites 23 → 0). The family is: alert, aspect_ratio, avatar, badge, button, button_group, card, empty, item, kbd, label, marker, progress, separator, shimmer, skeleton, spinner, theme and design, plus their primitives (presence, roving, typeahead, collection, label, progress, …) and the docs pages.
- Report: docs/m10/port-base-r1-report.md.
- Claimed files: the PORT-base row of `python3 .claude/guard/guard.py status`.
- Review only the diff in those files.
- PORT-base also made coordinated edits to call sites in the docs/stress examples and the parked app (listed in its report), plus two entries in component_lints.rs.
- popper.rs uses POPFIX's NodeRef positioning (D132, already committed).

RANK A FINDING IMPORTANT ONLY IF it is one of these:
- A component whose output a user would see changed: style or geometry against its Vega floor, or a lost behaviour such as focus, keyboard, a11y role or relation, or disabled.
- A value read once at setup that must follow a signal: theme, design, props or context (failure class 18).
- A remount or lost state on update.
- A part that compiles under the wrong parent when K6 says it must not.
- A ported test that no longer proves what the old one proved.
- A deleted test.
- A scoreboard ratchet or measure REGRESS.
- A public API shape that blocks the final design (no backward compatibility is needed).

EVIDENCE. Every IMPORTANT finding needs:
- The code path (file:line).
- A check test, given in full.
- Its run output, pasted.
To run one, you may create ONE file `crates/shadcn/tests/qa_portbase.rs` (or `crates/primitives/tests/qa_portbase.rs`), run it, and DELETE it before you finish. A finding with no run is at most PLAUSIBLE.

Other findings:
- Legacy-only defects are OUT-OF-SCOPE with the note "bridge, K8".
- Engine contract gaps are OUT-OF-SCOPE, naming the owner.
- Sub-visible numeric differences are NIT.

You may run, plain and with GUI_COLD_CHECK=1:
- `cargo test --locked -p primitives --test blocks --test structure --test form_time_field`.
- `cargo test --locked -p shadcn --test parts_need_roots --test theme_reactive --test theme_groups`.
- `cargo test --locked -p shadcn --lib` filtered to the base components.
Also allowed:
- `cargo test --locked --release -p shadcn --test base_measure -- --ignored --nocapture --test-threads=1`.
- `python3 tools/score.py`.
- The verdict run on one or two base demos only, if needed (crates/shadcn/verdict/run.sh).
Do not run the workspace suite.

Write your result to docs/m10/port-base-r1-codex.md:
- Verdict PASS or FAIL.
- Findings ranked important / plausible / nit / out-of-scope.
- The classes you probed.
- Confirm that your check test file is deleted.
Be concise.
