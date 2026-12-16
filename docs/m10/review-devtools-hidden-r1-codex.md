## IMPORTANT

1. **HIGH — A late act can succeed without entering the presentation timeline.** `crates/gui/src/compositor/thread.rs:1541–1563, 2193–2208`. A hidden click takes 1.2 seconds to build its UI commit. The offscreen wait expires and draws the previous frame. The next `step()` drains both `Commit` and `Inspect(false)`, because `Attached::drawn` already answered the client. Offscreen drawing is now disabled, leaving the new commit unapplied to the timeline. A subsequent pointer act can aim using stale geometry.

2. **HIGH — Offscreen drawing cancels the surface’s recovery probe.** `crates/gui/src/compositor/thread.rs:1486–1489, 1621–1629, 2286–2287`. A surface reports `Occluded` while `visible` remains true. Devtools draws an updated canvas offscreen, clearing both `dirty` and `retry`. When inspection ends and the one-second probe expires, `busy()` is false. If the surface becomes available without an expose event, the updated canvas remains unpresented indefinitely. This regresses the recovery behavior exercised by `an_occluded_window_draws_nothing_until_shown_or_a_slow_probe`.

3. **HIGH — Becoming visible can release a screenshot against the previous frame.** `crates/gui/src/compositor/thread.rs:1562–1564, 1895–1902, 2294–2301`. After a timed-out grant, the render thread drains `Commit(2)`, `Capture`, then `Visible(true)`. The capture is initially held correctly. Visibility disables offscreen mode, and `release_captures()` reads `compositor.shown` before `frame()` composes commit 2. The screenshot returns commit 1 alongside commit 2’s report.

## NITs

- `crates/gui/src/compositor/thread.rs:2193` — Check the absolute deadline inside the wait loop. A continuously populated channel can keep `recv_timeout(Duration::ZERO)` returning messages beyond the intended one-second bound.
- `crates/gui/tests/devtools_live.rs:129–132` — Assert actual screenshot content. A successful PNG write alone cannot detect stale pixels.

**Verification:** Read-only source review and in-memory reproduction of the three message-ordering scenarios. No Rust or live macOS tests were run. The project review skill was absent from this checkout.