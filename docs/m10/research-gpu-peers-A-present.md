# Peer research A: the frame's way to the display on macOS (present, damage, power)

2026-12-11. Read-only research for GPU-PEER-BENCH. macOS first (D302). Peers: GPUI (zed `a68d67e`, 2026-11-20),
Chromium viz, Flutter Impeller, WebRender, wgpu (`references/wgpu` is master `c8265cc`; we build released 30.0.2,
cited from `~/.cargo/registry/.../wgpu-hal-30.0.2` where it differs).

**Not in `references/`:** Chromium's `ui/accelerated_widget_mac` (CALayer tree, `CARendererLayerTree`), its Mac
display-link source, Flutter's `shell/platform/darwin` (`FlutterMetalLayer`, `FlutterSurfaceManager`, vsync waiter)
and Firefox's `NativeLayerCA`. Claims about them below are marked *[not in refs]* and need a fetch before an ADR
cites them. This Mac is an M4 mini with one 1920×1080 external display (`system_profiler`), so ProMotion cannot
be measured here (same gap as ADR-0029:386).

---

## 1. Presentation: layer setup, drawable count, pacing, present

### Peers

**wgpu Metal surface (what we get).**
- `maximumDrawableCount = desired_maximum_frame_latency + 1`
  (`references/wgpu/wgpu-hal/src/metal/surface.rs:345`; 30.0.2 `surface.rs:331`).
- `displaySyncEnabled` is true for Fifo/AutoVsync (`surface.rs:267-271`, `:351-353`).
- `allowsNextDrawableTimeout = false` (`surface.rs:347-349`). Apple documents `false` as "wait indefinitely".
  ADR-0015:286 assumes a one-second timeout. The wgpu comment says "1-second hang"
  (`surface.rs:372-374`). Nobody has measured which one holds.
- `framebufferOnly` is true when the usage is only `COLOR_TARGET` (`surface.rs:262-266`, `:285`).
  `setOpaque` comes from the alpha mode (`surface.rs:276-279`).
- Acquire: in 30.0.2 an occluded window returns `Occluded` before `nextDrawable` (30.0.2
  `surface.rs:357-370`, wgpu#8309). Master returns `Occluded` only after the window has been visible once
  (`references/wgpu/wgpu-hal/src/metal/surface.rs:376-391`), because apps draw a first frame before the window
  shows.
- Present: one command buffer does `presentDrawable` + `commit`. With `presentsWithTransaction` it does
  `commit` + `waitUntilScheduled` + `drawable.present()` (`references/wgpu/wgpu-hal/src/metal/mod.rs:849-875`).
- `Queue::present_with_damage` exists on master only (`references/wgpu/wgpu/src/api/queue.rs:393-400`,
  `CHANGELOG.md:179`). It is implemented for Vulkan incremental present and EGL and is **ignored on Metal**
  (`wgpu-hal/src/metal/mod.rs:849-853` takes `_damage_rects`).

**GPUI (macOS).**
- Uses its own Metal renderer, not wgpu, on Apple. The layer is opaque "to support direct-to-display" and has
  **`maximumDrawableCount(3)`** (`references/zed/crates/gpui_apple/src/metal_renderer.rs:197-207`).
- Pacing: on macOS 14+ a `CAMetalDisplayLink` on the main run loop hands out each frame's drawable
  (`gpui_apple/src/display_link.rs:46-88`; `gpui_macos/src/window.rs:645-651`, `:877-903`, `:3541-3567`). Older
  systems use a shared immortal `CVDisplayLink` per display (`gpui_macos/src/display_link.rs:1-44`).
- It does not set `preferredFrameLatency`. Apple's default is 2 frames *[not in refs]*.
- Present happens on the main thread inside the link callback (`metal_renderer.rs:497-550`).
- `presentsWithTransaction` is on only during live resize (`gpui_macos/src/window.rs:3373-3384`, `:3494-3510`).
- **Measured latency** (our own frontiers note, `docs/research-2026-11-23-frontiers.md:74`, zed#66954, M1 Pro
  at 120 Hz, key to first changed pixel by ScreenCaptureKit): the `CVDisplayLink` path had a median of 27.0 ms
  and the `CAMetalDisplayLink` path 44.6 ms. Lowering `preferredFrameLatency` from 2 to 1 did not change it.
  So GPUI's current macOS 14+ default is about 1.5 frames slower than its old path.

**Chromium (viz, Mac).**
- The output device keeps **3 buffers** with **`max_pending_swaps = 2`**
  (`references/chromium/components/viz/service/display_embedder/skia_output_device_buffer_queue.cc:174`,
  `:190-192`, `:217-219`). Up to two frames can be queued ahead of the display.
- Begin frames are on demand: a source runs only while it has observers
  (`components/viz/common/frame_sinks/begin_frame_source.h:439`, `OnNeedsBeginFrames`). On iOS the
  `CADisplayLink` is created paused and is unpaused only while begin frames are needed
  (`external_begin_frame_source_ios.mm:90-119`). The Mac `CVDisplayLink` source is *[not in refs]*.

**Flutter Impeller (Metal).**
- Acquires with `[layer nextDrawable]` (`references/flutter/engine/src/flutter/impeller/renderer/backend/metal/surface_mtl.mm:36-48`).
- Present commits a "present waiter" command buffer. It waits for scheduling only with
  `presentsWithTransaction`, on the main thread or under capture (`surface_mtl.mm:262-300`).
- Drawable count and vsync are set in `shell/platform/darwin` *[not in refs]*.

### Ours
- Surface: `AutoVsync`, **`desired_maximum_frame_latency: 1`, so 2 drawables**, opaque when the surface allows it
  (`crates/gui/src/gpu/mod.rs:1083-1100`). Rationale: ADR-0016:109.
- The format is 8-bit unorm, never sRGB (`mod.rs:1074-1080`). The usage is `RENDER_ATTACHMENT` only, so
  `framebufferOnly` is true.
- Pacing:
  - The render thread acquires the drawable at the frame's start (`compositor/thread.rs:1905-1931`). A blocked
    acquire is the vblank sample (ADR-0015:111-113, :232-235).
  - It aims at the first reachable vblank (`thread.rs:2010-2022`), with a deadline of `present − margin`, where
    the margin is the worst draw of the last 32 frames + 1 ms, clamped to [3 ms, interval/2]
    (`thread.rs:1983-1990`).
  - Input that wakes a sleeping thread grants a main frame at once (`thread.rs:1520-1525`).
  - Phase comes from a `CVDisplayLink` on its own Core Video thread (`crates/gui-display/src/macos.rs:15-20`,
    `:563-618`), chosen over `CADisplayLink` and `CAMetalDisplayLink` in ADR-0029:76-84.
- Present: `queue.present` (`gpu/mod.rs:496-566`). During a live resize it runs inside a `CATransaction`
  (`compositor/resize.rs:18-24`, ADR-0049).
- **Measured:** input to *present* has a median of 9.4–10.7 ms at load 40–50 (ADR-0015:1174). Input to *photon*
  has never been measured. ADR-0015:1303 notes the machine was never idle.

### Where a peer is better, and the risk of adopting it
- **No peer is structurally lower-latency than us on this axis.** We run 2 drawables against 3 for GPUI and
  Chromium. Our present is off the main thread, while GPUI presents on main. Our deadline scheduling resembles
  cc's.
- GPUI's `CAMetalDisplayLink` gives a real target present time, but measured slower (zed#66954). Don't adopt.
- **The risk sits in our own choice of 2 drawables.** If a frame's GPU work runs past the vblank, the next
  acquire blocks a whole interval. Nothing is queued to absorb it, so a frame drops. Chromium and GPUI pay 1
  frame of latency for that cushion.
- **ProMotion.** GPUI keeps presenting for 1 s after input above 60 Hz "to prevent display underclocking"
  (`references/zed/crates/gpui/src/window.rs:1330-1427`, `:1964-1973`, `:2058-2061`). We present only on
  damage (ADR-0016:110-121). On a VRR panel our first frame after a pause may therefore wait for an
  underclocked refresh. This can't be tested on this Mac.

### MEASURE (GPU-PEER-BENCH)
1. **Key-to-photon and click-to-photon.** Use the zed#66954 method: post a `CGEvent`, then find the first
   changed pixel with ScreenCaptureKit at display rate. Report median, p95 and max over 200 events, for an idle
   window and for a window with a running spinner. Run gui, GPUI `examples/input.rs`, and Chrome on a static
   page as the floor.
2. **Dropped frames under GPU load** (2 vs 3 drawables). In a scroll scene, raise GPU cost until frames drop.
   Record the presented-interval histogram and the count of intervals ≥ 2× nominal, for gui at
   `desired_maximum_frame_latency` 1 and 2. A head-to-head decides whether 1 still pays.
3. **Drawable acquire waits** (allowsNextDrawableTimeout=false). Record the longest `get_current_texture` over a
   session that does sleep/wake, display unplug, Mission Control and minimise/restore. The live check must pass
   if no acquire exceeds 1 s.

---

## 2. Damage and partial redraw

### Peers

**GPUI: no damage.**
- Every drawn frame re-renders the whole scene into a fresh drawable: `Window::present` →
  `platform_window.draw(&rendered_frame.scene)` (`references/zed/crates/gpui/src/window.rs:3974-3989`).
- It draws only when the window is dirty or forced; otherwise it presents again for animations and high-rate
  input (`window.rs:2057-2097`).
- Its saving is per frame, not per pixel: an idle window draws nothing.

**Chromium.**
- Damage is per buffer, so it works without copying. Each IOSurface buffer accumulates the damage of every
  frame since it was last drawn (`references/chromium/components/viz/service/display_embedder/buffer_queue.cc:44-77`).
- The renderer scissors the root pass to `root_damage ∪ frame_buffer_damage`
  (`components/viz/service/display/direct_renderer.cc:1064-1095`).
- It skips the root pass when the damage is empty (`direct_renderer.cc:421-440`). It skips draw-and-swap
  entirely when there is no damage (`display.cc:922-933`).
- **On Mac it delegates compositing.** `OverlayProcessorMac` first tries to turn *every* quad of the root pass
  into a CALayer (`overlay_processor_mac.cc:43-81`, `ca_layer_overlay.cc:664-744`). On success the root pass is
  not drawn at all (`damage_rect` emptied, `overlay_processor_mac.cc:62-71`), and Core Animation composites the
  tiles' IOSurfaces.
- The limits on delegation: 128 layers by default (1024 behind a flag), and no more than 30 render-pass quads,
  because those cost a blit in cc and again in CA (crbug 636884). Copy requests and video capture also fail it
  (`ca_layer_overlay.cc:70-98`, `:675-684`, `:711-736`). Otherwise Chromium falls back to one primary plane.

**Flutter Impeller.**
- Damage is the diff of the layer tree against the previous one, plus the buffer's `existing_damage` (buffer
  age) (`references/flutter/engine/src/flutter/flow/compositor_context.cc:13-43`;
  `shell/common/rasterizer.cc:824-852`).
- A partial repaint renders into a **retained resolve texture** and then **blits only the clip rect** into the
  drawable (`impeller/renderer/backend/metal/surface_mtl.mm:50-110`, `:126-172`, `:228-250`).
- It repaints partially only when the damage is at most 0.7 of the width or the height. A full repaint draws
  straight into the drawable with no blit (`flow/compositor_context.cc:198-224`).
- Buffer age on iOS comes from `FlutterMetalLayer`, which owns its IOSurfaces *[not in refs]*.

**WebRender.**
- Three modes (`references/webrender/gfx/wr/webrender/src/composite.rs:320-420`):
  - `Draw`: full present, or partial present with a 4-deep buffer-age tracker
    (`renderer/mod.rs:640-690`; used at `renderer/composite.rs:1470-1530`).
  - `Layer`: embedder swapchains.
  - `Native`: every picture-cache tile is an OS surface, created, invalidated and bound by tile
    (`composite.rs:1529-1650`).
- Tiles are 1024×512 (`tile_cache/mod.rs:79-83`). Native mode is described as "significantly more power
  efficient" (`composite.rs:342-345`). Firefox's macOS implementation (`NativeLayerCA`, one CALayer per tile) is
  *[not in refs]*.

### Ours
- Damage: the bounds of changed entries, old ∪ new, grown by effect reach. Rectangles are merged while the waste
  stays under 20 000 px², and into one past 8 (`crates/gui/src/gpu/damage.rs:1-18`).
- Only the damage is drawn into a **persistent canvas** with scissor and `LoadOp::Load`
  (`gpu/frame.rs:2031-2205`, `gpu/mod.rs:722-731`).
- A frame with no damage presents nothing (`frame.rs:2212-2216`) and submits nothing (ADR-0016:108).
- **Then the whole canvas is blitted to the drawable** with a full-screen triangle (`frame.rs:2318-2338`,
  `:3586-3596`). The blit pass's load op is `LoadOp::Load` whenever the canvas and surface sizes match
  (`frame.rs:2327` sets `clear` only when they differ; `:3544-3547` maps `None` to `Load`).
- So every present costs a full-surface canvas read, a full-surface drawable *load* that is then fully
  overwritten, and a full-surface store. ADR-0016:133 states the same cost: "a caret blink redraws a few hundred
  pixels plus one blit".
- Scroll: a scroll offset is a transform entry (ADR-0016:190). A compositor scroll damages the scroller's
  visible box and **redraws it from chunks**. No raster is reused across scroll frames (no picture cache). Only
  the canvas world (`gpu/world.rs:1-25`) has tiles.

### Where a peer is better, and why
1. **Per present, Flutter and Chromium copy or touch only the damage; we touch the whole window three times**
   (canvas read, drawable load, drawable store). At 1080p that is ~2.1 Mpx × 4 B × 3 ≈ 25 MB per present. At
   5K it is ~14.7 Mpx, ≈ 176 MB. For a caret blink, the blit outweighs the draw by about 10⁴×.
2. **The drawable `LoadOp::Load` is pure waste.** The blit writes every pixel inside its scissor, which is the
   whole surface when the sizes match. On a TBDR GPU (every Apple Silicon), `Load` reads each tile from memory
   before overwriting it; `Clear` does not. No peer loads a target it is about to overwrite: Impeller's root pass
   clears (`surface_mtl.mm:84-86`) and Chromium's full-damage frames clear.
3. **Chromium delegated compositing / WebRender Native** let the OS compositor move or reuse tiles. A scroll or
   a move of a promoted layer costs no GPU raster or blit at all. We redraw the scroller's box. GPUI redraws the
   whole window, so we are already ahead of GPUI here and behind Chromium and Firefox.

### Risk if adopted
- **Clear instead of Load on the blit:** none if the canvas covers the surface. When the surface is larger (a
  resize fallback), the pass already clears (`frame.rs:2327`).
- **Damage-only blit (Flutter's shape):**
  - It needs the drawable's age. `CAMetalLayer` does not expose it, and its drawable contents are not
    guaranteed. Flutter wrote its own layer for this *[not in refs]*.
  - In our stack that means an IOSurface pool and `CALayer.contents` in `gui-display` (new ADR-0029 sites), plus
    a wgpu texture made from a Metal texture (`create_texture_from_hal`, unsafe, so it must live in
    `gui-display`).
  - It also means we would own the drawables, which reopens ADR-0029's `CAMetalDisplayLink` option (:80-84) and
    the live-resize contract of ADR-0049.
  - Large, and only macOS gains: wgpu's `present_with_damage` is ignored on Metal.
- **Delegated compositing / CALayer per tile:**
  - It replaces ADR-0016's single canvas with a layer tree the OS composites. Hit testing, `Presented`
    snapshots, cold checks and the resize hold would all need to read a CA tree.
  - Chromium needs layer caps and a fallback (`ca_layer_overlay.cc:70-98`).
  - Highest gain for scroll and animation power, highest cost. Engine lane, needs an architect ADR.

### MEASURE
4. **Caret blink and hover** (1 small damage rect per present). Run in a maximized window on the 1080p display.
   Record:
   - GPU time per present (wgpu timestamp queries, already in `take_gpu_times`);
   - GPU power and GPU active residency (`sudo powermetrics --samplers gpu_power -i 1000`, 60 s);
   - in an Xcode/Metal capture of one frame: memory bytes read and written for the blit pass, Load vs Clear.

   Compare gui (Load), gui (Clear: a one-line local build, not committed), and GPUI (full redraw per blink).
   The gain is real if gui Clear < gui Load by more than the run-to-run spread.
5. **Blit share of a present.** Same scene, with the canvas pass disabled vs the blit disabled (local bench
   build). If the blit is ≥ 50 % of GPU time and GPU mW for small-damage scenes, a damage-only blit is worth its
   ADR.
6. **Scroll power.** Wheel-scroll a 1M-row list (and a text-heavy page) at a steady 60 Hz for 30 s. Record GPU
   ms/frame, GPU mW and CPU mW. Compare gui, GPUI `examples/list_example.rs` and Chrome scrolling an equivalent
   page (delegated CA). The Chrome–gui difference in GPU mW is the ceiling a CALayer-per-tile design could win.

---

## 3. Power: idle, GPU choice, waking the GPU

### Peers
- **GPUI.**
  - The `CAMetalDisplayLink` pauses after any update that neither drew, presented nor asked for another frame
    (`references/zed/crates/gpui_macos/src/display_link.rs:297-357`), so "an idle window acquires no drawables".
  - The link is detached when the window is not visible (`gpui_macos/src/window.rs:877-885`, `:920-934`).
  - Frames are throttled when inactive, in Low Power Mode or under thermal pressure
    (`gpui/src/window.rs:1373-1400`, `:1955-1995`).
  - Picks a non-removable low-power `MTLDevice` (`gpui_apple/src/metal_renderer.rs:228-244`).
- **Chromium.** Begin frames run only with observers (`begin_frame_source.h:439`). Nothing is drawn or swapped
  without damage (`display.cc:922-933`). The iOS display link is paused when unneeded
  (`external_begin_frame_source_ios.mm:90-119`).
- **wgpu.** Returns `Occluded` instead of blocking in `nextDrawable` (30.0.2 `surface.rs:357-370`).

### Ours
- **Idle wakes nothing:**
  - The render thread sleeps on its channel when not busy (`compositor/thread.rs:1478-1497`, `busy` at
    `:1555-1563`).
  - The `CVDisplayLink` is stopped once nobody has wanted ticks for `IDLE` = 500 ms
    (`gui-display/src/ticks.rs:13-17`, `:80-84`; stop at `macos.rs:577-584`).
  - Metal drops the unused drawable (`gpu/mod.rs:203-212`, `:1107`).
  - An occluded window is retried once a second or on an event (`thread.rs:452`, `:2168-2175`).
- **GPU:** `PowerPreference::LowPower` unless `WGPU_POWER_PREF` is set (`gpu/mod.rs:2385-2393`). This matches GPUI.
- **Throttling:** none for inactive, Low Power Mode or thermal state. GPUI has all three.
- **Present on change only:** no keep-alive presents (ADR-0016:110-121).

### Where a peer is better
- **GPUI pauses its link right after the first idle update; we keep the `CVDisplayLink` for 500 ms.** That is
  about 30 extra Core Video callbacks per burst at 60 Hz (60 at 120 Hz). Each sets a tick and maybe wakes the
  owner. This is likely negligible. Measure before changing.
- **GPUI throttles in Low Power Mode, under thermal pressure and when inactive (D: energy goal).** We have none
  of these. Any change needs a product decision on what a background window's animation may cost.

### MEASURE
7. **Idle.** After the last input, leave each app still for 60 s. Record wakeups/s per thread
   (`powermetrics --samplers tasks --show-process-wakeups`), CPU mW, GPU mW and GPU residency, for gui, GPUI and
   Chrome. Expect gui ≈ 0 wakeups after 0.5 s. Any periodic wake is a bug.
8. **Background animation.** Run a spinner while the window is inactive or occluded, then with Low Power Mode
   on. Record presents/s and GPU mW, gui vs GPUI.

---

## Gaps worth closing (ranked)

1. **Clear instead of Load on the drawable in the blit pass** (`frame.rs:2327`, `:3544-3547`).
   - *Gain:* removes one full-surface memory read per present on Apple TBDR, ~8 MB/present at 1080p and ~59 MB at
     5K. This matters most for small-damage presents (caret, hover, spinner), which are the common steady case.
   - *Cost:* a few lines plus a test that the blit pass clears when the canvas covers the surface.
   - *Evidence:* MEASURE 4: the blit-pass read bytes in a Metal capture and GPU mW, Load vs Clear.
2. **Measure input-to-photon on screen, idle and loaded** (MEASURE 1, 2). This is not a code gap but an evidence
   gap: our latency claims stop at the present (ADR-0015:1174), and the 2-drawable choice has never been weighed
   against frame drops.
   - *Gain:* settles 2 vs 3 drawables with data, and gives the Ambition's input-to-photon a number.
   - *Cost:* a ScreenCaptureKit harness (in `gui-display` or an external tool) and a quiet-machine session.
   - *Evidence:* the bench itself. It decides gaps 5 and 6.
3. **Damage-only copy to the display (Flutter/Chromium buffer age) via an owned IOSurface pool.**
   - *Gain:* a present costs the damage instead of the window. That is ~10⁴× fewer blit pixels for a caret, and
     less for WindowServer if CA honours partial updates (unknown).
   - *Cost:* large. New `gui-display` unsafe sites (IOSurface, `CALayer.contents`, a hal texture). The drawables
     become ours, which touches ADR-0016, ADR-0029 and ADR-0049. macOS only (wgpu's damage present is ignored on
     Metal).
   - *Evidence:* MEASURE 5 shows the blit as ≥ 50 % of GPU time and mW in small-damage scenes after gap 1 lands.
     It also needs a fetch of Flutter's `FlutterMetalLayer` / Chromium's `ca_renderer_layer_tree` for the
     contents-preservation rule. Park otherwise.
4. **Raster reuse for compositor scroll and animation (WebRender picture cache, Chromium delegated CA).**
   - *Gain:* scroll and fling at near-zero GPU raster. The power gain is bounded by Chrome vs gui in MEASURE 6.
   - *Cost:* very large. An engine-lane ADR superseding ADR-0016's single canvas. Chromium needs caps and a
     fallback (`ca_layer_overlay.cc:70-98`).
   - *Evidence:* MEASURE 6 shows gui's GPU mW during scroll clearly above Chrome's (> 20 %), and gui's GPU
     ms/frame threatening budget on text-heavy pages.
5. **Power policy: throttle in Low Power Mode, thermal pressure and inactive windows (GPUI).**
   - *Gain:* energy for background animation.
   - *Cost:* small in the render thread's `aim`, plus a product-manager ruling on behaviour.
   - *Evidence:* MEASURE 8.
6. **ProMotion keep-alive after high-rate input (GPUI's selective VRR).**
   - *Gain:* avoids latency spikes on an underclocked 120 Hz panel.
   - *Cost:* small. A power cost of up to 1 s of presents after input.
   - *Evidence:* MEASURE 1 on a ProMotion MacBook, which this machine lacks. Reopen when one is available.
7. **Acquire never blocks unbounded.** wgpu sets `allowsNextDrawableTimeout=false`, but ADR-0015:286 assumes a
   1 s timeout. Also, 30.0.2's occlusion check returns `Occluded` before first show, and we then wait up to
   `OCCLUDED_PROBE` = 1 s unless an event comes.
   - *Gain:* no render-thread stall; first pixel on launch not delayed.
   - *Cost:* a live check, and a fix only if it fails.
   - *Evidence:* MEASURE 3, plus launch-to-first-present time.

Not a gap: **`CAMetalDisplayLink`**. It measured ~17 ms slower than the `CVDisplayLink` path (zed#66954), and
ADR-0029:80-84 already parks it until we own the drawables. Revisit together with gap 3, because owning the
drawables is the precondition for both.
