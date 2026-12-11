# FIELD-OBS-OPS handoff (issue 1002; D382, D300, D308/D317, D309)

Canonical decisions: **D300** (FIELD-OBS hot-path budget: UI thread, telemetry on minus off, 0 allocations and 0
locks on every frame, except the first intern of a new site; 0 timed ops and 0 tally touches on a steady idle frame),
**D309** (score.py judges FIELD-OBS-MEASURE: EXACT field_alloc/idle_wakeups/dropped_blocks, SIZED +20% timed_ops and
tally_touches), **D382** (the rise is recorded, not blocking, unless D300 is breached; if it is the intended cost of an
accepted decision the baseline moves with that decision named).

## The rise (field_obs_measure, tools/measures.txt line 35)
Baseline row fb645505 (2026-12-09 22:45, docs/m10/measures.tsv ~56139) vs HEAD:
- scroll_one_row: timed_ops 4 -> 7, tally_touches 8 -> 14
- scroll_10k: timed_ops 157 -> 568, tally_touches 365 -> 1187
- app_data: timed_ops 609 -> 919, tally_touches 1218 -> 1838

Suspects: e9a64200 (the profile is told a frame is due by one call at the end of every pipeline turn) and
314d0ef2 (timer and mail handlers open spans; a long turn without a frame ends its own record). ADR-0046/0048 scroll
work after fb645505 may also add spans per scroll step.

## The work (engine lane, cap 3)
1. Run the measure alone (`SHADCN_RS_AGENT=FIELD-OBS-OPS cargo test -q --release --locked -p gui --features testing
   --test field_obs_measure -- --ignored --nocapture --test-threads=1`), and attribute each rise per op kind / site /
   phase to a commit (bisect by building the measure at fb645505's parents only if the op breakdown does not name it;
   read commits, do not check them out: no branches, worktrees or checkouts; use `git show`).
2. Judge each rise against D300: field_alloc and locks per frame must stay 0 (check it, plain and cold), and a steady
   idle frame 0 timed ops / 0 tally touches.
3. For each rise: (a) intended cost of an accepted decision (e.g. 314d0ef2's timer/mail spans) -> say which decision,
   ask performance-dx-lead to record the baseline move; (b) unintended (e.g. the same op timed twice, a frame-due call
   per turn counted as an op, per-row spans on a scroll) -> fix it in crates/gui/src/profile* / the caller, with a
   test that fails without the fix (failure classes 13 per-frame growth, 28 ratchet looser than the step).
4. scroll_10k rising 3.6x while scroll_one_row rises 1.75x smells per-row or per-step; prove whether timed_ops grows
   with rows scrolled or rows visible.

Rules: AGENTS.md; one writer (D340); Edit/Write only; no git writes, no /tmp; filtered tests only; prefix cargo with
SHADCN_RS_AGENT=FIELD-OBS-OPS; `tools/check.sh <your paths>`; report merge paths and a `contract-tests:` line.

## Results
(engineer appends here)

### r1 (2026-12-11): every rise attributed, nothing to fix, baseline moved by D385

Method: the measure alone at HEAD (release, `--features testing`, one thread), then the last measured frame's
tally entries summed by (phase, op, cause kind) from a temporary dump of `report.record` (removed).

| case | timed_ops base -> HEAD | breakdown at HEAD | rise | commit, decision |
|---|---|---|---|---|
| scroll_one_row | 4 -> 7 | Body 1, Binding 3, LayoutRun 2, Record 1 | LayoutRun +2, Record +1 | eddb43ad FIELD-ATTR, D317 |
| keystroke | 0 -> 4 | Input Handler 1, LayoutRun 1, Shape 1, Record 1 | +3 FIELD-ATTR; Handler +1 | eddb43ad D317; 71328eaa FIELD-DETECT (issue 853: engine text edits set Input) |
| scroll_10k | 157 -> 568 | Setup 51, Body 1, Binding 105, LayoutRun 155, Shape 102 (51 layout + 51 paint), Record 154; counted-only Unmount 51 | LayoutRun +155, Shape +102, Record +154 | eddb43ad D317 |
| app_data | 609 -> 920 (919-921) | Binding 570, Effect 38, Handler 1, LayoutRun 38, Shape 7, Record 266 | LayoutRun +38, Shape +7, Record +266 | eddb43ad D317 (ADR-0051 s9: at least 919) |

- On every case, new timed_ops = old timed_ops + the frame's layout_runs + shapes + records (the harness's own
  shape columns, unchanged since the baseline). That is D317's rule: Record, LayoutRun and Shape are timed per
  op, never moved to counted. No op is timed twice. tally_touches = 2 x timed_ops + counted-only touches, and
  that counted part has not changed (51 Unmount on scroll_10k, 0 elsewhere).
- e9a64200 and 314d0ef2 add nothing: no TimerRun or MailAnswer op in any case.
- D300, as measured in r1: field_alloc, idle_wakeups and dropped_blocks were 0, and steady_idle timed and touched
  nothing (all asserted). r1 compared field_alloc as a sum over the four interactions, and it did not measure
  locks; r2 corrects both (below). App Data added_ns 11-14 us, 0.30-0.62% of UI time (span_ns 13-15).
- scroll_10k vs scroll_one_row (step 4): the 400-row jump mounts a whole new window (51 rows: 51 setups),
  11 timed ops per entering row plus 7 per jump (568 = 11 x 51 + 7). The one-row scroll mounts nothing. New
  test `a_list_jump_times_the_rows_that_enter`: the same jump gives equal (timed_ops, rows mounted) in a list of
  10,000 and of 1,000,000 rows, and a jump of 4,000 rows equals one of 400. Green plain and `GUI_COLD_CHECK=1`.
- Baseline: performance-dx-lead's D385 moves it to the HEAD values. Rows were appended to docs/m10/measures.tsv
  at ef651096, citing D385. The app_data 919-921 wobble is issue 852 (owner FIELD-OBS).
- Filed as issue 1010 (POST-RELEASE, minor): scroll_10k seems to shape each entering row's text twice (51 in
  Layout, 51 in Paint). This is engine work that predates the baseline (shapes 102 then too), not profile
  cost.

### r2 (2026-12-11): review r1 F1-F3 (docs/m10/review-field-obs-ops-r1-findings.md)

- F1, field_alloc per interaction: `field_alloc(on, off)` in field_obs_measure.rs now sums each measured
  interaction's |on - off|, and gives u64::MAX when the interactions do not pair up. The unit test
  `field_alloc_is_judged_per_interaction` failed on the old summing (off [100;4], on [101,99,100,100] -> 0,
  expected 2) and passes now. Measured, 4 runs: every interaction of every case allocates the same on as off,
  e.g. app_data [2821, 2758, 3720, 2822] both ways. That holds even where the run's shape count differs per
  interaction (off [8,7,8,7] vs on [7,6,5,7]; issue 852), so no like-with-like filter is needed. The COST line
  prints alloc_off/alloc_on/shapes_off/shapes_on per interaction.
- F2, locks: a testing-only `Feed::lock_tries` (pool.rs) counts the UI side's tries of the waiter lock, made
  in `Shared::wake` only when the latch is clear. Which frames reach it: a frame whose block wakes the consumer
  (a frame with a cause or ops at least 250 ms of frame time after the last wake, or the pool at 48 pending /
  no free block), and only if the consumer took the last wake. That is at most 4 per active second, or a full
  pool. Steady idle frames never reach it. D300's text named no exception for it, so performance-dx-lead was
  asked and decided **D386**: a due wake's single non-blocking try_lock plus unpark is part of the wake, inside
  D300's wake budget. Any other UI lock, a blocking lock, or a try on a frame that does not wake stays a
  breach. The harness asserts, per measured interaction, lock_tries <= that interaction's wakes, and 0 tries
  over the steady idle frames. It prints lock_tries per interaction (measured: [0,0,0,0] on every case, 4
  runs; 0 only because the measured frames fall within 250 ms of the last wake). The unit test
  `the_ui_side_tries_the_lock_only_in_a_due_wake` drives Out::write with set frame times: first busy frame 1
  try; busy frame not due and idle frame due: 0; due with the latch still set: wake counted, 0 tries; due
  after the consumer took the wake: 1 try.
- F3, taller view pinned: `taller_view_times_its_rows` now requires both views to time exactly
  11 x rows mounted + 7 (OPS_PER_ROW, OPS_PER_JUMP: per row a setup, 2 bindings, 3 layout runs, 2 shapes, 3
  records; per jump the body, 3 bindings, 2 layout runs, a record), and the taller view to mount more rows. The
  unit test `a_taller_view_is_judged_by_its_rows` failed on the old predicate ((51 rows, 568) vs (102 rows,
  1,000,000) accepted) and passes now, including the one-op-more case. The 800 px view meets the relation
  exactly, plain and cold.
