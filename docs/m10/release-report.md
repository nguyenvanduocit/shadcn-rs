# RELEASE r1 report

The product-manager recorded GO for 0.1 at `cfdb4d27` on 2 December 2026. D173 requires the verdict harness, floors, baselines and release documents to be committed before tagging. [Decision ledger](../decisions.tsv)

| Criterion | Evidence | Result |
| --- | --- | --- |
| R1 | Zero legacy sites across all categories, 480 run-once sites | Pass |
| R2 | The scoreboard counted 35/36 critical tasks before the decision. D173 closes RELEASE, the final task | Pass |
| R3 | 3,138 test declarations, no count ratchet tripped | Pass |
| R4 | 42/42 live and 42/42 cold | Pass |
| R5 | Both full runs scored 99/100. All 389 per-demo scores matched. The qualifying floor was 96 and the verified new floor is 99 | Pass on aggregate |
| R6 | 63 measured interactions, zero regressions and zero failed commands | Pass |
| R7 | #178 and #213 closed after measurement. Zero open issues on the critical path | Pass |
| R8 | Locked workspace build with all targets, workspace fmt check, all-target workspace Clippy with warnings denied, workspace rustdoc with warnings denied and dependencies omitted, all three API snapshots and seven API fixtures passed | Pass |

The macOS linker warned that the large unwind section exceeded the compact unwind table limit when building the docs example and gui tests. The build completed.

The first RELEASE row in `score.tsv` includes 35/36 critical tasks done, 2.8 rounds and 0.2 days averaged over the last five closures, and engine debt 20. Its bench columns read a 43-hour-old file (5.356 ms maximum steady p95, 9,128 allocations/frame summed across pages, 4,321 commit allocations). The release baseline below supersedes those measurements.

The first full visual run graded 379 PASS, five WARN, four BETTER and one FAIL. FieldResponsiveDemo scored 36.7, exactly its committed row. CommandDemo scored 87.8, also its committed row. The only below-baseline demo was AttachmentDemo at 99.9 against 100.0, so the per-demo check exited 1. Its repeat on the attachment page scored 99.9 again. The Rust PNG SHA-256 was `556f30a8f0dad260ab331071b50b271e158a61db65a9cf3201de0f408686b018` both times and matched the seven earlier runs. The full run's Chrome reference started `f7b8ae377a023cee`, while the attachment repeat and seven archives started `ae77495494a4bafd`. The archived captures also scored 99.9. The 100.0 row has no corresponding reference in these archives. Issue 219 tracks this long-standing reference-capture gap.

Keep the four S9E harness changes. The harness uses GPU rasterization, checks the reference server root, warms the syntax highlighter, drains animation callbacks and hides the blinking caret for capture. The diff contains no change to the scorer, tolerances or crop geometry. Two full runs on the same build agreed on all scores at one decimal place. Each run supports all 19 previously modified baseline rows. Applying the release ratchet raised 25 further rows from their working-tree values and raised the aggregate floor to 99. AttachmentDemo retains its 100.0 per-demo floor.

The first full run started with 6.7 GiB available and load 3.19 on 10 CPUs. The second started with 5.6 GiB and load 3.29. A load monitor checks the quiet-machine benchmark preconditions every 20 seconds.

## Release benchmark

D172 permits a one-minute load below 3.5 on this ten-core Apple silicon machine while no Cargo or rustc process exceeds 1% CPU. The original threshold of 2 was never reached during monitoring (minimum 2.757). The release binary was prebuilt, no verdict ran alongside the benchmark and the build volume had 6.1 GiB available throughout the recorded runs.

| Run | Load before | Load after | Background remit CPU before | Result |
| --- | ---: | ---: | ---: | --- |
| Four pages A against B0 | 3.304 | 3.279 | 98.1% | 4 PASS, exit 1 on comparison to B0 |
| Four pages B against A, `--prev` | 3.279 | 3.177 | 99.3% | 4 PASS, exit 0 |
| Retained full A against B0 | 2.918 | 2.947 | 99.2% | 78 PASS, 7 FAIL |
| Retained full B against A, `--prev` | 2.947 | 3.028 | 99.5% | 78 PASS, 7 FAIL |

At every before/after sample, `ps -o pid,%cpu` gave the same five Cargo readings: 4274 0.0%, 32639 0.0%, 35191 0.0%, 51023 0.0%, 98656 0.0%. No rustc process appeared. PID 18355, another project's remit process, occupied one core.

| Page | B0 / A / B best p50 (ms) | A / B steady p95 (ms) | B0 / A / B instructions | B0 / A / B allocations |
| --- | --- | --- | --- | --- |
| Badge | .001 / .001 / .001 | .002 / .002 | 39,817 / 62,921 / 62,917 | 1 / 1 / 1 |
| Command | .001 / .002 / .002 | .004 / .004 | 57,625 / 113,604 / 114,614 | 6 / 3 / 3 |
| Select | .008 / .009 / .009 | .010 / .009 | 167,125 / 205,047 / 205,032 | 51 / 50 / 50 |
| Tabs | .001 / .002 / .002 | .002 / .002 | 48,464 / 73,085 / 73,060 | 3 / 3 / 3 |

B0 stores best p50 only among timing metrics, so it supplies no per-page p95 comparison. Instructions rose over 20% against B0 in all four pages, including the badge control (issue 179). The four-page repeat passed against A. The retained full comparison found zero SLOWER and zero FASTER in 85 pages, hence no A-to-B regression by the benchmark comparator. Maximum steady p95 was 2.667 / 2.763 ms across runs, under 16 ms. The sum of steady allocations per frame was 1,293 in each run. Summed peak commit allocations were 4,730 / 4,737.

The following budgets count allocations during a steady commit. Issue 250 tracks the misses for post-release prioritization. D114 and D172 allow these recorded misses at release.

| Page | Cap | Full A | Full B | Absolute spread |
| --- | ---: | ---: | ---: | ---: |
| Chart | 202 | 207 | 207 | 0 |
| Dialog | 8 | 12 | 12 | 0 |
| Drawer | 143 | 274 | 274 | 0 |
| Kbd | 4 | 8 | 8 | 0 |
| Sonner | 7 | 11 | 11 | 0 |
| Subagent | 570 | 583 | 583 | 0 |
| Terminal (missed only in the earlier pair) | 540 | 534 | 536 | 2 |
| Test-results | 648 | 942 | 944 | 2 |

An earlier full pair during this session also reported seven misses each and zero SLOWER. Kbd missed only in its first run and Terminal only in its second, so their grades cross the cutoff within observed variation. I repeated the pair to retain all environment readings after the first process log was truncated. The script rotated the original JSON files. The table gives the retained pair's measurements; the earlier pair supplies grade observations only.

The release baseline stores run B's values, run A's observations and each page's absolute spread for best p50, steady and script p95, instructions, allocations, allocated bytes and commit allocations. The spread is the D172 noise band. A future load-below-2 measurement outside that spread supersedes it. [85-page release baseline](../../crates/shadcn/bench.baseline.json)
