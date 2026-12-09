# REPLAY-TURN round 1

The first checkpoint stopped at the `app.rs` claim. FIELD-WIRE landed in `ef64df68`, the guard transferred the claim, and the live app integration passed verification. ADR-0050 is accepted and amends ADR-0040.

## Protocol

The UI samples elapsed time as it takes each logged input, forwarded wheel, told event, mail delivery or frame grant. The sample is pinned in `clock::Turn` even with telemetry off. The UI records `obs turn`, drains timers due by that sample, then handles the message. The producer stamp still drives compositor routing, wheel physics and drag resampling. The frame clock still comes from the grant's presentation time. Input, told, mail and grant records move with their work. The UI emits `seen` when the consumed input's presentation changes. A held drag sample writes its input record and only opens a turn if it also dispatches an earlier move or applies pulled scroll.

Field logs use format 4. Replay installs setup's sample before setup runs and advances elapsed time only at the subsequent `obs turn` lines. Timers run at the turn sample, with the preceding grant's frame time available until the new grant takes effect. Synthetic replay keeps its schedule. A recorded format-3 field log fails with `log format 3 predates UI turn samples; record it again`. Failure class 38 captures the late input and late grant cases.

`live` pins setup with `clock::Turn` and writes its turn before `Pipeline::made`. `Live::idle` uses one sample for the timer drain and hover. A timer or hover step writes the turn before its first callback, and the hover decision uses the same sample. Message timers and idle timers drain through the live pipeline's window context and collect its reactive writes. The timer dispatch hook is crate-private, so the public `WindowHandler` API is unchanged.

`field::sample`, `Line::Setup`, `hover_inline`, and `hover_as_logged` are gone. Live hover converges in idle, field replay consumes each logged hover decision, and synthetic rendering converges after its inline commit. The focused verification covers setup, input, mail, frame grants, idle timers and hover. Renderer recovery during a drag and callbacks invoked by shutdown were outside this verification.

## Evidence

The delayed-click test ran red plain and with `GUI_COLD_CHECK=1` before the fix. The plain run logged live second-click and timer samples of 280,740,625 ns and 323,734,458 ns. Replay used 93,023,750 ns and 133,023,750 ns and diverged at frame 3. The cold run also diverged at frame 3. The telemetry-off test read different elapsed values across the handler's sleep in both modes. The seeded test initially failed on the unknown format-4 header. Its two broken schedules substitute only the producer stamp for the late input or late grant turn. Each substitution must change the independently computed `(elapsed, frame)` trace.

At the first checkpoint, the delayed-click capture matched setup and both click times, but the cold run found a timer-only idle gap. The live timer read 358,639,417 ns. Replay drained it at the next grant turn and read 358,810,500 ns. With `Live::idle` logging the shared sample, the exact callback trace matched on all 12 plain runs and all 12 cold runs.

The counting fixture measures the telemetry-on UI loop's message and recording path with a prefilled channel and a nonallocating handler. It measured zero UI allocations in each of 120 steady, 120 hover and 120 drag frames after thread warm-up. The `ToUi` and `FromRender` baseline and measured sizes were both 264 bytes on macOS arm64. The live idle fixture compares the full capture over one steady second.

The focused integration run passed 12/12 in each mode. The focused serial unit run passed 8/8 in each mode, including all eight seeds and both broken schedules per seed, and the allocation probe still measured zero for each path. The older observer allocation equality test differed by one allocation in a parallel run and passed by itself and in both serial runs. The resize scoreboard returned 192 cases, zero regressions and zero failed commands.

The final scoped `tools/check.sh` exited 0, including workspace compilation, the API snapshot, generic-edge scan and strict GUI Clippy. The first attempt saw FIELD-WIRE-API's in-flight snapshot change. The separate strict Clippy run flagged that task's waker test (issue 857). Clippy passed in the final scoped run after the shared checkout was updated.

## Deadline audit

- `window.rs`: UI receive timeouts and fallback frame scheduling, input-hop and field shutdown deadlines, platform resize timestamps, transaction/present/cleanup spans, the live resize probe and `ResizeScript`.
- `compositor/thread.rs`: resize episode start and expiry, pacing waits, occlusion fallback, undrawn gesture settlement, and display acquire/retry timestamps.
- `compositor/resize.rs`: `Sync::publish` and `Sync::wait_with` compare real time to the common process-origin deadline.
- `app.rs`: frame assembly, HUD spans and `Pipeline::idle`'s compositor-motion endpoint check use `Instant`. Scenario steps use the scripted clock. `devtools::Attached::deadline`, the input observer's gesture duration and window-decoration click timing use the UI clock intentionally.

The seeded test follows the separation used by Burin (`references/burin/tests/clock_determinism.rs:65`) between advancing virtual time and observing timer execution. The live test uses an independent trace of what callbacks read, as Martensite does for captured and replayed state (`references/martensite/crates/martensite-devtools/tests/timemachine.rs:207`).

## Commands

Run each filtered test command plain and again with `GUI_COLD_CHECK=1`.

```sh
SHADCN_RS_AGENT=REPLAY-TURN cargo test -q -p gui --test field_replay --locked -- \
  delayed_click_replays_exact_callback_times input_turn_reads_one_time_with_telemetry_off \
  steady_idle_second_writes_no_field_lines recorded_format_three_requires_a_new_recording \
  setup_timer_keeps_its_delay_after_a_late_window_start presentation_hover_starts_its_timer_at_the_ui_turn \
  form_replay_waits_for_presented_focus_and_text timed_incident_uses_the_last_turn_before_its_position \
  digest_mismatch_names_the_frame_and_line digest_without_a_grant_names_the_missing_frame \
  absent_mail_names_the_address foreign_environment_is_context_for_divergence --exact
SHADCN_RS_AGENT=REPLAY-TURN cargo test -q -p gui --lib --locked -- \
  window::tests::recording_steady_hover_and_drag_turns_allocates_nothing \
  field::replay::tests::generated_recorded_turns_keep_the_last_granted_frame_time \
  window::tests::input_taken_on_the_fallback_path_is_in_the_log \
  window::tests::what_rides_with_input_is_taken_in_right_before_it \
  app::tests::live_setup_reads_one_elapsed_time_without_telemetry \
  app::tests::live_hover_converges_in_idle_without_telemetry \
  app::tests::announcement_burst_drains_without_a_frame_and_withdrawal_leaves_idle \
  app::tests::frame_and_input_observers_add_no_allocation_to_a_steady_frame \
  --exact --nocapture --test-threads=1
for replay_turn_mode in 0 1; do
  for replay_turn_run in {1..12}; do
    printf 'GUI_COLD_CHECK=%s run %s/12\n' "$replay_turn_mode" "$replay_turn_run"
    GUI_COLD_CHECK="$replay_turn_mode" SHADCN_RS_AGENT=REPLAY-TURN \
      cargo test -q -p gui --test field_replay --locked -- delayed_click_replays_exact_callback_times --exact || exit 1
  done
done
SHADCN_RS_AGENT=REPLAY-TURN python3 tools/score.py --measure --only resize_measure
SHADCN_RS_AGENT=REPLAY-TURN cargo clippy -q -p gui --all-targets --locked -- -D warnings
SHADCN_RS_AGENT=REPLAY-TURN cargo run -q --release --locked --manifest-path tools/edgescan/Cargo.toml
SHADCN_RS_AGENT=REPLAY-TURN tools/check.sh crates/gui/src/{app,clock,window,field}.rs \
  crates/gui/src/compositor/{mod,thread,input_log,replay,resize}.rs crates/gui/src/field/replay.rs \
  crates/gui/tests/field_replay.rs docs/failure-classes.md docs/adr/README.md \
  docs/adr/0040-field-reports-replay-into-tests.md docs/adr/0050-a-ui-turn-reads-one-logged-time.md \
  docs/m10/handoff-replay-turn.md
```

## Round 2

The round 1 reviews found UI work outside the pin in renderer recovery, final-sender cleanup and shutdown. A held move or nonempty scroll pull is now the same test for opening a turn in the drag and recovery paths. The renderer hands the route decision and its producer stamp to the UI on each transition. The UI writes the route decision after the turn line and before flushing held input. An empty transition still records the route change. Sending the transition even with an empty scroll/latch payload also gives live dispatch and replay the same boundary when a pointer move is held.

The final mailbox sender's notification follows its value notifications through the same queue. The consumer takes that notice at `obs mail-ended`, and it opens a turn if it can release the drain. Values held for owner revival keep the drain alive until the last held value is delivered. Recorded replay uses the log's end notice even if its sender disappears at a different time. The close turn's guard outlives the UI message loop and remains installed until the handler has been dropped. These are cleanup turns because dropping app captures and running unmount hooks can execute arbitrary app code.

Resize fixtures now inject a clock into the test build of the slot. They drive publication, the present reserve, timeout and cleanup through that one source. `Sync::new` still reads process-relative real elapsed time, and the expected wait results and surface ownership assertions are unchanged. Removed the unused grant branch of `field::begin_frame` and corrected the worker-origin referee to expect the recorded setup sample plus the wall epoch.

### Failure evidence

- The live-against-log drag referee failed plain on attempt 5 at 2,867,951,083 ns. It failed cold on attempt 0 at 146,361,875 ns. In each case a drag callback read a timestamp absent from `obs turn`. The independent generator now checks the positions and timestamps of a held move at each handoff. Removing either handoff's turn changes the trace.
- The last-sender fixture read 235,748,166 and 248,385,166 ns plain, and 32,762,250 and 57,620,625 ns cold. The unmount fixture read 69,263,000 and 82,290,375 ns plain, and 74,322,500 and 92,862,750 ns cold.
- `expired_ready_drawable_is_declined` and `ready_drawable_that_cannot_fit_is_deferred` failed in both baseline modes at the initial publish assertion. The other two deadline fixtures passed.
- The worker-origin fixture failed in both modes on the old zero-elapsed expectation. The replay already reported the correct seeded draw, first turn and wall time.

### Verification

The focused set passed in both modes: 17 integration tests and 16 unit tests, including all 20 from round 1. The live referee checked 16 recoveries per mode. Both seeded schedules ran eight seeds in each mode. The recorded mailbox test dropped its replay sender during setup and confirmed that cleanup ran at the later logged notice. Both direct and recorded quit exercised the unmount pin. All four deadline fixtures and the slot-transition permutations passed.

Three additional renderer ordering tests passed in both modes. Two exact transcripts now expect the empty diversion notice before the forwarded input or restore. The latch-dependent order assertions are still exact.

The allocation probe again measured zero allocations for each of 120 steady, hover and drag frames, plain and cold. `ToUi` and `FromRender` measure 280 bytes, 16 bytes over the 264-byte baseline and within D303's limit. The resize measure passed 192 cases with zero regressions and zero failed commands.

Devtools replay and field capture of arbitrary low-level `WindowHandler::idle` implementations are filed as issues 859 and 860 for POST-RELEASE. The low-level idle hook now has a pinned live clock. Its app behavior has no field log protocol.

Use the 20 round 1 filters and add the following filters to their respective test commands. Both groups ran with `--exact --test-threads=1 --nocapture`, once with `GUI_COLD_CHECK=0` and once with `GUI_COLD_CHECK=1`.

```text
field_replay:
  mailbox_sender_drop_reads_one_turn_time
  shutdown_unmount_reads_one_turn_time
  recovery_drag_callbacks_read_logged_turns
  replay_releases_mailbox_at_the_observed_end
  worker_origin_matches_live_across_replay_processes
gui --lib:
  field::replay::tests::generated_recovery_turns_flush_held_drag_moves
  window::tests::input_waits_for_the_uis_latch_on_its_way_back
  mailbox::tests::a_last_sender_rings_ended_and_is_let_go_of_once_all_was_delivered
  compositor_state::resize::tests::cleanup_reserve_learns_a_late_timeout_wake
  compositor_state::resize::tests::expired_ready_drawable_is_declined
  compositor_state::resize::tests::ready_drawable_that_cannot_fit_is_deferred
  compositor_state::resize::tests::timeout_leaves_room_for_handler_cleanup
  compositor_state::resize::tests::resize_sync_slot_transition_permutations
```

The round 2 scoped `tools/check.sh` command adds `crates/gui/src/mailbox.rs` to the round 1 scope. It passed, including workspace compilation and GUI all-target Clippy with warnings denied. The mailbox mode flag uses the fork-aware engine local registry (issue 861 resolved). The seeded recovery test passed again in both modes after the final Clippy cleanup. The resize measure uses the same `SHADCN_RS_AGENT=REPLAY-TURN python3 tools/score.py --measure --only resize_measure` command.

The supplemental recovery filters were `input_diverted_from_a_render_thread_that_panicked_keeps_its_order`, `a_latch_in_flight_when_diverted_again_goes_back_before_input_comes_through` and `a_latch_in_flight_goes_back_at_once_while_no_device_answers`, all under `compositor_state::thread::tests`. The plain run used the filtered `cargo test --lib` command, and the cold run used that built test binary from `tools/bin/target-dir` with the same exact filters.
