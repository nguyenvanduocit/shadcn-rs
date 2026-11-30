# FIELD-REPLAY r3: Claude verify (reviewer subagent, 2026-11-30)

**FAIL.** N1, issue 144 and the cleanup are fixed. The watchdog under load is IMPORTANT.
The Codex r3 verify is PASS (`field-replay-r1-codex.md`, "r3 verify").

| Item | Result | Evidence |
|---|---|---|
| N1 (class 25): lock wait | FIXED | `execute` (`replay.rs:462-466`) takes `SERIAL` before it sets the deadline. A hung replay and two correct ones 200 ms later gave Hung{2}, Clean, Clean. |
| Suite in parallel | FIXED | 18/18 plain ×2 and 18/18 cold ×2 at load 21→14. |
| Issue 144 | FIXED | `cut-after-digest.log` and three variants all gave Clean. |
| Cleanup | FIXED, with a NIT | Sibling fixtures still leak on failure: `field-cli-<pid>`, `field-origin-<pid>.log`, and `record_digests`. |
| Watchdog under load | **IMPORTANT** | See below. |

**The watchdog.**
- `trial_budget` (`replay.rs:83-92`) is the last stamp in the log plus `DEADLINE_MARGIN = 5 s` (`:25`), in wall-clock time. It covers thread spawn, startup, setup and playback, and every ddmin trial uses the same budget (`:738`).
- When it expires, the result is `Hung { frame }` with no retry and no "environment" label. `run_replay` prints `hung at frame 0` and exits 1.

Measured:
- A quiet replay takes 230–320 ms.
- At load 13–19 the same replay took up to 3.07 s.
- At load about 17 (four cold suites plus a workspace build), all four runs failed one test with `Hung { frame: 0 }` against an expected Clean, or against Hung{2}.
- At load 19–25, a correct 47 ms log's replay child printed `hung at frame 0`.
- This machine normally runs at load 17–31 (issues 82 and 86).

Suggested direction: time progress, not total wall time. The deadline resets when a frame or line moves forward, startup gets its own budget, and a timeout at frame 0 is retried or reported as an environment limit rather than Hung.

The same weakness applies, untested, to the 1 s wall-clock wait for job mail at `compositor/replay.rs:1636-1643`.
