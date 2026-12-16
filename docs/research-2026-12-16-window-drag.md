# WINDOW-DRAG: an element moves the window (research and design, 2026-12-16)

Owner: architect (architecture, api-dx with performance-dx-lead). Lane: engine (dispatch plus the ADR-0029
boundary). Requested by cove. Decision row: see the end.

## 1. Goal, invariant, workload

**User-visible goal.** Under `TitleBar::Transparent` and `TitleBar::Unified`, the app decides where a press
moves the window. cove's sidebar title row moves it. Pane headers in the same strip get their own presses and
drags. The rest of the strip does nothing to the window.

**Invariant (owner: gui dispatch; the platform half is owned by gui `window.rs`, the AppKit half by
gui-display).** A primary press moves the window if and only if the press, hit by the one hit rule
(`compositor::under` / `clip::HitView::hit_place`) in the frame it is stamped with (`OnScreen::seen_at`), lands
on a box whose nearest flagged-or-interactive node on its chain is flagged `window_drag`. In that frame it must
not be below the top modal layer, and no layer that an outside press dismisses may be open. Every other press
reaches the UI unchanged and is routed in that same frame. The window-drag judgement and the routing of the press
come from one frame and one hit rule. No second geometry and no cached per-pointer answer.

**Workload.** A window drag starts with one press. The cost is one hit query against an index the producer
already built (`Presented::of` builds `hit_index`, `compositor/mod.rs:1253`), O(log N + k), on the main thread,
once per primary press. Nothing runs per frame except one more parent-first inherited field in the tables pass,
as `cursor` already is (`paint.rs:2635`). This path is not hot, so performance-dx-lead is informed rather than
consulted on a budget.

**Evidence that would change this decision.** The two probes in section 5.1 failing, or a macOS release where
AppKit stops calling `_opaqueRectForWindowMoveWhenInTitlebar`. The section 7 revisit list names the rest.

## 2. Peers (how they solve this exact contract, and where they break)

**GPUI / Zed** (closest peer: an app-drawn title bar, Rust, AppKit).
- API: `InteractiveElement::window_control_area(WindowControlArea::{Drag, Close, Max, Min})`
  (`references/gpui/crates/gpui/src/elements/div.rs:770-774, 1301-1306`). At paint the element's hitbox is pushed
  into `window_control_hitboxes` (`div.rs:2696-2701`, `gpui/src/window.rs:6303-6305`).
- Windows: `WM_NCHITTEST` calls `on_hit_test_window_control` synchronously and answers `HTCAPTION`,
  `HTMAXBUTTON`, ... (`gpui_platform_windows/src/events.rs:977-1000`; callback `gpui/src/window.rs:2594-2615`).
  **Bug class:** the callback checks `window.mouse_hit_test.ids`, the hit test of the *last mouse move*, and never
  the point in the message's `lparam`. A press right after a fast move is judged at a stale point. That is the
  race cove's per-pointer bool would have.
- macOS: `on_hit_test_window_control` is empty (`references/zed/crates/gpui_macos/src/window.rs:2139-2140`). Apps
  call `start_window_move()` from `on_mouse_down`, synchronously inside AppKit's `mouseDown:` dispatch.
  `performWindowDragWithEvent(NSApp.currentEvent)` (`zed .../gpui_macos/src/window.rs:2365-2376`; usage
  `gpui/examples/window_shadow.rs:85-93, 170-175`).
- Strip suppression went through two designs. The first, `is_movable`, is `setMovable:`
  (`zed .../window.rs:1242`). Its own doc says it **disables the Window-menu tiling items**
  (`zed/crates/gpui/src/platform.rs:2663-2666`). For app-drawn title bars it was replaced by
  `app_owns_titlebar_drag`, which overrides the private `_opaqueRectForWindowMoveWhenInTitlebar` to return the
  view's bounds. AppKit then neither drags from the title bar nor **delays title-bar clicks to tell single from
  double (first seen on macOS 27)**, and tiling stays enabled (`platform.rs:2668-2679`; `window.rs:694-698,
  3764-3781`). cove's proposal (isMovable = false) is the design Zed left.
- Double-click: `titlebar_double_click` reads `AppleActionOnDoubleClick` from NSGlobalDomain: None, Minimize,
  Maximize, or Fill. The default is zoom. Fill uses the private `_zoomFill:` (`zed .../window.rs:2298-2362`).

**winit** (what gui's platform thread already runs on).
- `drag_window` on macOS is `performWindowDragWithEvent(currentEvent)`
  (`references/winit/winit-appkit/src/window_delegate.rs:1677-1685`, an `expect` that panics with no event). The
  0.30 changelog fixes "crash when calling `drag_window()` without a left click present"
  (`winit/src/changelog/v0.30.md:105`). Contract: there is "no guarantee that this will work unless the left mouse
  button was pressed immediately before", and on macOS it "may prevent the button release event"
  (`winit-core/src/window.rs:1568-1580`). So the call must be synchronous with the press, and a release may never
  come.
- Windows: `ReleaseCapture` plus a posted `WM_NCLBUTTONDOWN(HTCAPTION)` on the main thread
  (`winit-win32/src/window.rs:252-280`), with a workaround for the 500 ms modal-loop pause
  (`winit-win32/src/event_loop.rs:1336-1345`). Bugs: a missing release after `drag_window`
  (`changelog/v0.28.md:52`) and calls from another thread (`v0.29.md:106`).

**Chromium / Blink** (`app-region: drag | no-drag`).
- Blink collects regions as ordered rects in absolute coordinates during the lifecycle
  (`references/chromium/third_party/blink/renderer/core/frame/local_frame_view.cc:2169-2201, 4959-4983`;
  `layout/layout_object.cc:5120-5140`) and ships the list to the browser, which hit-tests it locally.
- The bugs are named in its own tests. Regions went stale on a transform-only change
  (`frame/local_frame_view_test.cc:450` TransformChangeUpdatesRegions). A dirty bit never cleared, so every paint
  recomputed (`:418`). Scrolling updates regions synchronously (`:821`, and the slot-recalc hazard at
  `local_frame_view.cc:2175-2182`). Positioned layers keep tree order rather than paint order (`:696`).
- A region list knows nothing of occlusion or interactivity. A button inside a drag region is unclickable unless
  marked `no-drag`, and an overlay above a drag region still drags. Electron's long-standing complaints are both
  **class 26 (a second path to one judgement)**.
- The macOS side (`components/remote_cocoa`, `ui/views/cocoa`) is not vendored in `references/chromium`.
  Unverified, from upstream: the NSWindow subclass intercepts a left mouse down in `sendEvent:`, asks the host
  synchronously whether the point is draggable background, then calls `performWindowDragWithEvent:`. The content
  view also overrides `_opaqueRectForWindowMoveWhenInTitlebar`. Nothing here depends on this unverified reading;
  Zed's vendored code establishes the mechanism.

**Ours (prior art inside the repo).**
- `compositor::Hit::wheel` (`crates/gui/src/compositor/mod.rs:210-212`, resolved at paint in `paint.rs:2638-2650`)
  is a per-hit flag resolved once at paint. Another thread (the compositor) reads it synchronously to route a
  wheel without asking the UI. Window drag is the same shape.
- The platform thread already holds `OnScreen` and stamps every event with `seen_at` (`window.rs:2298-2302`).
  ADR-0015's "one reader of what was shown" (ADR-0015 lines 486-492) and the timeline the platform thread reads
  (lines 384-392) are the rule this design reuses.
- `decoration.rs` (origin) moves a Wayland client-drawn window from the UI thread through
  `WindowAction::Move` → `drag_window` (origin `window.rs:2446`). That works on Wayland because the press serial
  stays valid. On macOS it cannot work, because `currentEvent` is no longer the press. This is cove's observation
  too.

## 3. Mental models applied

- **Decide where the information is (single source of truth).** The frame the press is routed in and its hit
  index already live on the platform thread through `OnScreen`. Shipping a region set (Chromium) or a bool
  (cove) copies a judgement that already has an owner (class 26).
- **Time-of-check and time-of-use.** A per-pointer bool is checked at the last move and used at the press. GPUI's
  `mouse_hit_test.ids` shows the bug. Judge at the press point, in the press's stamped frame.
- **Make the illegal state unrepresentable.** The window-drag judgement and the press routing read the same
  `Seen`, so they cannot disagree. A press handed to the UI after a "drag" verdict, or the reverse, cannot be
  expressed.

## 4. Decision: mechanism

### 4.1 Rejected options

- **(a) isMovable = false plus a LeftMouseDown local monitor calling `performWindowDragWithEvent`** (cove).
  - It works; cove's PoC confirms it. But `isMovable = false` disables the Window-menu tiling items (Zed's
    documented reason for leaving it).
  - It is not known to remove the macOS 27 title-bar click delay.
  - The monitor duplicates what winit's own `mouseDown:` dispatch already gives synchronously: the window
    identity check, the traffic-light exclusion, and a stamp that would have to be handed to the later winit event
    to agree with routing.
  - Kept only as the fallback in section 4.3.
- **(b) A `mouseDownCanMoveWindow` override driven by a region map** (Electron's ControlRegionView lineage).
  - It needs a second geometry kept in step with the frame: class 26 and Blink's stale-region bugs.
  - With a full-size content view, newer AppKit drags the title-bar area through
    `_opaqueRectForWindowMoveWhenInTitlebar`, not through `mouseDownCanMoveWindow` alone. Rejected.
- **cove's per-pointer bool sent through `follow`.** It goes stale between the last move and a press, especially
  while the UI thread is busy building a frame (the GPUI bug above). Rejected.
- **A drag region set published to the platform.** It is a second geometry that must replicate clips, shapes,
  transforms, compositor scroll, modality and occlusion (class 26). Rejected in favour of the region the platform
  already has: the shown hit table.

### 4.2 Chosen: (c) judge on the platform thread, in its own press dispatch, against the stamped frame

1. **Paint resolves one field per hit.**
   - `compositor::Hit` gains `window: WindowPart`, an enum `{ App, Drag }`. It is an enum so Windows caption parts
     (`Min`, `Max`, `Close`) can join later without a new mechanism.
   - Paint resolves it parent-first, in the same pass and the same way as `cursor`:
     - a node that **handles presses** resolves to `App`;
     - otherwise a node with `window_drag` on resolves to `Drag`;
     - otherwise the node inherits from its parent.
   - Inheritance **stops at a layer root**. A popover anchored in the title row never drags.
   - "Handles presses" is one predicate, `Behaviour::handles_presses`, owned by gui interact. It is true for any of
     these: a click, press, pointer-down, double-click, context-menu or drag handler; a focus handle that a press
     focuses; a text field; selectable text; a link span (the whole box, conservatively); a user-scrollable scroll
     container.
   - Disabled controls still count, so enabling a button never changes whether the window moves under it.
   - Hover, enter, leave and wheel handlers do not count.
2. **The platform thread judges the press in `forward`.**
   - A primary press arrives through winit's `mouseDown:` dispatch, synchronously, with
     `NSApp.currentEvent` = that mouse down.
   - `forward` already computes `shown = presented.seen_at(at)`. Before routing to the UI it calls
     `compositor::window_part_at(&frame, point)`, a pure read of the stamped `Arc<Presented>`. The function returns
     `Drag` only if all of these hold:
     - the hit's `window` is `Drag`;
     - the hit is not `below_modal`;
     - the frame shows no layer that an outside press would dismiss (a flag paint records with the frame);
     - the window is not full screen.
   - `Seen::BeforeFirst` and `Shown::Gone` give `App`. A miss gives `App`.
   - The function cannot panic and builds nothing: the index exists from the producer.
3. **On `Drag`:**
   - The press is **not** sent to the UI.
   - It is logged as the platform's decision (`input_log` event `WindowDrag { x, y, clicks }`, replayed as nothing
     for the UI). Replay stays deterministic without re-judging.
   - Then, per OS:
     - **macOS:** `gui_display::drag_window(id)`. It checks that `currentEvent` is a LeftMouseDown, for this
       window, at this point. If clickCount is 2 it schedules the double-click action for the next loop turn
       (never inline, class 2). Otherwise it calls `performWindowDragWithEvent(currentEvent)`. If the event does
       not match, the press is handed to the UI as `App`: degraded, never a crash (winit 0.30 changelog).
     - **Windows, X11, Wayland:** winit's `drag_window()` called synchronously in the same dispatch. A
       double-click (OS interval where the platform gives one; else `decoration.rs`'s `DOUBLE_CLICK` constants)
       toggles maximize.
4. **On `App`:** the press is routed exactly as today, in the same `shown`. Agreement holds by construction.

The traffic lights need no exclusion code. AppKit hit-tests the standard buttons above the content view, so
their presses never reach winit's view. The rule is still stated in the contract and checked live.

### 4.3 AppKit's own strip drag (Transparent and Unified only)

*Amended by section 9 (D465). The ladder below replaces the original primary/fallback pair.*

- **Rung 1 (primary, public API).** gui-display adds `mouseDownCanMoveWindow` returning NO to winit's content-view
  class with `class_addMethod`. It answers NO only when the view's window has a transparent title bar and a
  full-size content view; otherwise it answers what NSView would. This is mygo's mechanism
  (`references/mygo/internal/darwin/surface.go:1308`). It keeps `isMovable = true` (mygo's `StartDrag` requires
  that, `window_drag.go:272`), so Window-menu tiling stays enabled.
- **Rung 2, only if probe 1 shows the strip still drags over our view, or a title-bar click delay appears.** Use
  `_opaqueRectForWindowMoveWhenInTitlebar` returning the view's bounds instead. This is Zed's mechanism; it is
  private, and Zed reports it removes the macOS 27 click delay. Moving to rung 2 is a recorded decision.
- **Rung 3, last.** `isMovable = false` (cove), which keeps the contract and loses tiling.
- **Unsafe.** Each rung that overrides a method costs the same: one `class_addMethod` site plus the `extern "C"`
  implementation, as ADR-0029 sites with expectations, safety comments and `tests/sites.rs` entries. Rung 1 is
  chosen because it is public API at equal unsafe cost, not because it is cheaper.

### 4.4 Threading (ADR-0015)

- The platform thread never waits on the UI or render thread. It reads an immutable `Arc<Presented>` taken under
  the timeline lock (a clone; the hit runs outside the lock, as the render thread's entry hit does).
- Latency added to a press: one indexed hit query.
- Fast press after a move: judged at the press point, so there is no race.
- Stale frames: the judgement uses the frame on screen at the stamp, the one the user saw and the one the UI
  routes in.

## 5. API

```rust
// crates/gui, on every element (next to pass_through_all; reactive like it):
pub fn window_drag<M>(self, on: impl crate::value::IntoValue<bool, M>) -> Self
```

- **gui owns the API.** It is an engine mechanism: hit, dispatch and platform. primitives adds nothing; there is
  no behaviour beyond the flag. shadcn exposes it where a component draws a window header (a Sidebar header
  option, for example) through the port lane, on request.
- **Reactive attribute.** A collapsed sidebar turns it off without a remount. A change invalidates the paint
  phase of that node; the tables pass carries inheritance to its descendants as it does for `cursor`.
- **Nearest wins.** The nearest flagged-or-interactive node on the chain decides. A flagged child inside a
  clickable card drags. An interactive child inside a flagged row does not.
- **Under every TitleBar.** The mechanism is the same on every platform: content marked `window_drag(true)` moves
  the window under every TitleBar, including Native ("movable by this background").
  - **Transparent and Unified:** the app owns the strip. Nothing in it moves the window except marked nodes, and
    double-click acts only there.
  - Docs on `TitleBar::Transparent` and `TitleBar::Unified` change from "a drag of it still moves the window" to
    "only nodes marked `window_drag(true)` move the window. Double-click there follows the system's title-bar
    setting. The close, minimize and zoom buttons stay AppKit's."
  - An app that marks nothing cannot be dragged by mouse. Window-menu tiling and the keyboard still work (4.3).
    The docs say this. There is no backward compatibility to keep.
- **Double-click.** Follows `AppleActionOnDoubleClick`, read at each double-click from the global domain (Zed
  reads it the same way):
  - `Minimize` calls `miniaturize:`;
  - `None` does nothing;
  - `Maximize`, `Fill` or missing call `zoom:`.

  Zed's private `_zoomFill:` is not used. Fill's tiled margins are a revisit item.
- **Windows and Linux: same contract by design, verified on macOS only (D302).** `Transparent` and `Unified` are
  Native there, so `window_drag` marks content drag areas, and `drag_window()` is called synchronously in the
  press dispatch (Windows: winit's `HTCAPTION` post; Wayland: `xdg_toplevel.move` with the press serial; X11:
  `_NET_WM_MOVERESIZE`).
  - `WM_NCHITTEST` with `HTCAPTION` and `HTMAXBUTTON` is the right Windows mechanism once gui draws a Windows
    caption (Snap Layouts). It answers from the same `window_part_at` on the same thread, so it needs no new
    design, only `WindowPart` variants.
  - The Wayland client-drawn bar (`decoration.rs`) keeps its UI-thread `WindowAction::Move`, which is valid there.
    Converting it to `window_drag` is a revisit item, not this task.

### 5.1 Decision-critical probes (first step of the engineer, before code)

Both run on the live macOS path (section 6.4):

1. **Unified strip clicks reach the app.** Under Unified (empty NSToolbar), a press in the strip outside the
   buttons reaches winit's view. If the toolbar view takes it (cove reports that "the app never sees those
   presses"), Unified stops installing an NSToolbar. It then places the standard buttons itself, as Zed does
   (`zed/crates/gpui_macos/src/window.rs:740-872`: `setFrameOrigin`, `updateTrackingAreas` on resize and full
   screen), at the unified position the origin commit measured (19, 19). Pane headers in the strip need their
   presses either way.
2. **`performWindowDragWithEvent` from winit's dispatch moves the window** with `isMovable = true` and the opaque
   rect claimed. Zed ships this, and cove proved the monitor variant, so the probe is expected to pass.

## 6. Engine contract and tests

### 6.1 Failure classes touched (each gets a red test first)

- **26, a second path to one judgement.** The window-drag judgement must come from the one hit rule.
  Overlay-above-drag, ancestor clip, compositor-scrolled drag node and rounded shape give the same answer as UI
  routing. Broken variant: a region list built from the flagged nodes' rects.
- **39, a stamp read on another clock's epoch.** The judgement and the routing use one `Seen`. Test: two presented
  frames where frame 2 moves the drag row; a press stamped in frame 1 is judged and routed in frame 1. Broken
  variant: judge against `OnScreen::latest()`.
- **37, a latch that outlives its reason.** A consumed press leaves no press state. The UI never saw `MouseDown`,
  so a late or missing `MouseUp` after the OS drag (winit's documented loss) must not end a gesture, click,
  resample held moves, or leave `pressed` set. The next move is hover and the next click is a normal click.
- **2, re-entry.** `zoom:` and `miniaturize:` resize the window and post window events. They run on the next loop
  turn, never inside `forward`. `performWindowDragWithEvent` is called inline, but must not re-enter the
  platform's state: winit queues events while the handler runs. Test that a resize event during the call is
  handled after it.
- **3, disposal mid-flight.** The window closes or hides (`CloseAction::Hide`) between the press and the deferred
  double-click action. The action finds no window (weak reference, as `window_named`) and does nothing.
- **9, introduced later.** `window_drag` turned on after mount, a handler added later (turning a node interactive),
  and a layer opened later each take effect from the frame they are presented in, plain and cold.
- **1, panic part-way.** The judgement runs no user code. It is a pure read and cannot panic (no `unwrap`, library
  rule). An empty, gone or before-first frame gives `App`.

No new class: a per-pointer cached verdict is class 26, and a consumed press leaving state behind is class 37.

### 6.2 Seeded dispatch generator (extended before review)

**What it generates:**
- trees with random `window_drag` flags and press-handling nodes (each handler kind of the predicate, and disabled
  ones);
- hover-only nodes, `pass_through` and `pass_through_all`, invisible nodes;
- modal and light-dismiss layers anchored inside flagged rows;
- transforms, rounded shapes and clips, and scroll containers with compositor-only scroll frames;
- reactive toggles of the flag between frames;
- press points biased to box edges, slop and shape corners;
- two-frame timelines with presses stamped in the older frame.

**Referee (independent of paint's resolution):**
- The referee takes the node the UI's own routing hits in the same frame: `Shown::hit` at the point, the path
  dispatch uses.
- It walks `frame.ancestors` over the raw `Behaviour` fields with its own written-out predicate. It stops at layer
  roots and applies modality and light dismiss from the frame's layer list.
- It compares that result with `window_part_at(&presented, p)`.
- When the verdict is `App`, it also checks that the press the UI received went to that node.

**Coverage and broken variants:**
- Every step also runs under `GUI_COLD_CHECK=1`. The hit itself is the shared rule by design (class 26), and the
  cold rebuild covers the tables.
- Broken variants the referee must catch: InheritThroughLayerRoot, DragHandlerNotInteractive, LatestFrame,
  IgnoreModal, IgnoreLightDismiss, CachedPointerBool (judge at the last move point), RegionListFromRects.

### 6.3 Small property tests (headless)

- `WindowPart` resolution rules: one case per bullet of section 4.2.1.
- `window_part_at` for BeforeFirst, Gone, a miss, full screen.
- The double-click preference mapping as a pure function of the default's string.
- The input-log round trip of `WindowDrag`, and that its replay sends the UI nothing.
- Steady state: no extra bindings, setups or unmounts (`score.py --measure`), and no redraw on a resting frame.

### 6.4 The D290 live check (macOS, real OS path, PASS/FAIL, nonzero exit, under a minute)

**Where and how:** `crates/gui/tests/live_window_drag.rs`, `harness = false`, `testing` feature, modelled on
`crates/gui-display/tests/live.rs` (origin) and rune's `live_resize_check`
(`references/rune/crates/rune/examples/live_resize_check.rs:174-206`).

**Events.** A window drag is carried out by the WindowServer following the real pointer, so the check posts HID
events (`CGEventPost` at the HID tap). The run needs the Accessibility permission. Without it the check prints
FAIL naming the permission; it never skips. The check restores the pointer at the end. If probe 2 shows that
app-queue events (rune's way: no permission, no real pointer move) do drive `performWindowDragWithEvent`, the
check uses them instead.

**The window.** One window per title-bar mode (Transparent, then Unified). Its frame has:
- a sidebar title row with `window_drag(true)` at the left of the strip;
- an unmarked empty stretch of the strip;
- a pane header at the right with a drag handler;
- a modal-off popover anchor.

**PASS lines:**
1. Dragging the title row by (+120, +80) moves the window frame by that amount, within 1 pt.
2. Dragging the empty strip leaves the frame unchanged, and the UI received the press (handler log).
3. Dragging the pane header leaves the frame unchanged, and the pane drag got start, move and end.
4. A double-click on the title row does what `AppleActionOnDoubleClick` says (zoom toggles and is restored;
   None leaves it unchanged; Minimize miniaturizes and restores).
5. Moving from the pane header onto the title row and pressing in the same event burst drags the window. The
   reverse burst gives the pane its press. This is the no-stale-verdict property.
6. With a light-dismiss popover open, the first press on the title row closes it and does not move the window.
7. Under Unified, a click in the strip outside the buttons reaches the app (probe 1).
8. `isMovable` is true with the primary mechanism; the line prints which mechanism is active. The forced-fallback
   pass repeats lines 1–3.

## 7. Trade-offs and revisit conditions

- **Private selector.** Zed and, reportedly, Chromium depend on it. If AppKit drops it, the install-time probe
  falls back to `isMovable = false`, which keeps the contract and loses tiling. Revisit when the live check prints
  the fallback on a shipping macOS.
- **A press on a drag area never reaches the app.** This matches AppKit's own title bar: no blur and no hover
  cancel. Revisit if field data shows hover artifacts during drags; the platform could then tell the UI a
  pointer-cancel.
- **The whole box of a node with link spans counts as interactive.** Per-span drag is a revisit item if a title
  with inline links needs it.
- **Fill uses `zoom:`, not `_zoomFill:`.** Revisit on a report that tiled-window margins are ignored.
- **Windows caption parts (`WM_NCHITTEST`, Snap Layouts)** arrive when gui draws a Windows caption, through
  `WindowPart` variants.
- **The Wayland client-decoration bar** moves to `window_drag` when someone works on that path and can verify it.
- **Unified NSToolbar** is replaced by manual button placement if probe 1 fails (section 5.1).

## 8. Hand-off

One engineer, engine lane, cap 3. Order:
1. Probes 1 and 2.
2. Red class tests (section 6.1).
3. Generator edit (section 6.2).
4. gui: `Hit.window`, `handles_presses`, `window_part_at`, `forward`, the input-log event.
5. gui-display: `drag_window`, the double-click action, the rung-1 `mouseDownCanMoveWindow` site (section 4.3),
   ADR-0029 site entries.
6. TitleBar docs.
7. The live check.

Depends on ORIGIN-SYNC landing `TitleBar::Unified`, `WindowHooks` and `window_buttons` on local master.

## 9. Amendment after mygo (2026-12-16, D465 supersedes D464)

mygo (`references/mygo`) solves the same contract on macOS. Its `hiddenInset` style is a hidden, transparent
title bar plus an empty NSToolbar (`internal/darwin/window.go:250-264`), which is our Unified. The rest of D464
stands: the API, the interactive-wins rule, the paint-resolved `Hit.window`, and the synchronous judgement in
`forward` against the stamped frame.

**9.1 Strip suppression changes to public API first.** mygo's surface view answers `mouseDownCanMoveWindow` NO
(`surface.go:1308`) and keeps `isMovable = true` (`window_drag.go:272`). Compared with Zed's private
`_opaqueRectForWindowMoveWhenInTitlebar`, it costs the same unsafe sites on winit's class (one `class_addMethod`
either way; winit's view overrides neither method) and needs no private API. It therefore becomes rung 1 of
section 4.3. The install-time `respondsToSelector` probe is dropped, because a public method does not vanish.

Two things are not known, and probe 1 decides them on macOS 26:
- whether NO is honoured over the title-bar strip of a full-size content view with the toolbar present;
- whether presses in the Unified strip reach the view at all.

mygo's own e2e test runs `TitleBarHidden` (no toolbar), so it does not settle the toolbar case
(`internal/e2e/window_drag_darwin_test.go:23-27`). The macOS 27 click delay that Zed reports cannot be tested on
this machine (macOS 26). If it is reported, that is the trigger for rung 2.

**9.2 The press event.**
- mygo retains the mouse down (`window_drag.go:198-205`, `pressedLeft`) because its `StartDrag` is asked later:
  a page reports its drag region a few milliseconds after the press, or native UI asks while handling the press
  (header comment, lines 11-14).
- We ask during the press's own dispatch, where AppKit's `currentEvent` is that event for the whole
  `sendEvent:`. That holds only if winit 0.30 delivers `MouseInput` synchronously from the view's `mouseDown:`
  rather than from its queue (it queues while a handler is already running).
- So `gui_display::drag_window` keeps its check that the event is a LeftMouseDown for this window at this point,
  and counts each mismatch. Probe 2 and the live check assert the count is 0 over the run.
- If a mismatch is ever seen, the escalation is mygo's retention. A pass-through LeftMouseDown local monitor keeps
  the last press event per window; it decides nothing and returns the event unchanged. It reuses the scroll tap's
  monitor sites, generalised by mask. It is not added before evidence, because the check makes a mismatch fail
  safe: no drag, the press goes to the app.

**9.3 Issue #528 ("Window move completed without beginning").**
- mygo's cause is a pointer that moved between the press and the ask (`window_drag.go:16-25`). Its fix:
  - watch `windowWillMove:`;
  - after a few drags without it, move the window with `setFrameOrigin:`, kept below the menu bar
    (`window_drag.go:226-266`);
  - yield as soon as `windowWillMove:` arrives, so the window does not shake (lines 27-38).
- Our ask has no app-side delay, so the cause is mostly removed by design. It remains possible when the main
  thread handles the press late, for example a resize transaction or another main-thread stall while the hand is
  already moving.
- Decision: do not build the fallback now. Probe 2 and the live check run a quick press-and-drag with an injected
  50 ms main-thread stall before the press is dispatched, and assert `windowWillMove:` arrives.
- If AppKit logs "completed without beginning" or no `windowWillMove:` comes, adopt mygo's state machine
  (`pressed → native | manual | server`) in gui-display. Its owner is gui-display, and its test is the same stalled
  quick drag.

**9.4 Double-click.** mygo reads `AppleActionOnDoubleClick` through `standardUserDefaults` (which also searches
the global domain), then calls `performMiniaturize:` for Minimize, nothing for None, and `performZoom:` otherwise
(`window.go:1856-1870`). We adopt the `perform*` variants over `zoom:` and `miniaturize:`: they act as the user's
button would (the menu validates them and they beep when unavailable).

**9.5 What the live check can honestly prove.**
- mygo's e2e test states that the window server does not move a window for a press the app made up. Its drags in
  tests are its own manual moves (`window_drag_darwin_test.go:23-27`).
- That applies to events posted to the app's queue, which is rune's `live_resize_check` method and cove's PoC.
- Events posted at the HID tap (`CGEventPost`) reach the window server as pointer input, move the real cursor,
  and need the Accessibility permission.
- The check therefore has two tiers, and prints which one ran.
  - **Tier A, always (app-queue events, no permission).** It proves the contract of gui and gui-display: routing,
    with no real window move.
    - A press on the title row never reaches the UI.
    - `performWindowDragWithEvent` was called once, with the press event itself (mismatch count 0).
    - Strip and pane-header presses do reach the UI, and the pane drag runs start, move and end.
    - The popover-dismiss press and the fast-burst no-stale verdict both behave as specified.
    - The double-click action is invoked per the preference.
    - `isMovable` is true and rung 1 is installed.
    - Under Unified, a strip click reaches the view (probe 1).
  - **Tier B, when the process is trusted for Accessibility (HID events).** It proves the real move.
    - `windowWillMove:` arrives and the frame moves by the drag, within 1 pt.
    - The empty strip and the pane header leave the frame unchanged. This is the only honest proof that AppKit's
      strip drag is suppressed.
    - The stalled quick drag of 9.3 passes.
    - Without the permission, tier B prints FAIL naming the permission. It does not skip, so a run without it is
      visibly incomplete.
- A human drag counts as evidence under D290: the user drags cove's sidebar title row and its pane headers on
  macOS 26. It covers what neither tier can:
  - the feel and the absence of a click delay;
  - moving to other Spaces and snap-to-edge tiling;
  - the Window menu's Move & Resize items being enabled;
  - double-click following the user's real system setting.
- The engineer's report states tier A PASS, tier B PASS or FAIL(permission), and the human check.
