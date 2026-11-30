# FIELD-REPLAY r2: Claude verify (reviewer subagent, 2026-11-30)

**FAIL.** All seven round-1 items are FIXED. The round still fails on one new IMPORTANT finding (N1), which r2
introduced.

| Item | Verdict | Evidence (plain and with `GUI_COLD_CHECK=1`) |
|---|---|---|
| I1 startup hang | FIXED | A hang before the click gives `Reproduced { line: 10 }`. The acceptance tests keep the hang lines. |
| I2 foreign env | FIXED | A fixed app with a foreign env gives `Clean` (3 env values). A panicking app gives `Reproduced`. |
| I3 job seed | FIXED | Live and both replay processes draw `1c46c7d2345a1c53 3b11ca60e9c59f86`, the same across 8 runs. |
| I4 triage | FIXED | A hand-set `fixed` row survives. A v3 report gives `regressed`; a v1 report gives `seen-again`. |
| 140 hung handler | FIXED, with N1 | A parked handler gives `Hung { frame: 2 }` in 5.01 s. A 60 s spin also gives `Hung` at 5.00 s. |
| 141 clock test | FIXED | One fixed cutoff; no shared `OnceLock`. |
| 142 ddmin noise | FIXED | Noise is interleaved before each trigger event; the result is ≤ 10 events with the same signature. |

**N1, IMPORTANT (new failure class 25): concurrent replays fail instead of waiting.**
- Code path: `field/replay.rs`.
  - `execute` computes the deadline before taking the lock (`:461`).
  - It then spins on `SERIAL.try_lock()` until that deadline (`:463-472`).
  - What is left of the budget goes to `recv_timeout` (`:493`).
- Effect:
  - A fixed-app replay started 200 ms after a hung one gives `Hung { frame: 0 }`.
  - Other waiters get `Diverged { "another replay is using the process origin" }`.
  - `cargo test -p gui --test field_replay` at default parallelism fails 6 of 15 tests plain and 5 of 15 cold.
  - With `--test-threads=1`, all 15 pass.

**Filed as issue 144 and folded into r3.** A live log cut right after `obs frame N`, where the frame-N grant comes
before frame N-1's present, trips the debug assertion "the timeline goes forward" (`compositor/mod.rs:1153`). The
end-of-log path in `compositor/replay.rs` calls `h.release()` without moving the clock forward to `drawn_for`, so
replay of a correct app returns `Diverged { frame 0, "replay failed outside a UI turn" }`.

Housekeeping: a failing `a_recorded_click…` run leaves `target/field-replay-<pid>` directories behind. It should
clean up on failure.
