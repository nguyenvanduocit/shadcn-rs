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

## r2 verify

**PASS.** All four round-one findings are fixed. The independent Rust probes and the engineer’s two incident regression tests passed both plain and with `GUI_COLD_CHECK=1`. Independent Python assertions passed against production `rows()`, and `python3 -B tools/field.py selftest` printed `field selftest passed`. The temporary Rust test was removed.

| Round-one finding | Verdict | Independent probe output | Engineer’s regression coverage |
|---|---|---|---|
| Timed incident and later-input attribution | FIXED | The 50 ms timer reproduced at the 51 ms EOF boundary with the control signature `6ba2df20df82e87a`, line 8. With an expectation at 5 ms and a move at 51 ms, replay returned `Diverged` at frame 1, line 8, with “absent at its recorded position”. | Yes. The seeded timer test checks EOF, a due timer before another input, and an expectation before the timer is due. It also checks the early case after a log round trip. |
| Damaged incident line | FIXED | Public replay of `5 incident panic deadbeef` returned `Diverged`. The diagnostic starts with `line 6: want incident <kind> <16-digit hex signature> frame <number>`. The outer line field is 0 for this parse error. | Yes. The permanent test asserts that the parser rejects this exact record and names line 6. The independent probe verified that the diagnostic reaches the public replay caller. |
| Triage build order | FIXED | A v1 session after a recorded v2 fix gave `seen-again`. A v2 session 500 ms after v1 gave `regressed` with v1 recorded as the fixed build and `seen-again` without that evidence. Last seen retained `.500000000+00:00`. | Yes. The self-test checks an older version, a proven later version, missing fix evidence, and fractional timestamp precision. |
| All retained reports unreplayable | FIXED | One truncated and one lossy report for the same signature produced `unreplayable`. | Yes. The self-test merges both flags for one signature and asserts the resulting status. |

## r3 verify

**PASS.** All four round-one fixes held. The full `field_replay` suite passed at default parallelism in both runs, including the queued replay deadline, the final digest after the last presentation, and capture directory cleanup on unwind.

| Check | Verdict | Observed result |
|---|---|---|
| Timed incident and later-input attribution, plain and cold | FIXED | At 51 ms, EOF reproduced the 50 ms timer’s control signature `5c41201b679215c9` on line 8. Moving the expectation to 5 ms returned `Diverged` at frame 1, line 8, before the 51 ms move. |
| Damaged incident, plain and cold | FIXED | Public replay returned `Diverged` for `5 incident panic deadbeef`. Its parse diagnostic named line 6. |
| Triage build order | FIXED | A later v1 sighting after a v2 fix gave `seen-again`. A v2 sighting 500 ms after v1 gave `regressed` with v1 fix evidence and `seen-again` without it. Last seen retained `.500000000+00:00`. |
| All retained reports unreplayable | FIXED | One truncated and one lossy report for the same signature produced `unreplayable`. |
| `cargo test -p gui --test field_replay` | PASS | Plain 18/18 in 19.78 s. With `GUI_COLD_CHECK=1`, 18/18 in 20.57 s. |

The independent Rust probes passed 2/2 in each mode and were removed. The Python probes called production `rows()`.
