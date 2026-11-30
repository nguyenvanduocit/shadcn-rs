# FIELD-REPLAY r4 brief: the replay watchdog (architect, 2026-11-30)

Design: ADR-0040, section "Replay watchdog" (D123). Finding: `docs/m10/field-replay-r3-claude-verify.md`. Classes: 22 and 25,
plus 20 (the threshold must be in the unit its consumer assumes: here that is time spent in app code, not wall time).
Lane: engine. This round is a redesign. It is not a 4th fix round: it implements one rule and verifies it.

## Change

All paths are in `crates/gui/src/field/replay.rs` unless another file is named.

1. **Remove the single budget.** Delete `trial_budget` and `DEADLINE_MARGIN`. Nothing computes a deadline for the
   whole replay.
2. **Publish progress and phase.** Add two fields to `Origins`:
   - `progress: AtomicU64`, which advances on each `Driver::before(index)` and each `start_frame`;
   - `phase: AtomicU64`, which holds `Engine`, `Setup`, `Line(n)` or `Mail(site, nth)`, packed. A small mutex-held
     enum is also fine, because the watcher reads it only once per tick.

   Set the phase at these points:
   - `Engine` when the session starts, and from EOF to the end;
   - `Setup` around the `setup()` call inside `Scenario::field_replay` (`app.rs:2278`), and through the first build
     wherever it runs;
   - `Line(n)` in `before(index)`;
   - `Mail(site, nth)` just before the mail wait.

   Live recording must not pay for this: the writes happen only when the thread has a `PUBLISHER`.
3. **Watcher.** In `execute`, after `SERIAL` has been taken (r3's order stays), loop on `recv_timeout(P = 100 ms)`.
   Each tick:
   - read `(progress, phase)`;
   - if either changed, set `stall = 0`;
   - otherwise add `min(elapsed since the last tick, 2P)` to `stall`.

   Then decide:
   - In `Setup`, `Line` or `Mail`, `stall >= W` gives `Hung { frame, line, at }`.
   - In `Engine`, `stall >= B` gives `Starved { frame, line, waited }`.
   - Either result sets `cancelled`.

   Constants:
   - `W = 10 s + 4 × max(duration of the log's timing incidents)`;
   - `B = 120 s`;
   - `P = 100 ms`.

   For tests, `execute` takes a `Watch { window, backstop }` value. Keep it crate-private, or `#[doc(hidden)]` if the
   integration tests need it. The public `replay(log, setup)` uses the defaults.
4. **The outcome type.** Write the new `Replayed` shape:
   - change `Hung { frame }` to `Hung { frame, line, at: Stuck }`, where `Stuck` is `Setup`, `Turn` or
     `Mail { site, nth }`;
   - add `Starved { frame, line, waited: Duration }`.

   `run_replay` prints and exits as follows:
   - `hung in setup|turn|mail <site:x> <nth> at frame F (line L)`, exit 1;
   - `starved at frame F (line L) after Ns`, exit 2.

   Update the callers and the tests. This is no backward compatibility, as AGENTS.md says.
5. **The mail wait** (`compositor/replay.rs:1636-1643`, field branch only).
   - Replace the 1 s wait with a loop: `mail_logged(at, P)` until the mail arrives, the mailbox closes, or the driver
     is cancelled. You need a way to tell "the mailbox closed" from "nothing yet" (`mail_waiting` gives one bool
     today), so extend `deliver_one` to return both.
   - A closed mailbox gives the same `Err("mail … never arrived")` as today.
   - A cancelled driver returns at once.
   - The non-field branch (5 s) stays as it is (issue 147).
6. **ddmin.**
   - Make the trial result three-valued: `enum Trial { Reproduced, Other, Unresolved(String) }`.
   - `trial` drops its budget argument and takes a backstop of `B + 10 s`. It kills and reaps a child that is still
     running at the backstop (keep the r2 kill path).
   - A child that prints a classified line is `Reproduced` or `Other`, from its last line.
   - These are `Unresolved`: a `starved` line, a kill at the backstop, an I/O error, or no outcome line.
   - `minimize` takes `FnMut(&str) -> Trial`. It retries an `Unresolved` candidate once. If the retry is unresolved
     too, it returns `Err(Unresolved { trial, why })`.
   - The schedule-free probe follows the same rule.
   - `export` maps the error to exit 2 and `minimization unresolved at trial N: <why>`, and writes no files.

## Red tests first

Show each test failing on the current code before you write the fix, and record the failure output in the report. Put
in-process tests in `crates/gui/tests/field_replay.rs` and child-process tests where the existing CLI fixtures live.

| # | Test | Red on current code because | Green means |
|---|---|---|---|
| T1 | `engine_start_stall_is_not_a_hang`: a `cfg(test)` fault stalls the `Engine` phase for 6 s before setup, with a correct app and default watch | the total 5 s budget gives `Hung { frame: 0 }` | `Clean` |
| T2 | `correct_replays_under_cpu_contention_are_clean`: start `2 × available_parallelism()` spinner threads (busy loops with a stop flag) in the test process, then run 8 correct replays in parallel threads, each a 47 ms-class log, with default watch | at the machine's real load the old budget fails (r3 measured 4/4 suites failing at load ~17). Run it at the current load and record the 1-minute load average with the red output. If one red run is not enough, use T1 as the deterministic red and say so | all 8 `Clean`; the test prints the largest `stall` seen in each phase (the evidence in ADR "Revisit when") |
| T3 | `parked_handler_is_hung_in_turn`: a click handler that parks forever, with `Watch { window: 300 ms, .. }` | today it gives `Hung { frame: 2 }` with no line or phase, so it fails to compile or match against the new shape | `Hung { frame: 2, line: <click line>, at: Turn }` within `window + 3P`, timed by the test |
| T4 | `spinning_handler_is_hung_in_turn`: a handler that loops forever without parking, with a short window | the same as T3, and it also shows that wall time is not CPU time | `Hung { at: Turn }`, bounded |
| T5 | `self_rescheduling_timer_is_hung`: a 0 ms timer that re-arms itself, with a short window | no progress test exists | `Hung { at: Turn }`. Turns advancing must not count as progress |
| T6 | `parked_setup_is_hung_in_setup` and `parked_first_render_is_hung_in_setup` | the phase does not exist | `Hung { frame: 0, at: Setup }` for both |
| T7 | `silent_job_is_hung_in_mail`: a sender stays alive and silent (the existing silent-mail fixture), with a short window | today it gives `Diverged` after a fixed 1 s, whatever the load | `Hung { at: Mail { site, nth } }` after the window, not after 1 s. The "mailbox closed" fixture still gives `Diverged` at once |
| T8 | `engine_stall_past_backstop_is_starved`: the T1 fault set longer than `Watch { backstop: 500 ms }` | `Starved` does not exist | `Starved { frame: 0, .. }`. The CLI prints `starved` and exits 2 |
| T9 | `slow_trial_is_unresolved_not_absent`: a unit test of `minimize` with a predicate that returns `Unresolved` for one chosen candidate, then `Reproduced` on the retry | today a timeout is `false`, so the chunk is kept | the same minimum as with an always-resolved predicate |
| T10 | `persistently_unresolved_minimization_fails`: the predicate always returns `Unresolved` for one candidate | today a smaller-or-different log is written | `Err(Unresolved)`. The CLI exits 2 and writes no files (check that the directory is empty) |
| T11 | `trial_kills_a_child_that_never_consumes_its_input` (the existing test), changed to expect `Unresolved` | it returns `false` today | `Unresolved` |

The referee is the broken variant. Temporarily treat the `Engine` phase like app code (W instead of B). T1 and T2 must
then go red. This shows that the phase split is what makes them pass. Record that run, then revert it.

The generator edit: the seeded log generator in the `generated_input_has_identical_outcomes_and_digests` unit test,
or its integration twin, adds a random time-consuming handler (`seeded 0..50 ms` of busy work). Two replays must
still give the same outcome and digests, and neither may be `Hung`.

## Done when

- T1-T11 were red on the old code (output recorded) and are green now. The engine-phase broken variant turns T1/T2
  red.
- The replay suite passes at default `cargo test` parallelism, both plain and with `GUI_COLD_CHECK=1`, twice each,
  while another heavy build runs. Record the 1-minute load average, which must be at or above 10 (class 25).
- `GUI_REPLAY_TO=test` on the noise fixture (issue 142) gives byte-identical output in a quiet run and in a run with
  T2's spinners on.
- `tools/check.sh` and `python3 tools/score.py` pass, and the test count does not go down.
- The report (`docs/m10/field-replay-r2-report.md`, "Round 4") gives the largest stall per phase seen under T2, and
  the margin against W.
- Out of scope, issue filed: the non-field 5 s mail wait (`compositor/replay.rs`, the other branch of `wait`), issue 147.

## Not in this round

- A per-call `UserCode` flag across threads (needs performance-dx-lead).
- Thread CPU time.
- Any change to live recording or its `hang` incident.
- Retrying `Hung`.
