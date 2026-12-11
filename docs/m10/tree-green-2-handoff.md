# TREE-GREEN-2 handoff

Goal: every test and measure named in these issues is green on HEAD, each at its root cause. Issue-burn queue
task 6 (docs/m10/issue-burn-2026-12-11.md). Lane: engine for 845, 979 (state leaks); port-style fixes elsewhere.

Issues (read each card in full: `grep -l "^id: N$\|#N\b" .kanban/tasks/*` or `python3 .claude/guard/guard.py issues`):
- 845 `interact::tests::a_trim_between_settles_hides_no_change_from_the_focus_rules` fails deterministically
  (filtered run 'focus').
- 941 `gui --test restyle range_append_measure` fails at restyle.rs:425 "restyle allocation overhead grew: [7,7,7]".
- 961 `compositor_state::replay::a_fault_before_any_input_loses_and_moves_no_wheel_and_replays` fails its timing
  bound in a debug build (a timing bound in a debug test is itself suspect: a deterministic count is the
  project's rule, AGENTS.md Measurement).
- 975 `compositor_state::replay::the_synthesized_logs_are_as_generated`: fixtures in crates/gui/tests/input_logs are
  version 2, the writer is version 3 since 10ac59a6 (and format 4 since REPLAY-TURN?) — regenerate through the
  generator the test names, never by hand.
- 979 a field replay's process-global clock (field/replay.rs:153-171 REPLAYING + ORIGINS statics) leaks into
  other tests in the same process: `clock::tests::the_wall_time_is_one_sample_per_frame_shared_by_the_cold_build`
  fails whenever a `field::replay::tests` test runs at the same time. Fix the leak at its owner (scope the
  replay clock to the replaying thread, or make the reader ignore a replay it is not part of), with a test that
  fails without it. Failure class 23 (replayed state on one thread) — check docs/failure-classes.md.
- 636, 827, and the known 828: `score.py --measure` REGRESS lines (docs/sort bindings 406→411; slice/command filter
  bindings 118→132, 115→129). Find whether each rise is real (a binding added per interaction → fix) or a stale
  baseline after an accepted change (→ the baseline moves only with the decision that caused it named; a
  REGRESS is never silenced without one).

Rules: AGENTS.md. One writer (you). Edit/Write only, no git writes, no /tmp, prefix cargo with
SHADCN_RS_AGENT=TREE-GREEN-2, filter every test run to the named tests (plain and GUI_COLD_CHECK=1), no full
suites; `score.py --measure` is allowed (it is the measure the issues are about) on a quiet machine.
For each issue: cause (commit/decision), fix, the test red→green or the measure line before→after.
Claim extra paths with `python3 .claude/guard/guard.py claim TREE-GREEN-2 <paths>` when you need them.
Append results per issue below, run `tools/check.sh <your paths>`, report and stop.

## Results (r1)

- **845 focus trim.** Cause: FRAME-SLOT 18ec413a rewrote the test's third tuple field from the log length
  (`changes.log.len()`) to `slot_changes.discarded()`, the dropped count. That inverted its `trimmed` test and made
  "epoch and log length repeat" compare dropped counts, which differ after any further trim. The engine is right:
  `FocusManager::settle` keys on `slot_changes.end()`, a count a trim never lowers. Fix (test only,
  interact.rs): read the log length as `end - discarded`. Red (`(131074, 232) != (131074, 100)`) → green, plain
  and cold. Broken variant: settle keyed on the log length (`end - discarded`) fails it ("focus outside the
  trapped layer is pulled back in").
- **979 field replay clock leak (class 23).** Cause: FIELD-REPLAY cf9f264b installed the replay's origins in
  process statics (`REPLAYING`, `ORIGINS`) so that a `gui::spawn` job would read the replay's seed and clock
  (class 23). Every other thread of the process read them too. Rule adopted (tokio's paused clock lives in
  the runtime handle a thread entered, and threads not in it read real time): a replay's origins are thread
  membership. `field/replay.rs` `MEMBER` (engine_local) is set on the replay UI thread. `Member::here()`/`enter()`
  carry it into `gui::spawn`'s job thread (port.rs). The statics and `OriginGuard` are gone.
  New test `field::replay::tests::a_replays_clock_reaches_only_its_own_threads`: red on HEAD ("another thread sees no
  replay", `Some(1)`) → green. Broken variant (no `enter()` in port.rs) fails its class-23 half ("a job the
  replay spawned reads the replay's clock and seed"). `clock::tests::the_wall_time_is_one_sample_per_frame_shared_by_the_cold_build`
  passes run together with `field::replay::tests` (all 9, plain and cold), and `gui --test field_replay`
  `worker_origin_matches_live_across_replay_processes` and `a_job_reading_the_real_clock_names_the_diverging_frame` pass.
- **975 stale input-log fixtures.** Cause: GUI-INPUT-EVENTS 10ac59a6 moved `InputLog::write` for event-only logs to
  `gui-input-log 3`. Fix: ran `write_synthesized_input_logs --ignored`. The diff is the magic line only, in all six
  files. `the_synthesized_logs_are_as_generated` passes, plain and cold.
- **941 restyle allocation overhead.** Cause: GUI-GLIDE d83fc89a (D244) made every commit read `reduced_motion`
  (app.rs:1475). The measuring Scenario's reactive trace records every read, and `take_trace` emptied `reads` with
  `mem::take` each frame, so the list grew 0→4→8 inside each frame's heap count. A dhat probe of the 256-row append
  showed the plain frame reading 4 signals (one growth) and the styled one 5 (`height` too, two growths). The 7th
  allocation was the inspector's own buffer, not restyle work. Bisect: reverting REBIND-PANIC b648bfd1's clearing
  changed nothing. Fix (reactive/trace.rs): the trace keeps its reads buffer, and a take copies the reads once, so
  the cost does not depend on how many signals the frame read. Writes still move out as before, so no frame's
  count rises. New test `reactive::trace::tests::a_taken_trace_costs_the_same_however_many_signals_were_read`:
  red (1 vs 3 allocations for 4 vs 9 reads) → green. RESTYLE-MEASURE overhead `[7,7,7]` → `[6,6,6]`. Plain
  frame 106 (unchanged), styled 113 → 112.
- **961 replay fault take p99: stopped, a budget decision, filed as issue 986 (performance-dx-lead).** Release
  and debug give the same number (22.53 ms and 22.55 ms), so this is not debug speed. A take is timed from
  the event's stamp (window.rs:876), and `run_faulted` stamps an event the harness sent late in the past
  (`send_at(event, stamp.min(now))`). The sender's sleep oversleeps on a loaded machine (canaries: 1 ms sleep
  p99 8 ms, max 53–86 ms), and late sends reach p99 22.3 ms. Probes showed fault injection at 1–40 µs and
  `look`/`send_at` never over 5 ms. In a faulted step the late sends fall by 4 ms per event (one oversleep,
  then catch-up). The engine side holds: hop p99 0.18–0.37 ms, 0 cases differ. The owner decides whether the
  take bound subtracts each input's send lateness, or whether the timing bounds are recorded and not
  asserted (D114). The test is unchanged.
- **636 docs/sort bindings 406→411 and the failed docs command.** Cause: `docs_measure` itself failed at
  measure.rs:96 (`shows(&s, "A")`). After SCROLL-SPACE 6c7ac438 (ADR-0048), `FrameNode::bounds` under a scroller
  is in content space, and the docs tests' `bounds_of` still read it as window coordinates, so
  `named_click("name")` missed the field. This is the class MSG-ANCHOR 72612c4c fixed for MessageScroller. Fix
  (shadcn/examples/docs/showcase_tests.rs): `bounds_of` reads `gui::testing::window_bounds`. The docs harness
  runs again: navigate 388 (=), steady 0, type 0, sort 378 (baseline 411, the 406 of 2026-12-05 included),
  filter 1098 (baseline 1197), dialog 27 (=). `dropdown_menu_selects_billing_then_escape_keeps_the_selection`,
  red on the same line, passes.
- **827 slice/command filter bindings 118→132, 115→129: a stale baseline after the accepted D283.** CMD-KEY
  3808a9dc (D283(2), architect/performance-dx-lead): "disabled is a per-row Computed read in place (opacity,
  accent, aria disabled …)". Before it, an enabled row's opacity and aria-disabled were static
  (`.when(item.disabled, …)`, `if item.disabled { d.disabled(true) }`). Now each row body has
  `.opacity(move || …disabled.get())` (shadcn command.rs:590) and `.disabled(move || disabled.get())` (primitives
  command.rs:956). The filter rebuilds 7 row bodies, which run 2 bindings more each: +14, the same at n=1000
  and n=10000 (window-bounded, not per list row). Variants: dropping the opacity binding gives 125/122
  (−7). Reading `disabled` untracked changes nothing (the Computed is not the counted work). The baseline
  moves only with D283 named: the owner appends `slice/command filter n=1000 bindings 132` and
  `n=10000 bindings 129` with note "D283 (CMD-KEY 3808a9dc): opacity and aria-disabled bound per rebuilt row".
  Not done here: measures.tsv is not this task's path.
- **827 the other failed harnesses.** Each tools/measures.txt command was run on its own on this tree. Five
  failed before the fixes: restyle (941), docs_measure (636), `shadcn --test data_measure`, `gui --test
  span_measure` and `gui --lib frame_slot_measure`. data_measure (data_measure.rs:92, typed `x` never
  reached the draft) is the same SCROLL-SPACE class as docs: it clicked the row input at its content-space
  bounds after `scroll_to_row(1)`. Fixed with `gui::testing::window_bounds`. It now passes: type 0/0/0, sort
  0/39/114. span_measure (hover makes 2 setups, expected 1) is filed as issue 987. frame_slot_measure (insert
  publications differ across 64/1024/4096 rows; insert walks of 66/1026/4098 visits) is filed as issue 988. It
  fails the same with the old `take_trace`. Judged by score.py's rules against measures.tsv, the only REGRESS
  left is slice/command filter (D283 above). The +20% WARN lines are filed as issue 989, engine_cost/append
  alloc now rising with n among them.
## Results (r2, review r1 T1–T4)

- **T1 (class 23).** New `port::app_thread(builder, Box<dyn FnOnce() + Send>)` starts every engine thread that
  runs app code and carries the starter's `Member`. Used by `gui::spawn` (port.rs), the list `Views` worker
  (list/view.rs `Inner::ask`, which was a bare `std::thread::spawn`; a refused start now puts the sender back
  for the next ask instead of panicking) and a window's UI thread (window.rs). The grep of every thread start in
  crates/gui/src found the rest run no app code: render, raster planner, input log and field writers, devtools,
  text settings, the layout pool (its jobs are engine code; app closures are `!Send`). The replay's own UI thread
  sets its membership explicitly. Test: `a_replays_clock_reaches_only_its_own_threads` now probes a Views worker
  too. Red before the helper (`(None, false, …) != (Some(1), true, 7)`) → green, plain and cold. Broken
  variant (helper without `enter()`) fails it.
- **T2 (ADR-0048).** `table_rows` (row y, cell x) and `recorded_chart_ticks_fit_in_the_viewport` (tick) read
  `gui::testing::window_bounds`, as `bounds_of` does since r1. All 26 `showcase_tests::` pass plain and cold,
  `data_table_windows_its_rows` and the chart test among them.
- **T3.** The outsider's seed is compared exactly with the process seed read on the test thread.
- **T4.** docs/failure-classes.md class 23: the converse (a replayed value reaches only the replay's threads),
  `port::app_thread` as the one start, and that an app's raw `std::thread` reads the process's own clock.
- Seen and filed: issue 997 (`field_replay` `a_log_cut_after_the_digest_keeps_the_last_present_time`: its
  hand-written format-3 fixture is rejected since REPLAY-TURN; `parked_handler_is_hung_in_turn` failed once
  under load, then passed alone and cold).
- Merge paths: crates/gui/src/interact.rs crates/gui/src/field/replay.rs crates/gui/src/port.rs
  crates/gui/src/list/view.rs crates/gui/src/window.rs crates/gui/src/reactive/trace.rs crates/gui/tests/input_logs
  crates/shadcn/examples/docs/showcase_tests.rs crates/shadcn/tests/data_measure.rs docs/failure-classes.md
  docs/m10/tree-green-2-handoff.md. `tools/check.sh` on them: PASS.

## Results (r3, review r2: issue 990)

- **Cause.** r1 moved the replay's clock and seed from process statics onto membership (`MEMBER` holds the
  replay's `Arc<Origins>`), but membership never ended. A `gui::spawn` job, or any thread `port::app_thread`
  started inside the replay, kept the `Arc` after `replay()` returned, so `origins()` still gave it the
  replay's frozen clock and seed (`clock::scripted() == true`).
- **Fix (replay.rs).** `Origins` carries `ended: AtomicBool`. `execute` takes an `Ended` guard right after it
  takes the serial lock (replay.rs:667), before the replay's thread starts. Its `Drop` stores `ended = true`
  (Release), so a return, an error and an unwind all end the replay. `origins()` (replay.rs:172) treats an
  ended replay as no replay (Acquire). A job still inside the replay reads the replay's clock and seed. A job
  released after the replay returned reads the process clock and the process seed.
- **Tests (kept), red then green, plain and cold.** `late_job_reads(setup_panics)` (replay.rs:1366) runs a
  replay with seed 7 whose app `gui::spawn`s a job held on a channel, then releases the job after `replay()`
  returns. `a_job_that_outlives_its_replay_reads_the_process_clock` was red at `(Some(2), true, 7)`.
  `a_job_that_outlives_a_replay_whose_setup_panicked_reads_the_process_clock` (the unwind path: setup panics
  after spawning) was red at `(Some(1), true, 7)`. Both now read `(None, false, process seed)`.
  `a_replays_clock_reaches_only_its_own_threads` still passes, so jobs inside the replay keep its clock.
- **`parked_handler_is_hung_in_turn` A/B.** The same binary was run with the ended check switched off by a
  temporary env switch (since removed), 6 runs each at load 7–10: off passed 4/6, on passed 5/6. It is a
  600 ms wall bound (field_replay.rs:468) that loses under load, not this change. Filed as issue 998 (999 was a
  duplicate filing and is closed).
- **Seen and filed.** Issue 1000: `interact::tests::a_compositor_delta_costs_its_container_not_the_frame` and
  `a_write_in_place_under_an_open_menu_costs_what_was_written` assert that the first `take_scroll` reads the
  whole frame. `ScrollIndex::refresh` now walks only `published_scrollers()` (FRAME-SLOT, SCROLL-SPACE). That
  is out of this task's diff.
- Merge paths are unchanged from r2.
