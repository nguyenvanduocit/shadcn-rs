# REPLAY-HEAP round 1 Codex review

**FAIL. One IMPORTANT finding.** The heap regression passes. A late press that live dispatch drops can still run an application click handler during replay.

## IMPORTANT — replay turns an evicted presentation into a hittable frame

The live timeline keeps at most 64 presentations. When the producer timestamp precedes the retained window, `seen_at` returns the last evicted frame number. The live UI records that number, then calls `timeline.resolve` for dispatch. Resolution returns `Shown::Gone`, and `Pipeline::dispatch_shown` drops the positional press. The numbered log entry therefore does not establish that the UI hit-tested that frame. [Timeline lookup](../../crates/gui/src/compositor/mod.rs#L1361) · [Field recorder](../../crates/gui/src/field.rs#L1160) · [Window dispatch](../../crates/gui/src/window.rs#L938) · [Gone-input handling](../../crates/gui/src/app.rs#L788)

The backward pass treats the same number as grounds to keep its draw. Playback saves the original `Shown::Frame`, then passes it directly to UI dispatch. The button can receive a press and release that never reached it live. The old all-frames map also allowed this mismatch. The new late-input fixture now explicitly expects clicks on a committed frame after 98 intervening draws, so it cannot serve as the live referee for this case. The retention rule needs to preserve the live dispatch outcome as well as the number. [Last-read plan](../../crates/gui/src/compositor/replay.rs#L1351) · [Saved frame lookup](../../crates/gui/src/compositor/replay.rs#L1464) · [Dispatch](../../crates/gui/src/compositor/replay.rs#L1624) · [Late-input fixture](../../crates/gui/tests/field_replay.rs#L84)

**Repro run.** I composed and presented 100 frames at 1 ms intervals using the production compositor. Calling `seen_at(1_000_000)` after the hundredth presentation returned frame 36, and resolving it returned `Gone(36)`. I dispatched a move, down and up at (50, 50) through `Pipeline::input_shown` on a laid-out 100 × 100 button. The callback count was zero. The same inputs against the current presentation clicked once as a control. I then ran public field replay on the same button with the 100 numbered draws followed by these log lines:

```text
101 obs turn
1 obs seen 36
1 move 50 50
1 down
1 up
```

Replay returned `Clean` and clicked once. The equality assertion failed with actual 1 and expected 0 both plain and with `GUI_COLD_CHECK=1`. This was a deterministic comparison of production timeline resolution and dispatch against a constructed recording.

## Heap and other routing checks

- Across draws 1,024 to 2,048 the kept test measured **8 B** growth in both modes, with and without a hover after every draw. As an independent control, I deferred all 2,048 hover references until after the second sample. That kept every presentation live over the measured interval and produced **666,520 B** growth in both modes, well above the 1,024 B ceiling. The handoff separately records 651,648 B on the original retain-all implementation.
- The plan follows merged log order and sticky `Seen` selections through intervening draws. Each explicit hover supplies its own frame number. Every non-`Told` event is covered, including touch/capture, keys, IME and wheel input. A coalesced drag retains a stamp for the compositor timeline to resolve at delivery. Gesture latches and persistent hover state have their own owners. I found no premature removal from the numbered map on these paths.
- The blank-window regression produced no click in its prefix and repeated its expected callback sequence on restart. Recorded field replay starts from setup each time. Arbitrary entry into the middle of a log has no supported seek API. [Replay entry point](../../crates/gui/src/field/replay.rs#L630) · [ADR-0040](../adr/0040-field-reports-replay-into-tests.md#L206)
- The seeded turn, drag recovery, hover timer, and presented-focus/IME fixtures passed plain and cold. The mixed live recorder comparison failed on its first plain run. A fresh plain run matched 121/121 observed frames and nine handler calls, and the cold run matched 124/124 and nine. I did not establish the cause of the initial failure.

I removed both temporary repro files. All test runs were filtered and used `SHADCN_RS_AGENT=REPLAY-HEAP`.
