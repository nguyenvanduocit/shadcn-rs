# BIND-VALUE round 2: verify only

This round checks fixes. Do not hunt for new problems.

Read `docs/m10/bind-value-r2-brief.md`, the "Round 2" section of `docs/m10/bind-value-r1-report.md`, D148(1), and your own round-1 report.

## Check

1. **Rerun your own round-1 repro** and mark it FIXED or NOT FIXED, with the observed values.
   - **Codex** (`equal_write_runs_impure_getter`): `elsewhere` stays 0, a fault names the getter, and the engine recovers. Run it in release too (`--release`), because the check must hold there.
   - **Claude** (sibling-order counters): under D148(1), both orders now agree with the live-value rule. The getter counter's proposal is the caller's current value plus 1, in either order. Confirm that the two-updates-in-one-turn test goes from 10 to 12 and that a snapshot variant fails it. Check this by reading; don't edit source.
2. **The read-only scope.**
   - Every engine call of the getter goes through it: a binding, `get`, `get_untracked`, `set`, `update`, and the cold check.
   - A signal created inside the getter may still be written.
   - Release costs at most one flag check per read.
3. **The generator.** It varies sibling order, and its referee computes proposals from the live caller value.
4. **No regression of round-1 passes.** A refused write, branches and two consumers, a steady frame costing 0, panic, and disposal.

## Rules

- Read-only.
- Name the repro `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude), and delete it before you reply.
- Run each check plain and with `GUI_COLD_CHECK=1`:
  - `cargo test --locked -p gui --lib component`
  - `cargo test --locked -p gui --test seeded`
  - `cargo test --locked -p gui --lib reactive`
- Verdict: PASS, or FAIL with the item that is NOT FIXED, its code path, and the repro you ran.
- Raise a new IMPORTANT finding only if round 2 caused it, and only with a repro you ran.
