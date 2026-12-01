# BIND-VALUE round 1: review brief (engine lane, cap 3)

## Scope

Issue 221, ADR-0026. Per the bind table in the ADR, `Bind::value` and `with_value` now take a value or a closure. A mounted callback bind keeps the getter and evaluates it inside each binding that consumes it. A component write only calls `on_change`, and the caller owns what is shown. The work is uncommitted in the shared tree.

Read these:
- `docs/m10/bind-value-r1-report.md`
- `docs/research-2026-12-01-bind-value.md`
- ADR-0026, the bind table near line 204
- `docs/failure-classes.md`

Hunks:
- `crates/gui/src/component.rs`
- `crates/gui/src/component/once.rs`
- `crates/gui/src/component/tests.rs`
- `crates/gui/tests/seeded.rs`: the callback-counter generator
- two caller type fixes: `crates/primitives/tests/blocks.rs` and `crates/primitives/tests/form_controls.rs`

Out of scope: other diffs in the tree, which belong to K8-PORT, PLOT-HOVER and FIELD-GATE.

## Hunt for

- **Refused write (Vue #13524).**
  - A component write that the caller refuses, by not updating its state, must keep showing the caller's value.
  - A write the caller accepts shows the new value once.
  - Is anything cached that could show a proposed value the caller refused?
- **The getter as a dependency (class 9).**
  - Do getter reads behind a branch follow correctly?
  - With several consumers of one bind, does each consumer re-run the getter? Is that cost bounded (the research note accepts repeated evaluation)?
  - Is any consumer re-run when an unrelated signal changes?
- **Re-entry and disposal (classes 2, 3, 19).**
  - A getter that disposes its own instance.
  - A getter that writes a signal: is that a fault that names it, or silent?
  - `on_change` after disposal.
  - The arena borrow is released before the getter runs. Check that no stale handle is used after it.
- **Panic (class 1).** A getter panic keeps the last shown value and recovers.
- **Cold isolation (class 12).**
  - Does a cold rebuild call the getter in a way that writes live state?
  - Is the seeded referee independent of the live path? The report says the cold check alone missed the snapshot bug; check that claim.
- **Budgets.**
  - A caller change costs exactly the consuming bindings.
  - A steady frame costs 0.
  - Setups and unmounts don't rise.
- **API final shape.** The `IntoValue` signatures. Is the `"x".into()` ambiguity acceptable DX, or a trap for every string bind? If it is a trap, raise it as IMPORTANT with a concrete caller.

## Rules

- Read-only: edit no source.
- An IMPORTANT finding needs a code path and a repro that was run. Codex names its file `crates/gui/tests/poc_<tag>.rs`; Claude names it `repro_<tag>.rs`. Delete it before you reply.
- Run only narrow tests, each plain and with `GUI_COLD_CHECK=1`:
  - `cargo test --locked -p gui --lib component`
  - `cargo test --locked -p gui --test seeded`
- Classify each finding as IMPORTANT, NIT or OUT-OF-SCOPE.
- Verdict: PASS or FAIL.
