You are an independent QA reviewer for an engine-lane task (AGENTS.md, D112). This is round 1: hunt once.

Repo: /Users/firegroup/projects/shadcn-rs (a Rust GPU GUI library; crates gui ← primitives ← shadcn). The working tree is uncommitted.

## Rules

READ-ONLY, with one exception for check tests (below):
- Do not edit any other file.
- Do not change git state.
- Do not run cargo clean.
- Do not create extra target dirs.

Other agents are editing at the same time:
- RELOCATE: element.rs, layout/write.rs, layers.rs, layout/mod.rs, layout/patch.rs, referee, access.rs, tests/components.rs, tests/relocate.rs
- LAY-OVERFLOW: layout/engine
- PORT-base: shadcn/src and primitives

If the build breaks briefly in their files, wait and retry. Failures in their files are not this review's to judge.

## Task

PRESENCE-EXIT (D131, issue 160): every run-once control-node exit (`show`, a `dynamic_view` key change, an `each` row removal, nested) reports its stages.

The contract:
- `Exiting` when the exit starts.
- `Exited` when it ends, or immediately when nothing animates.
- Revival before the end cancels the exit and reports re-entry on the same instance, with its state kept.
- Disposing the owner mid-exit drops the queued stages.
- A frozen leaving branch runs no user code except its stage listener, through the one gate (class 15).

Read these:
- docs/m10/presence-exit-brief.md
- docs/m10/presence-exit-r1-report.md
- docs/research-2026-11-30-presence-exit.md

The diff to review: `git diff -- crates/gui/src/component/control.rs crates/gui/src/component/presence.rs crates/gui/src/component.rs crates/gui/src/motion.rs crates/gui/src/app.rs crates/gui/src/engine/turn.rs crates/gui/tests/k4d_gate.rs crates/gui/tests/dispatch_kinds.rs`, plus `crates/gui/tests/presence_exit.rs` (new).

Diffs in other files are not part of this task. The one-line POPFIX `inert` edit in motion.rs is already committed. patch.rs:751, `sample(.., held_by.is_some())`, is PRESENCE-EXIT's line, but the file is now RELOCATE's. k4d_gate.rs and dispatch_kinds.rs also carry PORT-rest's reviewed port.

## What to rank IMPORTANT

- A wrong, missing, duplicated or out-of-order stage on any control kind.
- Revival that remounts or loses state.
- A stage delivered into a disposed scope (classes 3 and 19).
- A frozen branch's other user code running: effects, timers, mail or callbacks (class 15).
- A panicking stage listener leaving state inconsistent (class 1).
- A change to teardown order that breaks unrelated cleanup ordering (class 4).
- N leaving rows costing more than linear, or growing every frame (class 13).
- A referee that shares the live path (class 11).
- setups, unmounts or bindings rising in `score.py --measure`.

## Evidence

Every IMPORTANT finding needs all three of:
- the code path, as file:line;
- a check test, given in full;
- its run output, pasted.

To run a check test, create ONE file, `crates/gui/tests/qa_presence_<tag>.rs` (tag: `codex` or `claude`). Run it with `cargo test --locked -p gui --test qa_presence_<tag>`, plain and with GUI_COLD_CHECK=1, then DELETE it before you finish. Edit only with Write/Edit.

A finding with no run is at most PLAUSIBLE. Legacy-only defects are OUT-OF-SCOPE, marked "bridge, K8". Sub-visible numeric differences are NIT.

## What you may run, plain and cold

- `cargo test --locked -p gui --test presence_exit`
- `cargo test --locked -p gui --test k4d_gate`
- `cargo test --locked -p gui --test dispatch_kinds`
- `cargo test --locked -p primitives --test blocks presence`
- `cargo test --locked -p gui --lib component`

Do not run the workspace suite.

## Output

Write docs/m10/presence-exit-r1-<tag>.md (Claude: return the text instead if you cannot write it). It should contain:
- the verdict, PASS or FAIL;
- findings ranked important / plausible / nit / out-of-scope;
- the classes you probed;
- confirmation that your check test file is deleted.

Be concise.
