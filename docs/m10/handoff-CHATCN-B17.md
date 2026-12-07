# CHATCN-B17 observability handoff

All 19 elements now have Rust implementations and registered gallery pages. The batch scenario file contains 42 tests. The gallery and scenario source files remain uncommitted in the shared checkout.

| Element | Tests in `tests/observability.rs` |
| --- | ---: |
| Trigger builder | 3 |
| Cost explorer | 5 |
| Token breakdown chart | 5 |
| Latency histogram | 4 |
| Model routing flow | 1 |
| Uptime strip | 4 |
| Budget guard | 3 |
| Graph state viewer | 1 |
| Checkpoint travel | 1 |
| Traces to dataset | 1 |
| Trace waterfall | 3 |
| Span detail | 1 |
| Trace graph | 1 |
| Run scrubber | 1 |
| Run replay | 1 |
| Run diff | 1 |
| Log tail | 3 |
| Error groups | 2 |
| Guardrail log | 1 |

The first five inherited elements were formatted and retained. Cost explorer now uses the shared currency minor-unit formatter. Token breakdown keeps the full numeric range when computing shares. The 14 subsequent elements are in their own modules under `crates/chatcn/src/observability`. Trace waterfall and log tail use `gui::list::virtual_each_in` to build rows around the viewport. The scenarios exercise both components with 4,000 rows.

## Verification

| Check | Result | Wall time |
| --- | --- | ---: |
| `cargo test --locked -p chatcn --test observability` | 37 passed | 14m 31.19s |
| Final observability executable after the checkpoint label adjustment | 37 passed | 5.59 s |
| Same executable with `GUI_COLD_CHECK=1` | 37 passed | 5.78 s |
| `cargo clippy -p chatcn --features gallery --lib --test observability --no-deps -- -D warnings` | Passed after the final adjustment | 1.66 s |
| `rustfmt --edition 2024 --check --config skip_children=true` across the B17 Rust files | Passed | 2.21 s |
| Native gallery scripts for the 18 pages apart from trigger builder | Passed | 1m 43.54s |
| Updated native scripts for trigger builder, checkpoint travel, and trace waterfall | Passed | 13m 30.16s |
| `cargo test --locked -p chatcn --features gallery --test gallery` | Passed | 13m 35.70s |
| Checkpoint scenario rerun with `GUI_COLD_CHECK=1` | Passed | 56.93 s |
| Final checkpoint gallery capture | Passed | 1m 34.18s |

Cargo wall times include waiting for the shared build lock. The original STY-SERA alert import blocker cleared. The first full gallery run exposed a stale filter row when adding a trigger condition. The trigger builder now keeps its control labels and filter values bound to their keyed row. The test covers adding a filter and editing an existing filter while mounted.

The scrubber now gives its slider the wrapper's full width. The uptime strip remains mounted across variants and changes its layout through bindings, which cleared the append failure. Gallery captures are in `target/chatcn-b17-shots`. The waterfall uses Lucide chevrons and has a nesting-depth selector and axis ticks.

After the full gallery pass, the checkpoint timeline's connectors were routed around the labels. The checkpoint scenario passed in 11m 47.30s including the build, followed by all 37 tests plain and cold. The final capture confirmed the connectors clear the labels.

## Filed issues

- Run scrubber progress is painted because gui supports uniform compositor scaling. The requested transform needs horizontal-only scaling.
- Error groups reports the active descending sort in its accessible description. The column header needs an explicit sort-direction semantic.
- Guardrail log uses a straight danger-coloured underline. The blocked excerpt treatment needs wavy underlines on text spans.
- Uptime strip exposed stale keyed rows in the pre-fix app. The live strip had 10 bars after the summary updated for 12 days. Cold verification reported two missing bars and 10 stale widths. The failure was reproduced in both observability executables.

The gallery directory and test-file claims succeeded. The user requested no commit.

## Resumed verification

- Log tail now retains the exact visible snapshot when the user scrolls back, even when the live retention window replaces those entries. The new rollover scenario failed on the retained pre-fix build in 9.98 s. The same scenario checks the arrival count and jump back to the live window.
- The live waterfall computes recorded bounds only when the span data changes. Clock ticks update the running span bars without scanning off-screen spans. A new live-axis test reproduced a cold mismatch at a 1.1 s frame after a 1 s tick. The view now samples time at the tick and uses the same sample in the live and cold calculations.
- A scoped build of the two edited modules passed seven tests in 2.79 s plain and 1.20 s cold. This included both new regression scenarios, the existing 4,000-row scenarios and three shared helper unit tests. The build took 25.44 s using retained Cargo dependencies.
- The independent round-one reviewer in Paseo (`fcd8fd89-6ef6-4df2-a296-3e5154569c9a`) recorded four failures plain and cold on the retained build. One was the log retention failure above. The other three now have permanent regression scenarios and local fixes.
  - `trace_waterfall_drops_selection_actions_while_loading` checks that Enter cannot select a row removed by loading.
  - `log_tail_does_not_count_a_replacement_for_the_same_id_as_new` checks that updating an existing log ID leaves the arrival count steady and that the replacement is visible on resume.
  - `error_groups_merge_messages_with_different_urls_in_parentheses` checks that leading punctuation does not stop URLs from being normalized.
- The resumed source build also exposed the inherited histogram unit test failure. Nearest-rank p99.5 selected the slowest sample on a short series. The axis caps its displayed percentile at the second-slowest sample when available, and the outlier remains in the last bin.
- The final source-based scenario build took 43.77 s. It compiled the current Observability module and scenarios against retained Cargo dependencies and passed all 42 scenarios plus eight helper unit tests in 7.07 s plain and 5.03 s cold. Rustfmt passed in 1.60 s for the batch files and 0.06 s for the shared gallery module.
- The round-two independent review passed. All four review scenarios passed independently plain and cold against the source-based binary. The reviewer verified that each regression covers its original failure. The review repro file was removed.
- All 19 source-based Observability gallery scripts passed in 16.47 s plain and 20.23 s cold after a 49.06 s build. The source-based Clippy check passed in 5.14 s using the workspace lints and chatcn's Clippy configuration. The combined final Rustfmt check passed in 1.78 s.
- The final shared-checkout Cargo tests passed all 42 Observability scenarios plain in 16m 39.73s and cold in 5m 15.34s. The exact Clippy command passed in 7m 54.24s. The full gallery test passed in 13m 15.98s, including 309.92 s running the scripts. These wall times include time waiting on the shared lock. The gallery link emitted a macOS compact-unwind size warning.
- The scoreboard found zero Observability legacy call sites in 5.12 s. The broader measures and flows run was stopped after 102.20 s while the shared build was busy and before it wrote any measurement rows.
