# ADR-0049: Live resize presents the frame laid out at the window size

Status: proposed 2026-12-09 (architect, task RESIZE-SYNC, scope D284, issue 782). Decided in D285 (architecture)
and D286 (dependency). Implementation and verification in progress. A perf-DX consult is pending on the
two hot-path additions in §9. Amends
ADR-0015: its "As built" resize rule, which presents the last frame padded at once, becomes the hold of §2. Its
"upstream work" item on `presentsWithTransaction` is closed by §4. ADR-0029 gains macOS sites 16–18 (§7). Research:
[research-2026-12-09-resize-sync](../research-2026-12-09-resize-sync.md).

The render thread owns the surface and its slot reference. It declines the slot before its renderer is
dropped or the device is rebuilt, so a handed texture leaves the slot before wgpu can destroy or reconfigure
the surface. On Metal surface loss, the render thread declines and asks the platform thread to make the
replacement. winit 0.30.13 exposes the AppKit window handle only on main. The platform pins the new layers
before returning the surface to render for installation, and `SurfaceRemade` covers re-pinning after recovery.

## 1. Context

During a live resize on macOS, the window's content stretches and then snaps back, again and again. The OS does
this, not our drawing. wgpu's `CAMetalLayer` keeps `kCAGravityResize`. AppKit resizes the layer inside its resize
transaction. Until the render thread presents a drawable of the new size, Core Animation scales the old one to fit.
Today's rule (ADR-0015 "As built") presents the last canvas padded into the new-size surface at once. That frame
is not laid out at the window size, and on macOS it arrives after AppKit's transaction, so it is scaled anyway.

**Goal (D284).** On macOS, Windows, Wayland and X11, every frame the OS composites during a resize is laid out at
the exact size it is composited with. No frame is ever stretched. A late frame shows at its own size, pinned to the
top-left. This holds at display rate for a million-row list and a million-point chart, and a machine checks it.

**Invariant and owner.** *A presented frame's texture size equals the window size it is composited at, and its
pixels are the layout at that size. The only exception is a fallback frame after the bound, which shows the last
canvas 1:1 at the top-left.* The render thread owns which frames present (§2). The platform thread owns joining the
OS's resize (§4, §5). gui-display owns the OS state that makes late content pin instead of scale (§3).

## 2. Decision: the hold (every platform)

- On a change of size or scale, the render thread configures the surface at once. Vulkan on X11 and Win32 requires
  a swapchain the window's size. The render thread then enters a **hold episode**, unless one is already running.
- During the hold, the render thread presents only a frame drawn from an applied commit whose `Commit::size` and
  `Commit::scale` equal the configured size and the told scale. Commits laid out at other sizes are still applied
  in sequence (ADR-0015 rule 2). Their frames are never presented: no acquire, no present. A frame laid out at a
  size that a later resize superseded is discarded. **The latest size wins.**
- A resize is news. If no token is owed, the render thread grants a main frame at once (ADR-0015 rule 4). If one is
  owed, which means the UI is laying out an older size, it grants the next token the moment that commit lands. So
  at most two UI frames stand between a resize and its frame.
- **Bound.** `B = clamp(2 × refresh interval, 8 ms, 34 ms)`. The refresh interval is the one the render thread
  holds (`timing.vsync.interval()`). On the main thread, it is `interval_of(window)`. An unknown interval counts as
  60 Hz. B is measured from the episode's start, the first resize since the last exact present. A later resize
  does not reset it, so a continuous drag over a slow UI cannot starve presentation. Two intervals are one UI
  frame already in flight plus one at the new size, each within its one-interval budget. Past that, the app is
  over budget, and pinned content is the right answer.
- **At the bound,** the render thread presents the **fallback**: the last canvas at its own size, at the top-left,
  and the rest in the root's background (the blit pass that exists today). This is never scaled, and never a scene
  drawn at one scale into another. Fallback frames then present as usual (compositor animation and scroll go on)
  until a matching commit lands, which ends the episode.
- Wakes a hold postpones are kept (class 30). An `Expose`, a Wayland frame callback, an owed `retry` and a wheel all
  survive the hold and are served by the first present after it.

## 3. Decision: late content pins and does not scale (per OS)

- **macOS.** `gui_display::pin_layers(window)` finds the `NSWindow` by winit's id, as the scroll tap does. It takes
  `contentView().layer()`, and every `CAMetalLayer` among that layer and its sublayers. For each one, it sets
  `contentsGravity` to `kCAGravityBottomLeft` when `contentsAreFlipped`, else `kCAGravityTopLeft`. It sets actions
  `{contentsScale, bounds, position, contents, contentsGravity} → NSNull`, with the call inside a `CATransaction`
  with actions disabled. It never touches `delegate`. The call is main-thread only and idempotent. It runs:
  1. after `GpuRenderer::for_window` (`window.rs:2052`);
  2. on every `Resized` and `ScaleFactorChanged`, before the sync request, which also covers any layer made since;
  3. on `UserEvent::SurfaceRemade`, which the render thread sends after `Window::remake` (`gpu/mod.rs:428`) or a
     device rebuild.
- **Windows.** The wgpu instance sets `Dx12BackendOptions.presentation_system = DxgiFromVisual`. A composition swap
  chain is shown at its buffer size from the visual's origin, never scaled to the window. On Windows, window
  surfaces prefer DX12. Vulkan there is reached only through `WGPU_BACKEND` and is outside this guarantee. wgpu
  forces `DXGI_SCALING_STRETCH` on HWND swap chains, so the HWND kind is not used.
- **Wayland.** The buffer is the window, and the compositor shows a buffer 1:1. The hold of §2 keeps every buffer
  we commit at the configured size, which is also the viewport destination under fractional scaling, so nothing
  is ever scaled.
- **X11.** X never scales a window's content. gui-display sets `bit_gravity = NorthWest` on the window through the
  XCB connection it already adopts (safe x11rb), so old pixels stay at the top-left until our frame lands.

## 4. Decision: macOS joins AppKit's resize transaction

One slot per window, `compositor::resize::Sync`: a `Mutex<State>` and a `Condvar`. State is one of:

- `Idle`;
- `Waiting(n)`;
- `Ready(n, SurfaceTexture, Queue)`;
- `Declined(n)`.

**Main thread**, on `Resized` or `ScaleFactorChanged` whose (physical size, scale) differs from the last one told,
while the window is visible:

1. Pin the layers (§3).
2. `n += 1`; lock, set `Waiting(n)`, unlock.
3. `gui_display::present_with_transaction(window, true)` on the window's metal layers.
4. Send the size and `n` in the same message to the render thread, so order with input holds. `n` is never logged:
   a replay has no platform thread waiting.
5. Wait on the condvar until the state is `Ready(n)` or `Declined(n)`, or until `now + C ≥ sent + B`.
6. Under the lock:
   - `Ready`, taken before the wait cutoff and while `now + E + C ≤ sent + B`: present the texture (`queue.present`) **while holding the lock**,
     inside AppKit's transaction. wgpu-hal commits, waits until scheduled and calls `drawable.present()` on this
     thread.
   - `Ready` taken later than that (D6): not presented in this transaction. It is resolved under the lock as D6
     builds it, so no texture is orphaned.
   - `Declined` or a timeout: nothing to present.
   - Set `Idle` in every case.
7. `present_with_transaction(window, false)`.

**What B bounds (D6, D301).** B bounds the main thread's wait plus E for an admitted present plus C, the maximum of the last 16 cleanup samples (seeded at 100 µs), measured from the wait cutoff on a timeout so they include the condvar wake delay.
wgpu-hal's transaction present calls `waitUntilScheduled`, which has no timeout
(`wgpu-hal-30.0.2/src/metal/mod.rs:820-823`; Zed's present is just as unbounded). So no code of ours can cap the
present itself.

- **The estimate.** E is the maximum of the last 16 measured Metal presents on this window, and 4 ms before any
  present has been measured.
- **The guarantee.** The wait, present and cleanup fit B when the actual present and cleanup fit E and C.
- **The overrun.** A present or cleanup slower than its estimate can push a handler past B. Each sample
  enters its window of 16 for the next handler.
- **Measured (live, round 3).** At load about 5, the longest handler was 9.4 ms (wait 4.8, present 4.5) against
  B = 33.3 ms, with zero D6 declines. At load about 13, the present peaked at 12.9 ms.

**Render thread:**

- When the matching commit is drawn, the render thread acquires the drawable. Main set the flag before sending, so
  the acquire comes after it. It blits and submits. Then it locks:
  - if the state is `Waiting(latest n)`, it sets `Ready` and notifies;
  - otherwise it presents the texture itself.
- A texture acquired during or across a native resize handler is presented from render inside an explicit
  `CATransaction`. Acquire samples the handler bit and generation on both sides of the Metal call.
- Before it configures or acquires, it checks the slot's atomic generation and drawable bit. The bit stays set
  until main presents or discards the texture, preventing `PreviousOutputExists` and `AlreadyAcquired`.
- It answers `Declined(n)` at once in these cases:
  - the window is occluded;
  - there is no window;
  - the device is lost and not yet remade;
  - its `Drop` runs.

**Why this cannot deadlock.**

- The main thread waits only on the condvar, up to the deadline minus C. Its only lock is the slot, which it holds for a
  present. That present waits for the GPU to schedule, never for our threads.
- The render thread never waits on the main thread. It takes the slot lock, which main holds only for the length of
  a present.
- The UI thread never waits on either.
- The only lock is the slot. No wgpu-core lock is held across the slot lock by either thread, because wgpu calls
  return before we lock.

**Why no texture is orphaned.**

- `Ready` is set only under the lock, and only from `Waiting`.
- Main leaves `Waiting` only under the lock, either by taking a `Ready` (then presenting it) or by going to `Idle`.
- The render side's `Window::drop` locks the slot. It drops any `Ready` texture before the surface, then sets
  `Declined`.

**Edge cases.**

- **Timeout.** Main returns. A later sync frame finds `Idle` or a newer `Waiting`. If it is laid out at the current
  size, the render thread presents it itself, inside the explicit transaction. Otherwise it discards it.
- **UI panic or hang.** No commit comes. Main times out at B, and the render thread presents the fallback at B.
- **Render panic.** `Drop` sets `Declined`, and main wakes early. The render thread is rebuilt (ADR-0015 rule 7).
  `SurfaceRemade` re-pins the layers.
- **Device loss or surface remake mid-wait.** The renderer answers `Declined`, recovers, re-pins on
  `SurfaceRemade`, and the hold continues to the matching commit or the bound.
- **Occlusion.** Main does not wait while it knows the window is hidden, and the render thread declines if it finds
  out first.
- **Scale change across displays.** The change is in the (size, scale) key, so a scale-only change syncs too.
- **Window close mid-wait.** This cannot happen: close is handled on the main thread after the handler returns.
  Close sets `Idle`.
- **Programmatic resize from inside a handler.** winit queues the event (`app_state.rs:306-318`), so it can run
  after AppKit's commit. Then the frame is exact but may land one commit late. Pinned content covers the gap, which
  is accepted.

## 5. Decision: the other platforms

- **Windows.** The same slot, without a texture. The render thread presents the matching frame itself, then sets
  `Ready(n)` with no texture. Main waits at most B inside `WM_SIZE`, where winit 0.30 emits `Resized` inside the
  modal loop, so DWM takes our present with the new window rect, as ferroui measured. This is not exact by
  protocol: HWND presentation has no transaction. A late frame stays 1:1 at the top-left (§3).
- **Wayland.** No main-thread wait. Because the buffer defines the window, the hold alone makes every committed
  buffer the layout at the configured size, or the fallback after B.
- **X11.** No main-thread wait, and the hold applies. Compositor sync (`_NET_WM_SYNC_REQUEST`) is a **documented
  limit** (D286): winit 0.30 drops the request, and winit-x11 0.31 acks it before drawing. Until that changes, a
  compositing window manager may show the window at its new size for up to B before our exact frame lands. The
  uncovered edge keeps old pixels at the top-left (bit gravity) and is never scaled. Revisit conditions are in
  §12.

## 6. Threading against ADR-0015

ADR-0015's platform thread "never runs component code, layout or GPU work". `queue.present` of a texture that is
already drawn is a present, not GPU work. It is the one wgpu call the main thread makes. The surface is made there
already (ADR-0015 "As built"). The main thread's wait is bounded and happens only during a resize. The render
thread still owns the device, the drawing and the retained state (invariant 6 holds for the UI thread).

## 7. Unsafe sites gui-display gains (ADR-0029)

All three are in `src/macos.rs`, and `tests/sites.rs` changes from 13 blocks to 16. Each has its own
`#[expect(unsafe_code)]` function and one operation:

| # | Function | Operation | SAFETY |
|---|---|---|---|
| 16 | `gravity_top_left` | read QuartzCore's extern static `kCAGravityTopLeft` | defined and initialized when the framework loads, never written (as site 1) |
| 17 | `gravity_bottom_left` | read `kCAGravityBottomLeft` | as site 16 |
| 18 | `sublayers_of` | `CALayer::sublayers()` | called on the main thread, the only thread AppKit and raw-window-metal change this layer tree on, behind a `MainThreadMarker`; the array returned is a retained snapshot walked at once, and each element is checked with `downcast::<CAMetalLayer>()` before use |

`setContentsGravity`, `setActions` (`NSNull: CAAction`), `setPresentsWithTransaction`, `contentsAreFlipped` and
`CATransaction` are safe in objc2-quartz-core 0.3. There is no `unsafe impl Send`: the layer never leaves the main
thread. The render thread uses only `CATransaction`'s class methods. Windows and Wayland add no site. X11 adds no
site, because `change_window_attributes` on the connection it already adopts is safe x11rb. The engineer appends
rows 16–18 to ADR-0029's site table, citing this ADR, as was done for sites 13–15.

## 8. Dependencies (D286)

- gui-display takes `objc2-quartz-core = "0.3"` directly on macOS, with features `CALayer`, `CAMetalLayer`,
  `CATransaction` and `objc2-core-foundation`. It is already in the graph through wgpu-hal and raw-window-metal.
  objc2-app-kit adds its `objc2-quartz-core` feature, for `NSView::layer`.
- winit stays on 0.30.13. wgpu stays on 30 (DX12 options only). Nothing new enters `deny.toml`.

## 9. Performance

- **Steady frames** gain an empty `CATransaction` begin/commit per macOS present (about a microsecond) and one
  uncontended mutex per present on macOS and Windows. **perf-DX consult required.**
- **A resize step** costs what it costs today: one UI layout at the new size and one draw. The list window lays out
  O(visible) rows. The chart's resident samples are not uploaded again (ADR-0018). Only its per-width M4
  parameters are, at O(columns + pages in view) bytes (§11, D305).
- **The main-thread wait** is at most B, during a resize only. A drag over an app within budget moves at display
  rate. A drag over an app that is always over budget moves at 1/B or faster (30 Hz at 60 Hz) and shows pinned
  content. That is accepted.

## 10. Alternatives

1. **The pin alone.** Never stretched, but every drag step shows a strip or clipping. It fails "exact".
2. **Render on the main thread during a resize (Zed, Xilem, ferroui).** The device, the retained chunks and the
   compositor state would have to be reachable from the main thread. That breaks ADR-0015's split for a path the
   render thread already does. Handing over one texture is cheaper.
3. **Set the flag on the render thread around its own acquire.** This needs the layer on the render thread, which
   means an `unsafe impl Send` site, and it writes layer properties off the main thread. Rejected for the
   main-thread setter plus an explicit transaction on every render-thread present.
4. **Present from the render thread with the flag.** The drawable joins the render thread's own transaction, not
   AppKit's. It is not synced, and it can be stranded.
5. **Wait without a bound (Zed).** A slow or panicking app freezes the window, which breaks the threat model.
6. **Wait without a transaction on macOS.** Close in time, but not atomic. This is used only where no transaction
   exists (Windows).
7. **X11:**
   - Upgrading to winit 0.31-beta gives no sync, because it acks before drawing, and accesskit_winit 0.34 is on
     0.30.
   - A vendored winit patch is a maintained fork of the event loop.
   - Stealing the ClientMessage from Xlib's queue races winit's reader, because the message comes before
     `ConfigureNotify`.
   - Chosen: a documented limit (D286).
8. **DXGI on Windows:**
   - `SCALING_NONE` on an HWND swap chain needs a patched wgpu-hal or `unsafe` creation of our own swap chain.
   - `DxgiFromVisual` is in wgpu and safe. Chosen.

## 11. Verification

**Headless (runs here, on a Metal headless device or lavapipe):**

- **The virtual surface becomes part of `gui::testing`.** `gpu::Virtual` moves from `cfg(test)` to
  `cfg(any(test, feature = "testing"))`. A `testing::VirtualWindow` runs the real UI and render threads with a
  **scripted platform thread**. That thread stands in for main: it changes the window size, runs §4's steps on the
  real slot, presents a handed texture, and then "commits the transaction".
- **Per present, the Virtual records:**
  - the texture's real size;
  - the window size in the Virtual's own OS model at present time;
  - the presenter (render or platform);
  - whether the render thread called it a fallback.

  **Per transaction commit, it records** the window size and what is shown.
- **Presented-size referee (class 11).** It judges from the Virtual's window model and the texture's real
  dimensions and pixels, never from `Commit::size`:
  - **A non-fallback frame:** texture size = window size at present and at the next composite. Its pixels equal a
    cold rebuild at that size in a fresh `Scenario`, within the sub-visible tolerance.
  - **A fallback frame:** the top-left region equals a cold render at the canvas's own size 1:1, and the rest is the
    background.
  - **Each composite:** what is shown matches the window, or is a declared fallback after B.

  Pixel comparison runs at small window sizes (≤ 400×300). The scale workloads check sizes only.
- **Broken variants it must catch** (a `testing` knob, each shown failing):
  - no hold (present the padded old layout at once);
  - a scaled blit;
  - no transaction (main does not wait and presents nothing);
  - the render thread presents the sync frame itself while main waits.
- **Seeded resize generator** (presentation area; `crates/gui/tests/resize_sync.rs`, extended by every later
  change to this contract). It generates:
  - drags that grow and shrink;
  - rapid single steps;
  - scale changes across displays;
  - a resize during a compositor animation and a fling;
  - a UI that overruns B by 5× (a scripted delay);
  - a panic in app code mid-resize;
  - a render panic, device loss and a surface remake mid-wait;
  - occlusion mid-wait;
  - close after a timed-out wait.

  Every step is judged by the referee, and with `GUI_COLD_CHECK=1` it matches a cold rebuild. Fallback counts
  depend on timing (class 25): recorded, never gated.
- **Slot model test.** Every interleaving of the three transition points (deposit, timeout, drop) through `testing`
  step hooks: no orphaned texture, no configure while one is out, and the wait reserves C while
  admitting a ready present also reserves E.
- **`RESIZE-MEASURE`** (`crates/gui/tests/resize_measure.rs`, in `tools/measures.txt`). Over 64 resize steps on a
  million-row virtual list beside a million-point chart, it records per step:
  - `setups`, `unmounts` and `bindings`, which stay flat (gated);
  - **list rows (D305, issue 826):** the list window's own count of rows laid out in the step, at most its visible
    rows plus its overscan at the step's size (gated). This is counted by the list window, never derived from the
    frame's placed-node total.
  - **placed nodes (D305, issue 826):** `FrameReport.visits.placed`, the total of every placed node (chart,
    containers, rows). It is recorded, not capped. It is gated on not depending on the list's length: the harness
    runs the same 64 steps at 1,000 and at 1,000,000 rows, and the per-step totals must be equal.
  - **chart uploads (D305, issue 825):**
    - Resident sample bytes uploaded: exactly 0 (gated).
    - Per-width M4 parameters (column boundaries, page runs, the params blocks; `chunk/kinds/m4.rs:395-425`
      through `M4State::update`) are allowed, because M4 decimates by pixel column and its column map is a
      function of the width.
    - Their bytes must be O(columns + pages in view), never O(samples), and are gated the same way: equal per-step
      bytes at 1,000,000 and 10,000,000 resident samples over the same view and widths.
    - They are recorded as `bytes`, under the usual +20 % WARN. (Measured: 2,056 bytes plain and 2,312 bytes cold
      at step 1.)
  - presents, exactly 1 per completed step on the scripted platform at budget;
  - main-thread waits.
- **Failure class 36** is added to `docs/failure-classes.md`: *a presented frame whose size differs from the size
  it is composited at.* Does every frame the OS composites carry pixels laid out for the window size at that
  composite, and does a late frame keep its own scale? Its first example is this bug.

**Live (needs a screen; run by hand on macOS, not in CI):** `crates/gui/examples/live_resize_check.rs` on a list
plus chart app.

- gui-display test support (safe) resizes the window programmatically with `setFrame:display:` through 40 sizes,
  and logs per `Resized`:
  - the layer's pixel size (bounds × `contentsScale`), read in the handler;
  - the size of the texture main presented in that handler, or none;
  - the `contentsGravity` of every metal layer.
- **PASS** when, on a quiet machine:
  - every size had an in-transaction frame of that size;
  - every layer reads top-left;
  - waits respect the deadline minus C, and handlers over B stay within §12's overrun rate.
- A manual drag of each edge is also checked against rune's protocol
  (`references/rune/crates/rune/examples/live_resize_check.rs`).
- Windows, Wayland and X11 live checks run the same example on those machines when available (§13).

## 12. Revisit when

- wgpu or winit exposes a thread-safe "present with the next transaction" or a display-link frame event: move the
  flag setting to the render thread, or drop the main-thread present.
- winit ships a deferred `_NET_WM_SYNC_REQUEST` ack (we contribute it upstream), or the project owns its X11
  backend: X11 syncs too.
- The live check shows handlers over B (a present above its estimate E, §4) in more than 1 % of sync resizes, or
  any overrun above B + 1 refresh interval, at budget workloads on a quiet machine (1-minute load below the CPU
  count). Then revisit the estimate (window, percentile, floor) or move the present off `waitUntilScheduled`.
- The live check shows a fallback rate above 5 % at budget workloads on a quiet machine, or the main-thread wait
  adds more than one interval to drag latency: revisit B or the pipeline.
- A Windows live check shows DirectComposition artifacts or DX12 regressions: revisit the backend choice.

## 13. Implementation order (one engineer, bigbang) and files

1. **Red first.** Add class 36 and the failure-class tests (1, 3, 11, 22, 30, 33, 36). Promote `Virtual` into
   `testing`, add the scripted platform thread and the referee. Show each broken variant failing. Also show the
   current tree failing: it presents a padded frame.
2. **gui-display.** Add `pin_layers`, `present_with_transaction`, `transaction` and the live test-support
   (geometry, `set_frame`). Add sites 16–18 with `tests/sites.rs` and ADR-0029's rows. Add a headless unit test on
   a windowless `CALayer` with a `CAMetalLayer` sublayer. Set X11 bit gravity.
3. **`compositor/resize.rs`.** The slot, `bound(interval)`, and the slot model test.
4. **`compositor/thread.rs`.** The hold episode, grant at once, discarding superseded frames, the fallback at B,
   declines, the explicit transaction around presents, and the slot lock before configure or acquire.
   **`gpu/mod.rs`:** `Window::drop` resolves the slot; the DX12 `DxgiFromVisual` instance option and the DX12
   preference on Windows.
5. **`window.rs`.** Pin on create, resize and `SurfaceRemade`; the macOS sync wait; the Windows wait; close sets
   `Idle`.
6. The generator, `RESIZE-MEASURE` with its `tools/measures.txt` line, and cold runs.
7. The live check. Run it by hand.
8. **Docs.** This ADR's status, ADR-0015's status line ("As built" resize rule amended by 0049),
   `docs/engineering.md`, and the README row.

**Claim:**

- `crates/gui/src/window.rs` (after REPLAY-DOCS releases it)
- `crates/gui/src/gpu/mod.rs` and `crates/gui/src/gpu/tests.rs` (after BACKDROP-ISO releases them)
- `crates/gui/src/compositor/thread.rs`, `crates/gui/src/compositor/mod.rs` and
  `crates/gui/src/compositor/resize.rs` (new)
- `crates/gui/src/testing.rs`
- `crates/gui/tests/resize_sync.rs`, `crates/gui/tests/resize_measure.rs` and
  `crates/gui/examples/live_resize_check.rs` (all new)
- `crates/gui/Cargo.toml`
- `crates/gui-display/src/macos.rs`, `src/lib.rs`, `src/x11.rs`, `Cargo.toml` and `tests/sites.rs`
- `Cargo.lock`
- `tools/measures.txt`
- `docs/failure-classes.md`
- `docs/adr/0015-…md` (status line), `docs/adr/0029-…md` (site table), this ADR, `docs/adr/README.md` and
  `docs/engineering.md`

`compositor/replay.rs` and `compositor/input_log.rs` are read-only unless a field-replay test that the hold touches
fails. A change there is filed with the engineering manager.

**Open risks.**

- A `CAMetalLayer` property set on main and read by an acquire on the render thread is relied on without an Apple
  guarantee. The live check must show it.
- Windows (DirectComposition strip colour, DX12 default), Wayland and X11 cannot be checked live on this machine.
- If any UI-to-main call is synchronous, every resize would time out. The engineer greps for one, and a test
  covers it.
- The hold may change which frames a field replay logs as presented (REPLAY-DOCS just closed divergence).
- X11 stays limited until winit changes.
