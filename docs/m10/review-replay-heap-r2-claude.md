# REPLAY-HEAP r2: Claude verify-only

**Verdict: PASS.** All four points hold, and I looked for nothing new.

## (1) N1: an early release is now loud — FIXED
- `RecordedFrames::resolve` (`compositor/replay.rs:1417–1427`) does three things:
  - A recorded number outside the window resolves to `Shown::Gone`.
  - A number inside the window whose frame was already released trips `debug_assert!(frame.shown.is_some(), "released replay frame {n} before its last read")` at line 1421.
  - In a release build, the same miss returns that message as an error instead of falling back to `s.shown()`.
- The old silent fallback is gone. `s.shown()` is used only when no frame was selected (`routed`, line 1433).
- The assertion can only fire on a real retention mistake. Frames with no reader enter the window with `shown: None`, but every reader marks its producing draw `KeepDraw`, so such a frame is never resolved.

## (2) One shared eviction rule — FIXED
- `enter_presentation` (`compositor/mod.rs:1350–1366`) is the only code that reads `KEPT` and `RETAIN`.
- The live `OnScreen` timeline calls it (`mod.rs:1564–1572`), and so does replay through `RecordedFrames::enter` (`replay.rs:1408–1415`).
- Replay has no copy of the window constant; a grep of `replay.rs` for `KEPT` and `RETAIN` finds none.
- Replay feeds it recorded frame numbers and recorded present times.

## (3) The r1 analysis still holds — YES
- **"Last reference" still comes from the log.** `lines()` (`replay.rs:1459–1512`) still tracks the latest `Seen` selection per event and runs the same backward pass. Readers are non-`Told` events routed to `Seen::Frame(n)` and `Hover(Some(n))`.
- **The new rewrite pass runs before the backward pass.** It turns a repeated `Drawn(n)` into `ResizeFallback` and a `Drawn` followed by `PresentPending` into `PendingDraw`. So a reader after a resize fallback marks the original `Drawn(n)` as `KeepDraw`. Replay then keeps the original frame, which matches what live shows when it blits the previous image.
- **Every runtime reader goes through the new lookup.** The diverted wheel (1664), the routed wheel (1676), pressed moves (1701), `Routed::Ui` (1751) and `Hover` (1900) all use `frames.routed` or `frames.resolve`. Same set as r1, all marked by the backward pass.
- **Release timing.** `last_read` runs at the end of the reader's line (1948–1949). Eviction drops older frames as each presentation is entered.
- **Heap stays flat.** Live bytes grew 8 B between draws 1,024 and 2,048 in all three scenarios (no readers, immediate hover, deferred input), plain and cold.
- **A frame live had evicted now resolves to `Gone`.** `field_replay_frames_match_live_dispatch_at_eviction` (`replay.rs:1319`) uses the live compositor's own `seen_at` and `resolve` as the referee: 0 clicks on frame 36, 1 on 37, 1 on 100, plain and cold.

## (4) Resize recorder fix — sound
- `ResizeFallback` (`replay.rs:1850–1854`) only advances motion to the recorded present time. It does not call `draw_observed` and does not enter the window, so the original presentation and its scroll position stay. Live does the same: the render thread ticks, then blits the previous image.
- The next real `Drawn` composes from that ticked motion state, as live does.
- Detecting a fallback by "same number as the previous draw" is safe: frame numbers only increase, so a repeat means no new composition.
- A pending-present marker rewrites only a draw line that is still a plain `Drawn`, so it applies only to its own draw attempt (1474–1490).
- `PendingDraw` goes to `draw_observed` as not presented and never enters the window, matching the earlier `unpresented` handling.
- `field_replay_frames_resize_fallback_keeps_the_original_scroll_position` (`replay.rs:2254`) passes plain and cold.

## Named tests, plain and `GUI_COLD_CHECK=1` (`SHADCN_RS_AGENT=REPLAY-HEAP`), all pass
- `field_replay_frames_match_live_dispatch_at_eviction`
- `field_replay_frames_resize_fallback_keeps_the_original_scroll_position`
- `field_replay_frames_have_flat_live_heap`
- `field_replay_frames_route_late_input_and_hover_after_restart`
- `generated_recorded_turns_keep_the_last_granted_frame_time`
- `a_recorded_live_run_replays_to_the_same_frames_and_handler_calls`

The 30-run flakiness loop was not rerun (handoff: 30/30 plain, 30/30 cold). No repro file this round.
