# GATE · 30 November 2026

**No-go for family rollout. Lay fails the long-list work bound on a width-changing edit.** Return the overflow propagation contract to the architect (M12 issue 145). The other four contracts pass for the slice workloads below.

| Page | Component lines, legacy → GATE | Demo lines | Allocations per interaction, legacy → GATE | GATE p95 ms, steady / script | Vega demo score, legacy floor → GATE |
|---|---:|---:|---|---:|---|
| Tabs | 302 → 503 | 93 → 89 | Change at 500 tabs, kept 1,310 → 1,313, unkept 1,405 → 1,408 | 0.002 / 7.825 | 77.1 → 97.0 |
| Select | 810 → 975 | 215 → 222 | At 1,000 options, open 25,792 → 31,792 (+23%), close 23,325 → 14,605 (−37%) | 0.011 / 3.795 | Single and multiple 70.8 → 98.5 each, scrollable 72.8 → 98.9 |
| Command | 718 → 778 | 129 → 129 | At 10,000 items, legacy unavailable → 2,071 per 32 px wheel step | 0.005 / 27.240 | 87.7 → 87.7 (BETTER) |

Physical lines count the three shadcn source files and their corresponding docs pages at `50ebb3a6` and GATE. The interaction comparison uses the [recorded rows](measures.tsv) tagged with that revision. The baseline scoreboard identifies a dirty tree with SLICE work present. Neither an exact-revision command-scroll count nor per-page p95 is recorded there. The earlier all-page artifact used by the baseline scoreboard gives steady p95 of 0.002, 0.008 and 0.004 ms for tabs, select and command respectively. Its load is unknown. The current command probe used the slice’s command fixture, counted UI-thread allocations from wheel through frame and settle, and took the median of 40 successful one-row-height steps.

The release bench ran on shared master at `17012c30` with concurrent edits. All three timings above share one quiet interval, load 9.61 at start and 9.00 at finish on 10 CPUs. All passed the 16 ms **steady** budget. Best-round p50 rose 88%, 23% and 125% respectively against the committed machine baseline. The bench comparison returned SLOWER for all three. M12 issue 146 records the increases under D114. The [GATE scoreboard row](score.tsv) uses cached all-page timing and verdict data. Its interaction run returned eight cases, zero count regressions and zero failed commands. The row excludes the temporary scroll probe from the persistent test count (2,773).

| Contract | Decision and evidence |
|---|---|
| Run-once | **Go.** Three select option probes survived three open/close cycles with zero cleanups. Kept tabs at 500 had zero setups and unmounts, and binding runs fell from 18 to 16. Eager select still runs 2,003 bindings at 1,000 options on open and close. |
| Typed parts | **Go.** K6 verified ten compiler diagnostics, including cross-instance and misplaced parts. The keyed placement and bound-label scenarios passed cold. |
| Lay | **No-go.** Changing one label’s width within a fixed 300 px column visited 1,005 layout nodes for 1,000 mounted rows (three misses). An equal-width edit took two calls (one miss). PORT families can build eager keyed rows, so a parent scan violates the invariant even when almost every visit hits cache. Reconsider when the same in-box rename stays bounded as row count grows and cold geometry agrees. |
| List window | **Go for virtualized command.** The million-item scenario built fewer than 100 rows initially and rebuilt at most two per highlight move. The 10k scroll probe measures allocation cost. It does not establish zero unchanged sibling visits or a historic speedup. |
| Reactive / cold check | **Go for tested changes.** All 26 shadcn slice scenarios passed with cold checking, zero reported differences. The scheme-switch referee also compares independently mounted output. Generic state-adopting remount verification remains with K8. |

**K8 carryover.** Issues 40, 45, 102, 105 and 118 cover hidden-child patching, exit ghosts and duplicate inert handling, implicit boxes at control roots, dormant select motion/placement, and ambiguous component names. K8 also owns worker spawning (33), duplicate-key focus (35), disposed list state (37), toast allocation budget (71), flaky sort refusal (103), cold remount design (126–127) and focus-ring cleanup (137). GATE issue 104 closed under D109. AttachmentDemo’s 100.0 → 99.9 delta was isolated to photo-edge pixels in the S9A capture. Its cause is unbisected and its 100.0 floor is retained.
