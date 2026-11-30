# FIELD-REC r1

The recording path is in `crates/gui/src/field.rs` and the existing compositor input log. `RunOptions::field` and `GUI_FIELD` enable local v3 sessions. The app macro takes Cargo's package name and version and reads an optional compile-time `APP_COMMIT`. The recorder writes the seed, wall epoch, and a fingerprint of the locale environment and system font faces. The v2 parser and the legacy `GUI_RECORD_INPUT` path still support the compositor's existing fixtures.

- **FIELD-1.** The field writer takes a 2,048-record `sync_channel` with nonblocking producers. It redacts key and IME text, accessibility values, window titles, and clipboard content before serialization. Redacted paste records byte length. The writer flushes pending lines after 250 ms, flushes incident data and clean shutdown, and reserves space under the 32,000,000-byte cap for incident lines and the trailer. Directory and session locks prevent a concurrent opener from treating an active session as abandoned. Retention keeps the newest two sessions per signature and at most 32 reports, with cumulative counts in `index.tsv`.
- **FIELD-2.** The turn arbiter keeps the first panic's site, phase, source location when available, and three innermost owning component names. The hook chains the application's hook. The writer also records abandoned sessions, slow main frames, slow render hops, teardown faults, renderer failure, and duplicate keys. Incident history keeps up to nine frame summaries without causes, key values, or panic payloads. Existing component metadata supplies compact or explicitly assigned names. Fully qualified type names need a change to the shared component mount.
- **FIELD-3.** The live UI stages one report per main frame and sends its FNV-1a count digest after the accessibility update. The optional diagnostic state uses a fresh engine slot. A small `gui-tls` lookup lets disabled threads and cold builds check for the slot without allocating or creating engine state.

## Evidence

- The initial test build failed on the absent field API and v3 frame observation. The field integration suites passed with and without `GUI_COLD_CHECK=1`. They covered redaction, v3 round trip, stable panic signatures across three runs and a source-line change, a replacement hook, a child process abort, a 60 ms live frame, and a skipped layout write.
- The redaction referee scanned the file written by the worker. It passed with redaction on and failed with `GUI_TEST_SKIP_FIELD_REDACTION=1` at the assertion that the generated text was absent. The layout-write variant changed the second digest while keeping the first equal.
- Four recorder unit tests passed plain and cold. They exercised a full channel with the consumer deliberately stopped, truncation and trailer reserve, concurrent session retention, and one 60 ms frame with nine report lines. Four legacy input-log tests, 14 clock tests, five random tests, and 17 dispatch tests passed. The 16 dispatch-turn tests also passed cold.
- The docs Tabs renderer and its Password click, Right Arrow, and End sequence ran through a 600×600 offscreen field window with reduced motion. Four digest records matched in two plain runs and two cold runs. The native `docs --serve` attempt did not produce a window socket in this session, so the probe used the original demo renderer inside a minimal shell.
- `python3 tools/score.py` exited 0 with 769 legacy sites and 33 run-once sites. FIELD-REC formatting and the all-target Clippy steps for `gui` and `gui-tls` passed. The final `tools/check.sh` run exited 1 after `repro_cl1.rs` disappeared during the build, with formatting differences in shared paths and Clippy errors in `shadcn/tests/repro_cl.rs`. Dependency bans and the scoreboard passed in the same run. The separate process-state test reported 12 passes and three failures on concurrent SLICE and ENGFIX paths.

## Budget evidence

| Budget | Result |
| --- | --- |
| Disabled and enabled steady UI allocation | 600 reports in each mode, including disabled again after enabling, measured **0 allocations and 0 allocated bytes**. This measures the field path with steady reports. |
| Saturated queue | The producer completed with the receiver stopped, dropped the extra line, and persisted `lossy`. |
| 32 MB cap | A reduced-cap fixture verified truncation, incident retention, and trailer reserve. The production limit is 32,000,000 bytes. |
| Disk use | Four recorded Tabs runs produced 960–1,335 bytes each before shutdown. At 60 main frames per second, the shortest 38-byte digest line alone would produce 8,208,000 bytes per hour. The proposed 2 MB/hour typical-use target still needs a defined workload. |
| Render-input hop | The 120 Hz offscreen probe started at load 8.19 on ten CPUs and ended at 14.14. No p99 result is accepted from that run. |
| Recorder CPU and idle wakeups | No quiet-machine CPU sample was validated. The recorder waits without a timer after flushing its last pending line. Idle wakeups were not measured. |

## Open issues

- FIELD-REC owns the 2 MB/hour workload definition and the qualified component type metadata gap.
- SLICE owns the shared process-state closure and `SelectContext` findings, plus the workspace check findings in its repro files.
- ENGFIX owns the process-state findings for the chunk timing counter and the app GPU serialization workaround.

The task remains active for external review and the open guard issues. No commit was made.
