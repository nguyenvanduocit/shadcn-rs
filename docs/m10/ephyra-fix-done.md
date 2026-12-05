# EPHYRA-FIX — closed at r3 (2026-12-05, D219)

Fixes the four bugs ephyra found. Design and peer notes: [research](../research-2026-12-04-ephyra-fix.md).

- 434 (class 1, panic part-way): a computed whose run panicked gets `FAILED` and computes again on its next
  read. A reader that caught the panic stays linked. A clean recompute after a failure is a write
  (`recovered`, decision C). The `woken` rule in `RunGuard::drop` queues an effect that a recovery reached
  during its own run.
- 435 / 438: `Slot::forced` is gone. `trigger`, `update` and `replace` propagate and shallow-propagate at
  once, as alien-signals `trigger` and Vue 3.6 `triggerRef` do.
- 436: `Selection::splice` never selects rows it inserts.
- 439: `InputLog` writes a source that is not one clean line as one quoted line, and reads it back exactly.

Round 3 deleted the two `DBG_RT` debug blocks (issue 500: clippy `indexing_slicing`). It also removed a
stray `&& false` that had disabled the `woken` requeue. With that stray guard in place,
`an_effect_whose_caught_panic_recovers_during_its_run_runs_again` failed.

Round 3 also deleted leftover `seed == 5639` debug prints in `reactive/tests.rs`, which clippy flagged.

The issue numbers above are the brief's. In the guard they are rows 433, 434, 435, 437, 438 and 500, all
resolved as fixed.

`tools/check.sh` (log below) ends in FAIL, for reasons outside this task's claims. In chatcn,
`tests/poc_b17_qa.rs` is missing, and fmt and clippy fail. GUI-SHOW-DEDUP's clippy fails in
`component/control/tests.rs` and `component.rs`. The build volume ran out of space during the build step.
In the paths this task claims: fmt is clean, `cargo clippy -p gui --lib` and `-p gui-pbt --all-targets` with
`-D warnings` are clean, and no scoreboard ratchet failed.

Tests run in r3, plain and with `GUI_COLD_CHECK=1`: gui lib `reactive::`, `input_log`, `selection` and
`list::view` (146 pass), and the gui-pbt `repros` (6 pass). Run plain only: gui-pbt `selection`,
`input_log` and `reactive_graph`, all passing. `tools/check.sh` log:
`docs/m10/ephyra-r3-check.log`. Verify-only review: one Claude reviewer (Codex was unavailable on
2026-12-05).
