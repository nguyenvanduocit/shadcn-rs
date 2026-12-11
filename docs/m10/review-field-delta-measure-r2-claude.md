# FIELD-DELTA-MEASURE r2, Claude verify (copied by the orchestrator)

PASS. All six of the Claude r1 findings are fixed or moot. The fixes add nothing new that could be reproduced.
The repro was restored as `crates/gui-telemetry/tests/repro_fdm_claude.rs`, run, and deleted again.

- **F2: FIXED.** The r1 repro (every tid-1 box ends inside the frame slice) now passes. Before, paint ended at 3500
  and commit at 3600, past a frame end of 3100.
  - `BOXES` holds only the six outer phases and the forgiven wait. An import-time assert ties it to `UI_WORK`.
  - Nested ops are drawn inside their phase's box, scaled by `min(1, dur/total)`.
- **N1: FIXED.** The test sets the clock through a `Scripted` guard (attr.rs:522-535).
- **N2: FIXED.** `swap_window` reads each recording's own clock (attr.rs:89-97) and reads no clock while the
  profile is off. The test gives 5 ticks where the r1 code gave 990.
- **N3: FIXED.** The CALIBRATED doc and the three `measures.tsv` rows now say they are release numbers. The debug
  Scrolling figure is 385,652.
- **N4: FIXED.** `span_ns` (wire.rs:763) returns 0 for a denominator of 0.
- **N5: MOOT.** The session's window table is gone.
- **N6: FIXED.** The broken sender is `#[cfg(test)]` only (window.rs:1044, :371), and the referee catches the frames
  it drops.

Runs: gui lib 3/3 and gui-telemetry 2/2, filtered to these tests.
