# FIELD-OBS-OPS r1: merged findings (Codex FAIL, Claude PASS)

Attribution and the D385 baseline move: both reviewers confirm (scroll_10k +155 LayoutRun +102 Shape +154 Record
= 157 -> 568; app_data 609 + 38 + 7 + 266 = 920; no op timed twice; no frame-due/timer/mail residual).

F1 [IMPORTANT, Codex, arithmetic repro] crates/gui/tests/field_obs_measure.rs:294 / :424: `field_alloc` sums the
   four interactions before subtracting the telemetry-off allocations, so a +1 on one frame and -1 on another passes
   (off [100,100,100,100], on [101,99,100,100] -> per-frame delta [1,-1,0,0], field_alloc 0). D300 is per frame.
   Fix: compare corresponding interactions one by one (each delta 0); where App Data's shape count varies (issue 852)
   compare like with like or count profile allocations directly. A test that fails on the old summing.
F2 [PLAUSIBLE, Codex] handoff:56 claims "no lock" without measuring it. crates/gui/src/profile/pool.rs:271 calls
   wake() when the pool is full or a wake is due, and a clear latch reaches `waiter.try_lock()` (pool.rs:146).
   Fix: count UI-side lock attempts (a testing-only counter in pool.rs) across the measured interactions, assert 0 on
   measured frames (or name which frames reach it and why it is within D300's exception), and report it.
F3 [IMPORTANT, Codex, predicate repro] field_obs_measure.rs:385: the taller-view assertion checks only that both
   numbers rise; (51 rows, 568 ops) vs (102 rows, 1,000,000 ops) passes. Fix: pin the deterministic counts of both
   views (or assert the exact per-row + fixed-overhead relation) so one extra timed op in the taller view fails.
N1 [NIT, Claude] D385 cited deleted logs: fixed by the orchestrator (cites the harness output / handoff / rows).
N2 [NIT, Claude] the new test was not shown red first: acceptable (a growth guard, no fix behind it); F1 and F3 fixes
   do need red-first.
