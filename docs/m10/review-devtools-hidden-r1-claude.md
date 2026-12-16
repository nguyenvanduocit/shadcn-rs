# DEVTOOLS-HIDDEN review r1 (Claude, read-only, 2026-12-16)

Scope: the uncommitted ADR-0056 change (render thread offscreen frames while devtools waits). Codex review: not run
(no Codex reviewer available to the engineer); pending.

IMPORTANT
1. MEDIUM. A screenshot can capture the frame before the one its act reported. When a grant is already owed as a
   `step` begins (a timed-out `OFFSCREEN_WAIT`, a visible grant outstanding when the window was hidden, the occluded
   probe's `grant_now`), the thread sleeps in `next()`, the UI's `Commit` arrives there and the drain also takes the
   `Capture`, which reads `compositor.shown` before `offscreen_frame` composes the commit. Fix: hold a capture that
   finds a commit taken in and not drawn until the offscreen frame is drawn. Status: fixed
   (`RenderThread::held_captures`, `release_captures`); test
   `a_capture_taken_in_with_an_undrawn_commit_reads_the_offscreen_frame_that_draws_it` fails without the hold
   (white, commit 1's frame) and passes with it (black, commit 2's).
2. MEDIUM. No re-aim after the commit wait (class 43): `offscreen_frame` keeps the epoch and present taken before
   the wait. Fix: re-aim when the timing was made afresh meanwhile, as `frame()` does. Status: fixed; no test that
   fails without it (the timeline stays forward either way, because `aim` floors at the timeline; what changes is
   only which grid the frame's present falls on). Open for the Codex round.

LOW (not fixed, reasons)
- No test of the occluded (`occluded_until`) path, the 1 s timeout, a slow commit or a device lost while hidden:
  the live macOS check covered a really occluded window; the rest are filed as follow-ups in the report.
- `settle_undrawn` settles a moving gesture at each offscreen grant: conservative (settling whole is what a hidden
  window did before) and logged, so a replay does the same.
- Captures handled inside the offscreen wait reply up to 1 s late: delay only; with finding 1 fixed a capture no
  longer arrives during that wait in the usual order.
- `overlaid` after two offscreen frames: safe, the owed present blits the whole canvas when shown.
