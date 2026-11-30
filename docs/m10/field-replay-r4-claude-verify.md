# FIELD-REPLAY r4: Claude verify (reviewer subagent, 2026-11-30)

**PASS.** All five items are FIXED. No correct replay gave Hung or Starved, across loaded runs at load 57–145 (four cold suites plus a workspace build).

1. **The r3 scenario: FIXED.** The largest stall in a correct replay was 4.455 s, in the Engine phase, against the 120 s backstop. The Setup, Line and Mail phases stayed at 0.
2. **A real hang still gives Hung: FIXED.**
   - A parked setup gives `Hung at Setup` after about 10.15 s.
   - A spinning or parked handler gives `Hung at Turn`.
   - Silent mail gives `Hung at Mail` after about 12 s.
3. **ddmin under load: FIXED.** Exports are byte-identical under load. An unresolved trial exits 2 and writes no files.
4. **The T-tests can fail: FIXED.** Checked by reading only. T1, T2 (the short probes), T7, T9, T10 and T11 fail on the broken variant.
5. **The field mail wait: FIXED.** It is now the Mail phase: it polls until the mail arrives, the mailbox closes or the replay is cancelled.

**Minor finding, class 25 in a test fixture.** `a_replay_queued_behind_a_hung_handler_gets_its_own_budget` (`field_replay.rs:483`) waits at most 20 s of wall time for its handler to start. T2's 20 spinner threads in the same process starve it.
- It failed in 5 of 15 parallel suite runs at load 64–145.
- With T2 skipped, the same runs pass 25/25.
- Suggested fixes: a plain `recv()`, or run T2 in its own child process.
