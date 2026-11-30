# FIELD-REPLAY round 1 · FAIL

## IMPORTANT · FIELD-4 loses the incident's place in the timed stream

A regression test can pass while its timer panic still exists. It can also attribute a later panic to the wrong line. Both failures come from the same ordering rule. `Driver::new` in `crates/gui/src/field/replay.rs:111` extracts the first incident from the stream. In `crates/gui/src/compositor/replay.rs:1715`, only synthetic replay advances the clock to that incident at the end. For a timed log, `Driver::finish` at `field/replay.rs:262` accepts an empty incident queue as clean, or matches the signature and frame even if a later input advanced the clock enough to trigger the panic.

Systemic, affecting timed replay and the generated test assertion. Temporary integration test `qa_fieldreplay_1.rs` scheduled a 50 ms panic on the first render and supplied a grant and commit at zero. A control move at 51 ms fired it in frame 1 and returned `unexpected incident b642f735c90ca5c7`.

| Probe | Expected | Actual, plain and cold |
|---|---|---|
| End with that signature in frame 1 at 51 ms, followed only by the clean trailer | Reproduced | `Clean` |
| Put the incident at 5 ms, then move at 51 ms, in the same frame | Diverged on the recorded sequence | `Reproduced { signature: 13133331273744164295, line: 8 }` |

Exercise incident boundaries as generator steps, including timers before the next input and after the last grant. A later input must not satisfy an earlier timed incident.

## IMPORTANT · FIELD-4 silently accepts a damaged incident

In `crates/gui/src/compositor/input_log.rs:396` the parser preserves an incident as raw text. In `crates/gui/src/field/replay.rs:130` a missing frame or invalid signature skips the expectation. With the v3 header and final line `5 incident panic deadbeef`, replay of an empty page returned `Clean`. The temporary `damaged_incident` assertion requiring `Diverged` failed plain and cold. A partial incident line must produce a parse diagnostic with its source line.

## IMPORTANT · FIELD-6 infers build order from session time

`tools/field.py:100` treats a previously unseen build in a later session as evidence of a post-fix regression. A Python check passed a fixed row for app version 2, then introduced a later session running version 1 of the same app. Output was `old v1 run after v2 fix: regressed`. In the opposite direction, `reports` drops fractional seconds from the filename timestamp. A version 2 report 500 ms after version 1 produced `fixed 2026-11-30T00:53:20+00:00 2026-11-30T00:53:20+00:00`. Both checks called the production `rows` function. Regression status needs evidence that the affected build follows the fix.

## IMPORTANT · FIELD-6 drops the replayability status across reports

`tools/field.py:123` falls back to `new` whenever the set of report flags contains several values. A Python check merged two retained reports for one signature, one marked `truncated`, one `lossy`, with a cumulative index of two sessions. Output was `all reports unreplayable: new`. Neither report can be replayed. Preserve an unreplayable status when every retained report has one.

## Acceptance evidence and limits

- The nine replay integration tests and the source inventory test passed plain and with `GUI_COLD_CHECK=1`. They cover 10/10 same-signature click replays, divergence at frame 1 after seed replacement, divergence at frame 2 for the real-clock job, missing mailbox diagnostics and shrinking to at most ten event lines. The click fixture removes startup hang lines and appends all 2,000 noise moves after the panic.
- The seeded log/digest unit test passed plain and cold. The dispatch/list-window differential also passed both ways and printed `dispatch/click.log` and `list-window/scroll.log`. For class 11 the expected digest comes from a stored live report and replay samples a fresh frame through the same digest definition. The seed and clock mutations actually changed that comparison. The collection audit checks filenames and cannot detect new unordered iteration inside a listed file.
- The generated test failed with the fixture bug enabled (`Reproduced` at line 9, expected `Clean`) and passed with it disabled. This exercises red and green in one checkout. A run against a separate historical recorded commit remains unverified.
- The replay mail branch in `compositor/replay.rs` passes a one-second wait to addressed delivery. The shipped missing-address test exercises an absent mailbox. It does not establish elapsed timeout behavior for an existing silent sender.
- `python3 tools/field.py selftest` printed `field selftest passed`. `python3 tools/score.py` exited 0 before the temporary tests were added (2,759 tests, verdict 85/100). No product files were edited. The temporary Rust probes were removed.
