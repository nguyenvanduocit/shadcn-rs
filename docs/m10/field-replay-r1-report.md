# FIELD-REPLAY round 1

The replay owner is `gui`. The target is a field session of up to 32 MB played through the app's setup. The recorded UI frame digest and first incident signature are independent references for replay. The peer research is in [the replay note](../research-2026-11-30-field-replay.md).

## FIELD-4

- `gui::field::replay` and `GUI_REPLAY` run the app on a fresh, headless UI thread, including its window decoration root. The compositor's recorded routing runs the input, grants, and commits. Replay sets the header seed and wall epoch before calling setup, applies text settings from the log, and waits for the observed mailbox address. Digest and mailbox errors report the frame and original source line. The recorder and replay use the same digest definition on independently produced frame reports.
- The new tests initially failed to compile because `replay` and `Replayed` were missing. A genuine live offscreen click report then reproduced the same signature ten times. The fixture discards independent startup hang diagnostics if the host stalls. Mutation of the header seed changed the first digest. A real clock read in a job changed the second digest, and a missing mailbox named its recorded address. Four generated scripts compared the outcome and full digest sequence across two independent replays per seed.
- An app incident that no longer occurs returns `Clean` when the checked stream agrees. Process termination, renderer failure and platform-to-render delay depend on external conditions outside the replayed boundary. They can be exported as workloads, and replay reports the unavailable condition when it cannot reproduce one.
- The source inventory test flags additions to the set of files that directly use `RandomState` or the standard library's hash collections. It is a review trigger, not proof of traversal semantics. The source audit found a generic teardown path where `engine::Parts` and `map_apart` split caller-owned maps into an ordered stream of destructor work. That finding is issue 138, assigned to F4. App-originated standard hash buckets cannot be recovered from this log.

## FIELD-5

- The export command tries the no-observation stream first, then runs ddmin with the original signature as the predicate. Since app setup is once-callable, the CLI restarts the same executable for each trial. The 2,000-noise-line click fixture reproduced after shrinking to at most ten input lines with no recorded schedule.
- A generated Rust fixture compiled, failed with `GUI_FIELD_FIXTURE_BUG=1`, and passed when the fault was disabled. Its red run reported signature `f71cbdc1b6099b24`. The fixture switches the app bug on the shared checkout to exercise both branches without switching commits.
- The existing differential generator reads both dispatch and list-window corpora, replays each prefix in both engines, and then runs generated actions on the resulting state. The local run printed both `click.log` and `scroll.log`. The CLI benchmark reader uses the recorded display timeline and reports main-frame p95 and UI-thread allocations per input event when the counting allocator is installed.

## FIELD-6

- `tools/field.py triage` combines cumulative session counters, retained report metadata and Rust test markers. It ranks by affected sessions times kind weight and preserves manually assigned fixed or bridge status. Its self-test covers two app indexes, weighted ordering, tested, regressed and K8 rows. A pruned signature with no earlier triage entry can have counts without retained metadata.
- `docs/field.md` covers opting in, redaction, Clippy, replay and handing a local report to maintainers. The initial `docs/field-issues.tsv` has the required schema.

## Recording follow-ups

| Issue | Change and verification |
| --- | --- |
| 128 | A separate worker calculates the environment fingerprint. The recorder drains immediately and replaces a fixed-width header placeholder during recording or before sealing. The report and replay tests parse the resulting v3 header. |
| 129 | Startup creates and locks its own report without taking the directory recovery lock. `session_start_does_not_wait_for_recovery_lock` holds that lock across the start and succeeds. The next-launch abort test verifies recovery and indexing. |
| 130 | Known write failures are quarantined under `.incomplete` before releasing the report lock, when the filesystem allows the rename. The unit test puts a quarantined report beside an abandoned one and verifies that only the abandoned one becomes an abort. The issue stays open because arbitrary `std::process::exit` calls leave the same state as an unexplained termination. |
| 132 | The field-off allocation test now opens a real offscreen window and reads its recorder thread through the window-owned session. The measured 600-frame allocation equality remains tested. |
| 133 | The second digest `b399a6f76351ca44` is pinned by default. The unchanged and resized scripts pass the live digest referee. |
| 134 | The seeded live redaction test includes 128 dead keys and 128 clipboard facts, checking substitutions, lengths and absence of original text. Setting `GUI_TEST_SKIP_FIELD_REDACTION=1` made the test fail on leaked fixture text. |
| 135 | The signature keeps the Cargo registry package segment. A unit test distinguishes two crates with the same relative path and checks stability across registry and machine prefixes. |

## Failure-class coverage

| Class | Evidence |
| --- | --- |
| 1, 2, 3, 15, 19 | Click panic replay, existing turn and cleanup fixtures, mailbox arrival and absence, and busy-handler shutdown. Replay calls the existing turn arbiter and mailbox delivery gates. |
| 4, 11, 12, 16 | Header-seed and real-clock digest mutations, seeded independent runs, per-thread replay trace and cold-world recorder isolation. The static audit's remaining teardown finding is filed as issue 138. |
| 13, 17, 20–22 | Existing recorder overflow and retention tests, bounded shutdown, no-recorder offscreen test, the lock regression, and the 2,000-line ddmin fixture. |
| 5–10, 14, 18 | This work neither changes component value laws, layout identity or visibility rules, nor introduces a path-resolving lint or ports a component render. |

The replay entry-point tests were run red before implementation. Several of the follow-up tests were added alongside their fixes and have green evidence only.

## Local checks

- The field library tests and the dispatch/list-window differential passed with and without `GUI_COLD_CHECK=1`. The compositor's recorded live routing scenario also passed.
- All nine replay integration tests passed plain and cold on the final test binary. The field log, incident and source-audit integrations also passed plain and cold.
- `python3 tools/field.py selftest` and `python3 tools/score.py` exited zero. A triage smoke run read an actual retained hang report and indexed it as one affected session.
- The workspace build and dependency bans passed in `tools/check.sh`. The script failed on formatting in the shared `crates/gui/src/styled.rs` and `crates/gui/tests/decoration.rs` and on test-helper Clippy findings in this round. After the test-helper fixes, standalone `cargo clippy -p gui --all-targets --locked -- -D warnings` passed.
