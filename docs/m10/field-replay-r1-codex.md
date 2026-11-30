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

## r4 verify

**FAIL.** The four original fixes held. The default-parallel cold suite failed in the queued-replay fixture. T4 and T7 also accept a watchdog that ignores their requested 300 ms window. These two verdicts concern regression coverage.

| Suite at default parallelism | Verdict | Output |
|---|---|---|
| Plain | FIXED | 26 passed, 0 failed, 1 ignored in 36.69 s. |
| `GUI_COLD_CHECK=1` | NOT FIXED | 25 passed, 1 failed, 1 ignored in 122.03 s. At `crates/gui/tests/field_replay.rs:483`, the 20 s wait for the queued fixture's handler to start returned `Timeout` before the fixture asserted either replay outcome. The same test passed alone, cold, in 3.32 s. |
| Plain with 20 external busy loops on 10 logical CPUs | FIXED | 26 passed, 0 failed, 1 ignored in 142.64 s. T2 printed maximum credited stalls of 1.809148291 s in Engine and zero in Setup, Line and Mail. |

For the loaded run, `uptime` at 14:22 reported load averages of 91.81, 70.39, 47.48. Cargo waited for the shared build lock. During test execution at 14:27 the averages were 97.03, 88.85, 63.24. At 14:29 they were 105.00, 93.39, 68.06. All 20 external workers were alive at completion and were terminated and reaped. Each suite skipped the export comparison marked ignored by default.

| Round-one check | Verdict | Independent result |
|---|---|---|
| Timed incident target and later input | FIXED | Plain and cold, the 50 ms timer reproduced the control signature `ef00963552257167` at EOF on line 8. The 5 ms expectation diverged at frame 1, line 8, before the 51 ms move. |
| Damaged incident line | FIXED | Plain and cold, public replay returned `Diverged` for `5 incident panic deadbeef` with a parse diagnostic naming line 6. |
| Triage build order | FIXED | A later sighting of v1 after a v2 fix gave `seen-again`. A v2 sighting after v1 gave `regressed` with fix evidence and `seen-again` without it. The 500 ms timestamp fraction survived. |
| Mixed unreplayable reports | FIXED | Production `rows()` returned `unreplayable` for one truncated and one lossy report with the same signature. |

| Brief test | Verdict | What the permanent test checks |
|---|---|---|
| T1 · engine startup | FIXED | A 6 s engine-start delay with the default watch and a 650 ms delay with a 300 ms app window both require `Clean`. In a temporary version of the short probe, charging the injected delay to Setup gave `Hung { frame: 0, line: 0, at: Setup }` and failed the assertion. |
| T2 · correct replays under contention | FIXED | Eight concurrent callers must return `Clean` under twice the CPU count in spinners. A companion 800 ms engine delay uses a 300 ms window. The permanent assertion failed on the companion probe with the same test-only phase substitution as T1. |
| T3 · parked handler | FIXED | Requires `Hung` in Turn at frame 2, line 8, within 600 ms of handler entry. Substituting a one-second window failed its elapsed-time assertion. |
| T4 · spinning handler | NOT FIXED | At `crates/gui/tests/field_replay.rs:135` the handler spins and the assertion checks frame, line and Turn. The permanent test still passed with its 300 ms window replaced by one second. It lacks an assertion on the requested time bound. |
| T5 · self-rescheduling timer | FIXED | The zero-delay timer keeps arming itself until replay returns. The test requires `Hung` in Turn on line 6, before setting the stop flag. Counting each re-arm as progress would prevent that return. |
| T6 · parked setup and first render | FIXED | Two separate fixtures park in the respective callbacks. Both require `Hung` in Setup at frame 0. |
| T7 · silent mail | NOT FIXED | At `crates/gui/tests/field_replay.rs:390` the fixture verifies the recorded address and a credited mail stall of at least 300 ms. It still passed with a fixed one-second window. The address test separately verifies divergence for absent mail. A credited-stall upper bound of W plus the maximum tick credit would distinguish the two windows. |
| T8 · engine backstop | FIXED | A 500 ms backstop during engine startup must return `Starved` at frame and line zero. The companion child-process test checks the printed location and exit code 2. |
| T9 · transient unresolved trial | FIXED | The retried schedule-free candidate must reach the same minimum as the resolved control. Mapping `Unresolved` to `Other` produced a timed log retaining the grant and failed equality. |
| T10 · persistent unresolved trial | FIXED | The API test requires an error at trial 1. The CLI fixture forces a starved child and checks exit 2, the diagnostic and an empty output directory. Mapping `Unresolved` to `Other` returned a timed log and failed `expect_err`. |
| T11 · child stuck on stdin | FIXED | A real parked child receives a pipe-sized workload of 2 MiB. The parent must return `Trial::Unresolved` within 3 s with a 300 ms backstop. The old false result corresponds to `Other`, which fails this match. |

The four replay unit tests passed plain and cold. The engineer removed the original engine-phase mutation. Its threshold choice is visible in `watch_result`; the independent phase probe moved the injected startup work into Setup through the test API. The window and minimizer mutations reused the permanent test assertions. For T5, T6, T8 and T11 the broken-outcome assessment is by fixture and assertion inspection plus green runs on the current tree. No historical checkout was used.

The one-second substitution produced the same result plain and cold on the compiled QA binary. T3 failed at its 600 ms bound, while T4 and T7 passed. An attempted rebuild during this check hit a missing `record_hoisted` method in concurrent layout edits, so these comparisons used the already-built executable. Both temporary test files were removed.

## r5 verify

**FAIL overall. T2, T4 and T7 are FIXED.** Replay passed at default parallelism, including a cold run with 20 external busy loops on 10 CPUs. Two other requested suites had failures on the current checkout. This verification establishes the observed failures; their cause was outside the round-five checks.

| Round-four check | Verdict | Round-five evidence |
|---|---|---|
| T2 · contention and queued replay | FIXED | The eight replays now share a child process with the fixture’s spinners. The queued fixture in the parent waits for handler entry or replay completion. Both passed plain, cold and under added load. The loaded cold suite passed 26/26 enabled tests in 85.34 s. The one-minute load rose from 13.25 to 46.61. T2’s maximum credited stalls were 2.018 s in Engine and zero in Setup, Turn and Mail. All 20 external workers were reaped. |
| T4 · spinning handler | FIXED | With the 300 ms window, Turn passed at 314 ms plain and 328 ms cold. Substituting one second kept the expected frame 2, line 8 and Turn classification, but failed the permanent 300–500 ms assertion at 1.071 s plain and 1.073 s cold. |
| T7 · silent mail | FIXED | With the 300 ms window, Mail passed at 318 ms plain and 316 ms cold. Substituting one second kept the recorded mailbox address, but failed the same assertion at 1.059 s plain and 1.091 s cold. |

| Default-parallel Cargo suite | Verdict | Plain | With `GUI_COLD_CHECK=1` |
|---|---|---|---|
| `field_replay` | FIXED | 26 passed, 1 ignored | 26 passed, 1 ignored |
| `field_log` | NOT FIXED | 5/6. The 600-frame check at `field_log.rs:197` measured 625 allocations with recording enabled versus 619 in the baseline. A repeat passed 6/6. | 6/6 |
| `field_incidents` | NOT FIXED | 2/5. The hook-replacement child failed, abort recovery found zero abort records instead of one, and the line-shift test could not find its incident log. A repeat passed 4/5 with the same missing-log failure at `field_incidents.rs:75`. | 5/5 on the Cargo run. An earlier direct run of the Cargo-built binary passed 3/5, failing abort recovery and the line-shift test. |

The first plain Cargo recording-suite runs overlapped the loaded replay run. The plain repeats ran after the external workers exited. The T4/T7 probe reused the permanent assertions and changed only the window supplied to replay. The temporary QA file was deleted.
