# DEVTOOLS-HIDDEN: devtools answers on a hidden or covered window (research, 2026-12-16)

Lane: engine (render-thread presentation contract, ADR-0015 and ADR-0033). Requested by the owner through cove
dogfooding ("fix devtools, it must not require focusing the app"). Decision: D481. ADR: 0056.

## 1. Goal, invariant, workload

**User-visible goal.** An agent drives a live app over its devtools socket (`click`, `type`, `press`,
`screenshot`, …) while the app's window is covered by another app's window or otherwise not frontmost. On the
owner's Mac every app window is full screen, so "not frontmost" is "fully covered", which macOS reports as
`WindowEvent::Occluded(true)` (window.rs, `WindowEvent::Occluded` arm).

**Why it failed (code at bf9beded).**
- An act's answer waits for the next UI frame (`Attached::drawn`, called after `draw_frame` in
  `app.rs` `frame_with_access`), and a screenshot reads the frame the compositor last composed
  (`Compositor::capture` reads `self.shown`, which only `compose` writes, `compositor/mod.rs`).
- The UI only asks for a frame (`ToRender::NeedsFrame`). The render thread grants one only while visible
  (`step`: `&& self.visible`), and sleeps while hidden (`asleep` includes `!self.visible`). A hidden window thus
  got no grant, built no frame, and composed nothing. Every act and screenshot timed out after
  `ANSWER_WITHIN` (10 s) with "taken and run … but no frame came". Reproduced in
  `crates/gui/tests/devtools_live.rs` (the hidden block failed with that answer before the change).
- ADR-0015 ("A surface that says the window cannot be shown … Nothing more is tried … That try is no frame") and
  ADR-0033 ("No frame, no tick … while no frame is drawn (no device, hidden, occluded)") made this a standing
  decision, hence a new ADR (0056).

**Invariant (owner: render thread, `compositor/thread.rs`).** While a devtools request waits for a frame and the
window is hidden or occluded, each frame the UI asks for is granted, composed and drawn into the canvas, and
enters the presentation timeline as a frame on screen from its target vblank, with nothing presented. With no
request waiting, a hidden window draws nothing, exactly as before. What the app is told of its window is
unchanged: its `visible` signal stays false.

**Workload.** One devtools request draws one to a few frames (an act: one; a scroll-into-view: one per retry,
at most `AGAIN` plus motion within `AGAIN_WAIT`). Offscreen frames are paced one display interval apart, so a
waiting request costs at most a visible window's frame rate, for at most `ANSWER_WITHIN`.

**Evidence that would change this.** A platform where drawing into the canvas needs the surface (it does not
in wgpu: the canvas is our own texture), or an agent workflow that needs a hidden window to animate without a
request (then a `record` on a hidden window would need frames of its own; not asked).

## 2. Peers

The peer checkout (`references/`) is not on this machine, so the citations below are to the upstream sources by
URL rather than `references/<repo>/<path>:lines`. They are the two closest peers for this exact contract (a
debugging protocol that captures or acts on a page that is not on screen).

- **Chromium DevTools, `Page.captureScreenshot`.** `content/browser/devtools/protocol/page_handler.cc`,
  `CaptureScreenshotImpl` (https://chromium.googlesource.com/chromium/src/+/HEAD/content/browser/devtools/protocol/page_handler.cc):
  "Tell page it needs to produce frames even if it doesn't want to (e.g. is not currently visible)",
  `wc->IncrementCapturerCount(gfx::Size(), /*stay_hidden=*/true, /*stay_awake=*/true, /*is_activity=*/false)`,
  the returned `ScopedClosureRunner` held in the `PendingScreenshotRequest`, so the count lasts exactly as long
  as the request.
- **Chromium `WebContents::IncrementCapturerCount`.** `content/public/browser/web_contents.h`
  (https://chromium.googlesource.com/chromium/src/+/HEAD/content/public/browser/web_contents.h): while the
  count is non-zero "renderers will be configured to produce compositor frames regardless of their
  'backgrounded' or on-screen occlusion state"; `stay_hidden` true keeps the page's visibility state hidden
  (the page is not told it is visible).
- **Electron `webContents.capturePage(rect, {stayHidden})`** (https://www.electronjs.org/docs/latest/api/web-contents):
  "The page is considered visible when its browser window is hidden and the capturer count is non-zero. If you
  would like the page to stay hidden, you should ensure that stayHidden is set to true."
- **Where they break.** The same page_handler.cc, behind `kCDPScreenshotNewSurface`: "When view is completely
  hidden, capturing a surface snapshot will stall because the surface is never presented", guarded by a CHECK.
  A screenshot that waits for a present on a hidden surface stalls: the frame must be produced and read without
  presenting. Electron's default (`stayHidden` false) tells the page it is visible while captured, which changes
  what the app does; the stay-hidden form is the one that does not.

**Rule adopted.** A capturer count held per waiting request (Chromium's scoped handle): while a request waits,
frames are produced regardless of occlusion; the app is not told it is visible (`stay_hidden`); the frame is
read from our own canvas, never by waiting for a present (the Chromium stall). **Gap filled by our design.**
Chromium keeps hit testing and input in the browser on the last surface; our devtools aims pointer acts by the
presentation timeline (D478), so the offscreen frame must enter that timeline, or pointer aim and "wait for a
presented frame" would read a frame other than the one the screenshot shows (the coordinator's constraint 2).

## 3. Design

- The UI tells the render thread when a devtools request starts or stops waiting for a frame
  (`ToRender::Inspect(bool)`, sent by the UI loop when `UiHandler::inspecting` changes; `Live` answers it from
  `Attached::waits_for_frame`: an act or screenshot waiting for its frame, or a command waiting for a frame that
  shows its node).
- The render thread draws offscreen while `inspecting && (!visible || occluded)` (`RenderThread::offscreen`):
  grants the main frame at once, waits for its commit up to `OFFSCREEN_WAIT` (1 s; no vblank to meet, and a frame
  drawn without the commit would answer with the frame before), composes it at the aimed vblank, draws it into
  the canvas with no blit, no overlay and no present (`GpuRenderer::render_offscreen`), and enters it into the
  timeline (`Compositor::did_present`). The window owes a present of the canvas (`stale`), so the first frame
  once shown presents it whole.
- The present ledger records the draw as `Outcome::Offscreen` (its record flagged `PresentRecord::OFFSCREEN`);
  the input log writes `drawn N T` then `offscreen N`, so a replay draws it as any frame that entered the
  timeline.
- The capture that a screenshot sends right after the UI's commit is taken after the offscreen frame is drawn.
  The offscreen wait stops as soon as the commit is taken in, so the capture is usually the next message; when the
  commit came while the thread slept (a grant left owed by a timed-out wait, or a grant made just before the
  window was hidden), both are drained together, so a capture that finds a commit taken in and not drawn is held
  until the offscreen frame is drawn (Claude review r1, finding 1).

## 4. Failure classes touched

- **37 (a latch that outlives its reason).** `inspecting` must clear once the request is answered or given up,
  and set again for the next one; a hidden window with no request must draw nothing. Tests: the live test checks
  that the hidden window's frame number stays put once answered; the render-thread test checks no grant and no
  frame after `Inspect(false)`.
- **43 (a time re-aimed that undercuts one recorded).** The offscreen present time comes from `aim`, floored at
  the timeline's last frame and the reserved vblank, and is reserved after drawing; the timeline's
  forward-only debug assertion runs in the tests.
- **3 (a late answer).** A request its client gave up still drains from `waiting` at the next frame (unchanged
  `Attached::drawn` rule), so `inspecting` clears.
- **12 (cold work touching live work).** The offscreen frame is the live frame (one compose, one timeline), not a
  second path, so nothing diverges (also class 26: no second path to the shown frame).
