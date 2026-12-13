# REPLAY-HEAP r1 review (Claude): PASS

Reviewer: Claude subagent a5c2b6abd8705471d. The orchestrator saved this report because the reviewer is read-only.

## What was run

The four contract tests pass plain and cold:
- `field_replay_frames_have_flat_live_heap`
- `field_replay_frames_route_late_input_and_hover_after_restart`
- `generated_recorded_turns_keep_the_last_granted_frame_time`
- `a_recorded_live_run_replays_to_the_same_frames_and_handler_calls`

Heap growth from draw 1,024 to draw 2,048 is 8 B in every mode, against a ceiling of 1,024 B:
- plain, with and without hover;
- cold, with and without hover.

## Hunt results

**"Last reference" is derived from the recorded log.**
- `lines()` (`compositor/replay.rs:1334`) records each event's frame selection from the most recent `Seen`, in playback's merged order.
- A backward pass marks `KeepDraw` and `LastRead(n)`.
- The readers counted are every event routed to `Seen::Frame(n)` that is not `Told`, plus `Hover(Some(n))`.

**Every runtime reader of the frame map is covered.**
- The readers are: the diverted wheel, the routed wheel with its blank check, pressed moves, `Routed::Ui` and `Hover` (`replay.rs:1533`, `:1545-1549`, `:1575`, `:1624`).
- `Told` never reads a frame (`input_log.rs:1790`).
- The release (`replay.rs:1807`) happens at the end of the reader's line.

**Inputs after the release.**
- A capture or drag delivers a stamp, not the frame.
- `send_shown` takes its own `Arc`.
- Hover converges on `s.shown()`.
- Focus and IME arrive as `Told`.
- A glide is compositor state.
- Seek is deferred by ADR-0040. A restart rebuilds the lines and the frames, and two plays give equal click times.

**Blank windows.** The blank flag travels with the retained frame.

**Broken variants are caught.** The heap test fails each of these:
- the r1 base, which grew 651,648 B;
- never removing frames (the hover=true case);
- keeping frames regardless of readers (the hover=false case).

The referee is the allocator's live byte count, which is independent of the replay code. Releasing on first read is caught by the routing test.

## NIT

**N1.** `shown_for` (`replay.rs:1466`) falls back to `s.shown()` on a miss. A future early release would therefore be silent. Add a debug assertion: a routed `Seen::Frame(n)` whose `Drawn(n)` came earlier must still be in `frames`.

## Failure classes probed

- 3: clear.
- 11: see N1.
- 13: fixed.
- 24: clear.
- 23 and 38: clear.

## Verdict: PASS
