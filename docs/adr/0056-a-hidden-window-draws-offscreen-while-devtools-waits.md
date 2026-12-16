# ADR-0056: A hidden window draws offscreen while devtools waits for a frame

Status: accepted 2026-12-16 (owner's call, option A; D481). Supersedes the hidden-window rules of ADR-0015
("A surface that says the window cannot be shown … Nothing more is tried until the window is shown … That try is no
frame") and of ADR-0033 ("No frame, no tick": while no frame is drawn (no device, hidden, occluded)) for the one case
below; both stand everywhere else. Corrects ADR-0010's "Every action draws the next frame" for hidden windows.
Research: [devtools-hidden](../research-2026-12-16-devtools-hidden.md).

## 1. Context

An agent drives a live app over its devtools socket (ADR-0010). An act's answer waits for the next UI frame's
report, and a screenshot is that frame's pixels. A hidden window (minimised, or covered: macOS reports a fully
covered window as `Occluded(true)`) was granted no frame by the render thread (ADR-0015), so every act and
screenshot on a window that was not frontmost timed out after `ANSWER_WITHIN` (10 s). On the owner's machine every
app window is full screen, so any window that is not frontmost is hidden, and devtools only worked on the
frontmost app.

## 2. Decision

While a devtools request waits for a frame and the window is hidden or occluded, the render thread draws each frame
the UI asks for offscreen and counts it as presented:

1. **Who knows a request waits.** The UI thread: `Attached::waits_for_frame` (an act or screenshot waiting for its
   frame's report, or a command waiting for a frame that shows its node; a `record` is not one, it asks for no frame
   of its own). The UI loop tells the render thread when this changes (`ToRender::Inspect(bool)`, sent before the
   frame it asks for), as Chromium's DevTools holds a capturer count for exactly as long as a screenshot request is
   pending.
2. **What is drawn.** `RenderThread::offscreen` = (inspecting, or a commit taken in while drawing offscreen is not
   drawn yet) and (not visible or occluded). The UI answers a request on making its commit and then stops
   inspecting, so the two often come together: that commit is still drawn offscreen, or the next act would aim at
   the frame before (`applied_offscreen`). Then the main frame is
   granted at once, its commit waited for up to `OFFSCREEN_WAIT` (1 s: there is no vblank to meet, and a frame drawn
   without the commit would answer with the frame before), and the frame composed at the vblank `aim` gives (floored
   at the timeline and the reserved vblank) and drawn into the canvas alone: no window texture, no blit, no overlay,
   no present (`GpuRenderer::render_offscreen`). The window owes a present of the canvas from then on
   (`offscreen_unpresented`, which asks for a frame once no longer drawing offscreen, as `dirty` would have), so its first
   frame once shown, or the occluded window's slow probe, presents it whole. Offscreen frames come at most one
   display interval apart. A timing made afresh while the commit was waited for re-aims the frame, as a window's own
   frame does. A capture (a screenshot) that comes while a commit is taken in and not drawn yet waits until the
   frame drawing it is drawn: the offscreen frame, or, the window shown or the request over meanwhile, the window's
   own frame, so its pixels are that frame's.
3. **Counted as presented.** The frame enters the presentation timeline from its target vblank
   (`Compositor::did_present`). Pointer acts aim where the timeline shows a node (D478), commands that wait for a
   presented frame see it, input is stamped with it, and a screenshot captures it: everything devtools reads of the
   screen is the same frame. The app is not told its window is visible (its `visible` signal stays false), as
   Chromium's `stay_hidden` capture keeps the page hidden.
4. **Recorded.** The present ledger records `Outcome::Offscreen`, its `PresentRecord` flagged `OFFSCREEN` (128):
   shown from its target vblank as a `Same` draw is, with no photon behind it. The input log writes `drawn N T` then
   `offscreen N`; a replay draws it from its `drawn` line as any frame that entered the timeline.
5. **Unchanged.** A hidden window with no request waiting draws nothing, grants nothing and ticks nothing, exactly as
   ADR-0015 and ADR-0033 say. A visible window's frames, what it draws and how often, are untouched. The window is
   never raised, made visible, or kept from being occluded.

## 3. Alternatives

- **Offscreen frames that do not enter the timeline** (screenshot and report only). Smaller, but pointer acts would
  aim by the last frame really shown while the screenshot shows another, and scroll-into-view or wait commands
  would time out on a hidden window. Rejected by the owner.
- **Fail fast on a hidden window** ("hidden, no frame"). Keeps the ADRs, does not meet the goal.
- **Raise the window, or turn macOS occlusion off for the app.** Changes what the user sees and what the OS saves
  for every hidden app window; out of scope.
- **The UI draws its own frame while hidden** (its `OwnFrames` clock). Bypasses the render thread's grant, which the
  input log and replay order depend on (ADR-0033); the screenshot would still read a frame the compositor never
  composed.

## 4. Consequences

- A hidden window costs frames only while a request waits: at most a visible window's frame rate for at most
  `ANSWER_WITHIN`.
- Field data: an offscreen frame's inputs are recorded as shown at its target vblank, flagged `OFFSCREEN`. The
  detectors do not read the flag yet, so an act on a hidden window while field recording is on can feed input
  latency and jank detectors a frame nobody saw. Accepted: devtools and field recording together on a hidden window
  is a debugging session, not a user's. Revisit when a detector misfires on one.
- A device lost while hidden is made again while a request waits (it was never remade while hidden before).

## 5. Verification

- `compositor_state::thread::tests::a_hidden_window_draws_offscreen_only_while_devtools_waits` (virtual surface):
  hidden with no request, no grant and no frame; with one, the grant answered by the UI's commit is drawn offscreen,
  the timeline holds it, nothing is presented and the capture is that frame; answered, nothing more; shown, the
  canvas presented. Shown to catch two broken variants (offscreen never drawn; drawn without a request).
- `compositor_state::thread::tests::a_capture_taken_in_with_an_undrawn_commit_reads_the_offscreen_frame_that_draws_it`:
  a grant left owed, then the commit and a capture taken in together; the capture reads the offscreen frame that
  draws the commit (fails without the hold).
- Codex review r1, each failing before its fix: `a_commit_that_comes_with_the_request_end_is_drawn_offscreen` (the
  late commit and `Inspect(false)` together; the timeline held commit 1),
  `an_offscreen_frame_of_an_occluded_window_is_presented_by_the_probe` (visible, occluded; the probe presented
  nothing), `a_capture_held_when_the_window_is_shown_reads_the_frame_drawing_its_commit` (shown with a capture held;
  it read commit 1's white). `an_offscreen_frame_is_aimed_again_when_the_timing_is_made_afresh_meanwhile`: the mode
  changes during the wait; without the re-aim the frame is not reserved in the timing as it is now.
- `crates/gui/tests/devtools_live.rs` (a live offscreen window over the real socket): hidden, `click` answers with
  its frame's report, `screenshot` writes the frame, and with no request the frame number stays put. It failed before
  the change with "taken and run … but no frame came within 10 s".
- `crates/gui-pbt/tests/input_log.rs` generates the `offscreen N` line in its round trip.
- One live check on macOS (D290), run 2026-12-16: the `docs` example, launched as an app bundle with
  `GUI_DEVTOOLS=1` and fully covered by a Finder window (its `window visible` signal false), answered `click "Avatar"`
  with its frame's report in 90 ms and `screenshot` with the Avatar page, in the same ~1.1 s as when shown (the PNG
  encode of a debug build), the window left covered.

## 6. Revisit when

- An agent needs a hidden window to animate or `record` without a request (then `record` would hold the count too).
- A platform needs the surface to draw the canvas.
- A field detector misfires on an `OFFSCREEN` present.
