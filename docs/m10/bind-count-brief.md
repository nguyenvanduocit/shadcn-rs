# BIND-COUNT: brief (orchestrator, 2026-11-30)

## The task

This is engine-lane work (small, cap 3). It closes issue 195 under D140, a decision by the performance-DX lead; see `docs/decisions.tsv`.

**Goal.** `score.py --measure` must see a closure that re-runs every frame on any phase binding: input mode, layer, tab-after or position. Today `PhaseBinding::evaluate` (`crates/gui/src/layout/binding.rs`) never calls `component::count_binding`. Those runs are therefore invisible in `bindings`.

## Rule (D140)

- Count only a real closure run: put `count_binding()` after the cache-hit early return in `PhaseBinding::evaluate`. This is the same rule as the style and text binding at `binding.rs:87`.
- Use the same `bindings` key. Do not add a new key.

## Tests

Write each test red first. Run each plain and with `GUI_COLD_CHECK=1`.

Put them in `crates/gui/tests/bind_count.rs`; the placeholder file already exists.
- A steady frame adds 0 bindings.
- One input-mode toggle adds an exact, expected count.
- A layer or position binding whose source did not change adds 0.

**Negative control.** Remove the counter and show that the test fails. Record this in the report only, not as a permanent test.

## Baseline

1. Run `python3 tools/score.py --measure`.
2. Review every case whose `bindings` changed, one by one. A rise in a steady-frame or unrelated-interaction case is a bug: stop and report it. Do not re-baseline it.
3. Append fresh rows to `docs/m10/measures.tsv` with the reason `counter widened, D140`. Never rewrite old rows in it or in `score.tsv`.

## Claims

- `crates/gui/src/layout/binding.rs`
- `crates/gui/tests/bind_count.rs`
- `docs/m10/measures.tsv`
- `docs/m10/bind-count-r1-report.md`

## Rules

- Edit only with Edit/Write. Run `cargo check` after each edit.
- `element.rs`, `interact.rs` and `app.rs` belong to GUI-ATTR-LABEL. Ports are editing many shadcn and primitives files; don't touch them.
- Write the report to `docs/m10/bind-count-r1-report.md`. Don't commit.
