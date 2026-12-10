# SLEEP-EPOCH r2 Codex verification

**PASS.** Both round-one IMPORTANT findings are fixed. No new IMPORTANT regression surfaced during verification.

- **1a FIXED.** The frame queued before sleep kept its date. The worker-only control reproduced the old error.
  `queued frame expected 1796000000100, got 1796000000100; worker-only control 1796003600100`
  The producer and RUM regression tests cover the two sides of delivery (`profile/pool.rs:1063`, `rum.rs:674`). The repro supplied the UI deltas directly to RUM.
- **1b FIXED.** The second revision of the same view kept its original date after 64 further jumps. A fresh anchor lookup reproduced the old error.
  `same view expected 1796003600200, got 1796003600200; fresh lookup control 1796007200200`
  The regression at `rum.rs:637` covers the same eviction and resnapshot path with 70 jumps.
- **2 FIXED.** Page and input order followed session-monotonic time after the backward wall step.
  `expected (['page-1', 'page-2'], [1, 2]), got (['page-1', 'page-2'], [1, 2])`
  The selftest at `tools/field.py:1059` covers both orderings.

On macOS, the filtered Rust repro passed 2/2 with synthetic clock samples, and the Python stdin repro exited 0. Deleted `crates/gui-telemetry/tests/poc_sleep_epoch_r2.rs`.
