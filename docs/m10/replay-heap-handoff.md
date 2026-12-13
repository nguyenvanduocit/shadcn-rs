# REPLAY-HEAP r1

Field replay now saves a numbered presentation only if a subsequent input or explicit hover can name it. A backward pass over the merged log marks the producing draw and the last consumer. Playback releases the presentation and its pre-commit blank-window flag together after that consumer runs. Input selection survives intervening draws and follows recorded line order even when producer timestamps arrive late. The live compositor retains its own timeline. Tests that compare every drawn frame with a live recording request a separate archive.

The isolated heap test samples allocator live bytes during the same playback, before teardown. With 2,048 draws on a static page, the original code grew by 651,648 B between draws 1,024 and 2,048 in both modes. With the fix, the same interval grew by 8 B plain and cold, against a 1,024 B ceiling. Giving every draw one explicit hover also produced 8 B growth in both modes. These measurements cover retained presentations during playback. The parsed log and the line plan are allocated before the first draw.

The routing fixture selects an empty frame before commit, advances through 98 more draws after the first committed presentation, and delivers old producer timestamps on later UI turns. It checks the exact click times after restarting from setup and independently names a third frame for hover. A variant releasing on the first read delivered a click in the empty-window prefix. The recorded-turn generator now selects an older draw across a newer one and checks callback times against the recorded turns.

All four filtered contract tests passed plain and with `GUI_COLD_CHECK=1` under `SHADCN_RS_AGENT=REPLAY-HEAP`. The live recorder comparison matched all 127 observed frames plain and all 121 cold, plus all nine handler calls in order in each run. The premature-release variant failed the late-input test in both modes. The scoped gate command is `SHADCN_RS_AGENT=REPLAY-HEAP tools/check.sh` followed by the five paths below in order.

## Merge paths

- `crates/gui/src/compositor/replay.rs`
- `crates/gui/src/field/replay.rs`
- `crates/gui/tests/field_replay.rs`
- `docs/research-2026-12-13-replay-heap.md`
- `docs/m10/replay-heap-handoff.md`

contract-tests: field_replay_frames_have_flat_live_heap, field_replay_frames_route_late_input_and_hover_after_restart, generated_recorded_turns_keep_the_last_granted_frame_time, a_recorded_live_run_replays_to_the_same_frames_and_handler_calls

## r2

The live timeline and replay now use `enter_presentation` for both count and presentation-time eviction. Replay keeps recorded frame numbers because its local compositor can have different numbers. Only successful, newly composed presentations advance the window. Each payload drops after its last reader or upon eviction, whichever comes first. A numbered input outside that window resolves to `Gone`. An in-window reader whose payload was released early trips a debug assertion and reports an error in release.

The reviewer's 100 presentations at 1 ms reproduced the mismatch plain and cold. Live dispatched zero clicks on frame 36 and r1 dispatched one. Replay now matches live dispatch at the boundary and at the current presentation: zero clicks on 36, one each on 37 and 100. The seeded restart fixture compares callback times with stamps resolved by the live compositor across irregular vblanks, failed submissions and repeated resize blits.

With references to all 2,048 draws deferred until after sampling, the r1 retained heap grew by 666,520 B between draws 1,024 and 2,048. The final growth was 8 B in each of three scenarios, plain and cold: no readers, immediate hover and deferred input. The fixed ceiling is 1,024 B.

The mixed live recorder comparison initially failed 1 of 30 plain runs and 12 of 30 cold runs. Plain run 22 recorded frame 51 at 607.905375 ms and again at 623.905375 ms during resize. Live kept its scroll offset at 761.59186 px. Replay replaced that frame with a new composition at 777.8966 px. The deterministic resize fixture reproduced 40 px instead of 0 px in both modes. Replay now ticks motion on a repeated number and preserves the original presentation, just as the render thread does when blitting the previous image. A pending-submission marker applies only to its draw attempt.

After the resize fix the filtered mixed recorder test passed 30/30 plain and 30/30 with `GUI_COLD_CHECK=1`. Replay matched all 3,616 observed frames plain, all 3,582 cold, and all 270 handler calls per mode in order. The other five contract tests also passed in both modes. The scoped gate uses `SHADCN_RS_AGENT=REPLAY-HEAP tools/check.sh` with the following paths.

### r2 merge paths

- `crates/gui/src/compositor/mod.rs`
- `crates/gui/src/compositor/replay.rs`
- `crates/gui/src/field/replay.rs`
- `crates/gui/tests/field_replay.rs`
- `docs/research-2026-12-13-replay-heap.md`
- `docs/m10/replay-heap-handoff.md`

contract-tests: field_replay_frames_match_live_dispatch_at_eviction, field_replay_frames_resize_fallback_keeps_the_original_scroll_position, field_replay_frames_have_flat_live_heap, field_replay_frames_route_late_input_and_hover_after_restart, generated_recorded_turns_keep_the_last_granted_frame_time, a_recorded_live_run_replays_to_the_same_frames_and_handler_calls
