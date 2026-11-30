# FIELD-REPLAY round 4

D123 makes the watchdog measure credited time without progress in the current phase. The replay UI publishes coherent line, frame and phase snapshots. The watcher polls every 100 ms, caps a poll's credit at 200 ms, and resets the stall on progress. It starts after the process-origin lock. The app window is ten seconds plus four times the longest logged timing incident. The engine backstop is 120 seconds. Headless GPU draw uses the engine phase, even during the first render.

Mail now uses the same watchdog. Each 100 ms receive distinguishes a pending value from a closed address. A closed address still diverges and a silent sender reports `Hung` with its address. The non-field five-second wait belongs to F3 under issue 147.

The minimizer classifies each child as reproduced, other or unresolved. It retries an unresolved trial once in a fresh process, including the schedule-free probe. A second unresolved result exits 2 and leaves the export directory empty. A child stuck before consuming stdin is killed and reaped at the parent backstop.

## Regression evidence

| Test | Red evidence or baseline | Green criterion |
| --- | --- | --- |
| T1 | On the previous watchdog, the six-second startup injection failed with `Hung { frame: 0 }` after 5.04 seconds. | Correct replay completes `Clean`. |
| T2 | The r3 review recorded four failing suites under load. The r4 phase mutant failed the deterministic startup probe with `Hung { frame: 0, line: 0, at: Turn }` in the spinner test. | Eight 47 ms input logs and the companion probe all complete `Clean`. |
| T3–T5 | R3 reported only a frame for a parked or spinning handler. The previous outcome type cannot represent a stuck turn or source line. | Park and spin name frame 2, line 8 and `Turn`. A timer that re-arms itself hangs on its input line. |
| T6 | The first integration compile on r3 rejected `Stuck::Setup` and the `at` field. | Parked setup and initial render both report `Setup` at frame 0. |
| T7 | The r3 addressed silent-sender test expected a fixed one-second divergence. | A silent existing address times out in `Mail` with that address. An absent one still diverges. |
| T8 | The first integration compile on r3 rejected `Replayed::Starved`. | A short engine backstop reports `Starved`. The CLI renderer prints `starved` and exits 2. |
| T9–T10 | The first integration compile on r3 rejected the three-outcome predicate and the fallible return. | One unresolved result retries to the same minimum. A persistently starved child makes CLI export exit 2 and write zero files. |
| T11 | The r3 child timeout test expected boolean false. | The same blocked stdin child yields `Trial::Unresolved`. |

I ran the T1 startup fixture red on the r3 implementation and ran the initial T6/T8/T10 API assertions against r3, where they failed to compile. I did not run each later fixture individually against r3 before implementation. The table distinguishes the recorded red runs from the r3 baseline behavior.

Both T1 and T2 went red when the engine phase used the app window. The 6-second default-window case alone cannot distinguish a 10-second app window from the 120-second engine backstop, so both tests include a short-window engine probe. T2 also runs the eight default-window workloads under twice the available CPU count in spinners. The phase mutant was removed after both failures were observed.

The seeded input generator adds 0–50 ms of busy work to click handlers. It compares both the outcome and every frame digest over two replays.

## Export and score

The explicit 2,000-noise-event CLI test compared `GUI_REPLAY_TO=test` outputs byte for byte. Both runs produced the same 198-byte Rust module and 191-byte minimized log. The baseline used no added spinners, then the loaded export ran with 20 spinners. The host's one-minute load was 38.22 before the baseline and 60.38 after the loaded run, so this compares the background workload with additional contention. Two subsequent sampling windows found no one-minute load below the 10-CPU count. An idle-host baseline remains unverified.

`python3 tools/field.py selftest` and `python3 tools/score.py` passed. The score ratchet reported 2,786 tests during the run.

## Default parallel runs

Each final suite run used Cargo's default parallelism, with T2's 20 spinners and workspace build or check work overlapping the run sequence. The extra export comparison was run separately.

| Run | One-minute load, start → finish | Result | T2 maximum credited stall, Engine / Setup / Line / Mail |
| --- | --- | --- | --- |
| Plain 1 | 57.22 → 59.44 | 26 passed | 1.307 s / 0 / 0 / 0 |
| Cold 1 | 59.44 → 44.02 | 26 passed | 0.961 s / 0 / 0 / 0 |
| Plain 2 | 44.02 → 34.42 | 26 passed | 1.183 s / 0 / 0 / 0 |
| Cold 2 | 34.42 → 35.00 | 26 passed | 0.728 s / 0 / 0 / 0 |

Zero means no app phase stayed unchanged for a credited poll in those eight correct replays. The measured app-window margin was 10 seconds. The highest engine stall left 118.69 seconds before the backstop. The four watchdog unit tests and the 21 mailbox unit tests passed plain and cold.

## Workspace check

The first `tools/check.sh` run passed the workspace build, Clippy, dependency bans and the score ratchet. It exited 1 on formatting in concurrent edits to `crates/gui/src/compositor/tests.rs`, `crates/gui/tests/cold_focus_within.rs`, `crates/gui/tests/sources.rs`, `crates/shadcn/tests/theme_groups.rs` and `crates/shadcn/tests/theme_reactive.rs`. The next run found formatting differences in concurrent layout changes in `crates/gui/src/layout/engine/{mod,overflow}.rs`. GUI Clippy in that run was blocked by missing `node_count_scan` and `NodeCache::patch_overflow` in the concurrent layout changes. The field replay diff passed `git diff --check`.

A third run passed the workspace build, dependency bans and the score ratchet at 2,792 tests. It exited 1 on formatting in the concurrent layout edits, including `crates/gui/tests/overflow_measure.rs`, and on Clippy diagnostics in `crates/gui/src/layout/engine/{block,flex,grid,row,stack,overflow}.rs`. The files changed for round four passed a scoped `rustfmt --check`.

## Round 5

T2 now runs its eight replays and spinner threads in an isolated test process. The queued-replay fixture uses `recv()` for handler entry. The replay caller also signals if the watchdog returns before entry, so the fixture reports that outcome even if the detached UI still holds a sender. Round 5 changes only test fixtures and this report.

T4 and T7 use the 300 ms watchdog and require their respective Turn and Mail stalls to be within 300–500 ms of credited time. The 200 ms allowance is the maximum credit for a single wake. Substituting a one-second watchdog in each fixture produced the expected `Hung` phase but failed the new bounds. T4 measured 1.045942750 s and T7 measured 1.085255042 s. The substitution was removed before the suite runs.

The first plain run also exposed a pre-existing timing assumption in the real-clock fixture. Live startup outlasted the seven-second cutoff, and the recorded job and its replay both returned false. Replay reported `Clean` where the fixture expected frame-two divergence. The fixture now records the worker's actual live clock sample and compares the replayed sample with it, without a startup deadline.

The clock fixture passed on its own after that change. Scoped `rustfmt --check` and `cargo clippy --locked -p gui --test field_replay -- -D warnings` passed.

The Cargo-built integration binary ran at libtest's default parallelism with `--show-output`. Each standalone run passed 26 tests, with the explicit export comparison ignored as usual. Loads below are one-minute averages.

| Run | Load, start → finish | Duration |
| --- | --- | --- |
| Plain 1 | 27.24 → 40.49 | 56.16 s |
| Cold 1 | 40.49 → 40.19 | 45.00 s |
| Plain 2 | 40.19 → 33.38 | 36.02 s |
| Cold 2 | 33.38 → 26.83 | 35.18 s |
| Plain 3 | 26.83 → 24.90 | 28.95 s |
| Cold 3 | 24.90 → 23.33 | 25.39 s |
| Parallel plain 1 | 23.33 → 39.71 | 48.34 s |
| Parallel cold | 23.33 → 39.71 | 48.43 s |
| Parallel plain 2 | 23.33 → 39.71 | 48.49 s |

The last three suites started together. Each passed 26 tests with one ignored, for nine passing suites in the final matrix. T2's largest credited stall across the matrix was 3.207 s in Engine, with zero credited stall in Setup, Line and Mail.
