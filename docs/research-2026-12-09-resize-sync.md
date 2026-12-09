# Live resize: the frame the OS composites is the frame laid out at the window size

Task RESIZE-SYNC (D284, issue 782; decided in D285 and D286, ADR-0049). The goal visible to the user: during an
interactive resize on macOS, Windows, Wayland and X11, every frame the OS composites is laid out at the size it is
composited with. A late frame shows at its own size, pinned to the top-left, and is never scaled. The target
workload is a million-row list and a million-point chart at display rate. The research is targeted: for each
sub-problem it reads the two or three peers that solved the closest contract, then names the gap.

## The bug, read from our code and our dependencies

- winit 0.30.13 on macOS emits `WindowEvent::Resized` from `frameDidChange:`
  (`~/.cargo/registry/src/*/winit-0.30.13/src/platform_impl/macos/view.rs:180-200`). It handles the event at once
  unless another handler is running, in which case it queues it (`app_state.rs:306-318`). So our main-thread
  handler runs inside AppKit's resize pass, before AppKit commits its Core Animation transaction.
- wgpu 30 makes its `CAMetalLayer` as a sublayer through raw-window-metal 1.1. It keeps the sublayer's bounds in
  step with the view's layer by KVO, inside the same transaction (`raw-window-metal-1.1.0/src/observer.rs:80-130,
  163-185`). It leaves `contentsGravity` at `kCAGravityResize` on purpose (`observer.rs:122-129`). Until the
  render thread presents a drawable at the new size, Core Animation scales the old drawable to the new bounds.
  That is the stretch-and-snap the user saw.
- `Renderer::resize` (`crates/gui/src/gpu/mod.rs:1415-1427`) promises "never stretched", but that covers only what
  we draw: the last canvas is blitted at its own size into a surface already configured to the new size
  (ADR-0015 "As built", `docs/adr/0015-…md:1132-1137`). We still present that padded frame, which is not laid out
  at the window size. On macOS, a drawable we present a frame late is scaled anyway.
- wgpu-hal 30 Metal reads `presentsWithTransaction` when the drawable is acquired
  (`wgpu-hal-30.0.2/src/metal/surface.rs:400`). For a transaction texture, `present` commits, waits until the
  command buffer is scheduled, and calls `drawable.present()` on the calling thread (`metal/mod.rs:802-823`).
  `wgpu::SurfaceTexture` is `Send + Sync` (`wgpu-30.0.2/src/api/surface_texture.rs:16-17`), and `Queue::present`
  takes it by value (`api/queue.rs:377`). So the render thread can draw and submit, and the main thread can
  present.
- wgpu-core refuses a second acquire while a texture is out (`wgpu-core-30.0.2/src/present.rs:250`,
  `AlreadyAcquired`), and refuses a configure while one is out (`device/resource.rs:5372`,
  `PreviousOutputExists`). A handoff must therefore stop the render thread from acquiring or configuring while the
  main thread holds the texture.

## Pinning late content (macOS)

- **Rune** pins the Metal layer to the window's visual top-left: `kCAGravityBottomLeft` when
  `contentsAreFlipped`, else `kCAGravityTopLeft`. It also sets null actions for `contentsScale`, `bounds`,
  `position`, `contents` and `contentsGravity`, so raw-window-metal's KVO updates do not run a 0.25 s ease. It
  leaves `delegate` alone, because wgpu's occlusion check walks it
  (`references/rune/crates/rune/src/platform/macos/surface.rs:53-104`).
- **Ladybird** sets null actions, including `contentsGravity`, and chooses the top-left gravity by axis direction
  (`references/ladybird/UI/Qt/WebContentViewMac.mm:219, 291-292`). **nsh** uses `kCAGravityBottomLeft` under a
  flipped layer (`references/nsh/crates/nsh-platform-macos/src/view.rs:2266-2273`).
- **Failure modes.** With the pin, a late frame is clipped or leaves a strip; it is never stretched. If the pin is
  applied once, a remade surface (a new sublayer) loses it. Rune pins through wgpu's HAL handle, which in our
  workspace needs `unsafe` outside gui-display.
- **Our route.** gui-display already finds the `NSWindow` by winit's id without `unsafe`
  (`crates/gui-display/src/macos.rs:826-832`). From there, `contentView().layer()` is safe. Listing sublayers
  (`CALayer::sublayers`, an `unsafe fn` in objc2-quartz-core 0.3.2 `generated/CALayer.rs:349-351`) and reading the
  two gravity statics (`CALayer.rs:1166-1178`) are the only `unsafe` operations. `setContentsGravity`,
  `setActions` (`NSNull: CAAction`, `CALayer.rs:1099`) and `setPresentsWithTransaction`
  (`CAMetalLayer.rs:128-130`) are safe. `CATransaction::begin`, `commit` and `setDisableActions` are safe
  (`CATransaction.rs:27-71`). objc2 does not mark `CALayer` as `Send`, so the layer stays on the main thread.

## Joining the resize transaction (macOS)

- **Zed** renders synchronously in `displayLayer:`. It sets `presentsWithTransaction`, stops the display link,
  runs the frame callback on the main thread, and clears the flag afterwards
  (`references/zed/crates/gpui_macos/src/window.rs:3370-3390, 3496-3513`). The renderer commits, waits until the
  buffer is scheduled, and presents in the transaction
  (`references/zed/crates/gpui_apple/src/metal_renderer.rs:468-477, 541-548`). The wait has no bound: a slow
  frame freezes the drag.
- **Xilem** turns `presentsWithTransaction` on when a `Resized` arrives and off at the next event that is not a
  resize, through `as_hal` (`unsafe`), then reconfigures
  (`references/xilem/masonry_winit/src/event_loop_runner.rs:902-940`, `vello_util.rs:236-265`). It renders on the
  main thread, so the transaction is the one AppKit commits.
- **ferroui** (Avalonia's design) is closest to our threading. It normally renders on a render thread. A frame
  begun on the main thread during layout flushes, sets the drawable size and `presentsWithTransaction` inside an
  explicit transaction with actions off, and restores the asynchronous mode after presenting
  (`references/ferroui/native/FerroUI.Native/src/OSX/metal.mm:205-275`). The iOS port does the same
  (`references/ferroui/src/iOS/FerroUI.iOS/metal/metal_render_target.rs:56-100`).
- **Rune's research** names the failure: run-loop observers that redraw outside the transaction fight AppKit's
  synchronized resize pass (`references/rune/research/11-platform-shells.md:47-50`). Rune's live check
  (`references/rune/crates/rune/examples/live_resize_check.rs:1-10, 225-260`) records each size AppKit sets and
  whether a drawable of that size was acquired with the transaction flag before AppKit continued.
- **Failure modes.** (1) A transaction drawable presented from a thread without a run loop sits in that thread's
  implicit transaction until something flushes it, so the frame can show late or never. (2) The flag set from one
  thread while another acquires marks a texture that its owner does not know is a transaction texture. (3) An
  unbounded main-thread wait turns a slow or panicking app into a frozen window.
- **The gap.** Every peer joins the transaction by rendering on the main thread. ADR-0015 keeps the GPU off the
  main thread (invariant 6) and holds the retained compositor state on the render thread. No peer hands a drawn,
  unpresented drawable from a render thread to the main thread, and none bounds the wait.

## Coalescing successive sizes

- **WebKit** keeps one geometry update in flight. A size change while it waits is not sent. On the reply, it sends
  again if the current size differs from the last one sent
  (`references/webkit/Source/WebKit/UIProcess/RemoteLayerTree/RemoteLayerTreeDrawingAreaProxy.mm:166-176,
  234-265`).
- **Chromium** ships `kAsyncLiveResize`, enabled by default (`references/chromium/ui/base/ui_base_features.cc:101`,
  `.h:89`). Our copy holds only the flag, not its mechanism, so it is not cited for one.
- **For us,** one token, one commit (ADR-0015 rule 1) already keeps at most one UI frame in flight. The UI takes all
  queued `Told`s before it lays out. On macOS the main thread sends the next size only after it finishes handling
  the last, so at most one sync request is outstanding.

## Windows

- **ferroui** renders the new size inside `WM_SIZE` and validates the client area, so the frame is presented before
  the resize returns (`references/ferroui/src/Windows/FerroUI.Win32/window_impl_app_wnd_proc.rs:1114-1145`). It
  measured the part of the window that differed from the settled frame. With desktop captures taken right after
  `MoveWindow`, that part fell from 25–89 % to about 1 % (`references/ferroui/docs/porting/win32-platform.md:407`).
  It also creates its swap chain with `DXGI_SCALING_NONE`, so a late frame shows at its own size from the top-left
  (`references/ferroui/src/Windows/FerroUI.Win32/direct_x/dxgi_render_target.rs:114-119`). Godot keeps
  `DXGI_SCALING_STRETCH` (`references/godot/drivers/d3d12/rendering_device_driver_d3d12.cpp:2977`).
- **wgpu 30** hardcodes `DXGI_SCALING_STRETCH` for its swap chains (`wgpu-hal-30.0.2/src/dx12/mod.rs:1537`). It
  offers `Dx12SwapchainKind::DxgiFromVisual`, a composition swap chain on a DirectComposition visual over the
  window (`wgpu-types-30.0.2/src/backend.rs:673-692`; `wgpu-hal-30.0.2/src/dx12/instance.rs:144-147`,
  `dx12/mod.rs:1543-1610`). A visual shows its swap chain at the buffer's own size from its origin, with no scaling
  to the window. That makes it safe, and it needs no `unsafe` from us.
- winit 0.30.13 handles `WM_SIZE` inside the modal size loop and emits `Resized` synchronously
  (`winit-0.30.13/src/platform_impl/windows/event_loop.rs:1397-1405`). Newer winit-win32 handles
  `WM_WINDOWPOSCHANGING` and supports `WS_EX_NOREDIRECTIONBITMAP`
  (`references/winit/winit-win32/src/event_loop.rs:1416`, `window_state.rs:336`). winit 0.30 has the same
  attribute (`platform_impl/windows/mod.rs:29`).
- **The gap.** HWND presentation has no transaction. The best available is to present before `WM_SIZE` returns,
  plus a surface that does not scale. ferroui's measurement says this is close to exact. It is not exact by
  protocol.

## Wayland

- The buffer size is the window size, so a commit is atomic by protocol. winit 0.30 acks the configure and asks
  for a redraw. It does not commit on our behalf (`winit-0.30.13/src/platform_impl/linux/wayland/state.rs:266-297`).
  It sets the new window geometry and, with fractional scaling, the viewport destination at configure
  (`wayland/window/state.rs:690-718`). Both take effect on our next commit.
- **Failure mode.** Under fractional scaling, a commit that carries a buffer smaller than the new viewport
  destination is scaled by the compositor. Today's path commits the old canvas padded into a new-size buffer. That
  buffer is the new size, so it is not scaled, but it is not laid out at the window size either.
- **For us:** commit nothing between a configure and the first frame laid out at the new size, with the same bound.
  At the bound, commit the padded fallback at the configured size; it is never scaled.

## X11

- winit 0.30.13 handles `WM_DELETE_WINDOW` and `_NET_WM_PING` and ignores other client messages
  (`winit-0.30.13/src/platform_impl/linux/x11/event_processor.rs:412-450`). It has no `_NET_WM_SYNC_REQUEST`.
- Newer winit-x11 advertises the protocol and creates the counter
  (`references/winit/winit-x11/src/window.rs:806-840`). But it sets the counter as soon as the request arrives,
  before any redraw (`references/winit/winit-x11/src/event_processor.rs:414-438`). So the window manager is told
  "drawn" before anything is drawn.
- **KWin** increments the value per request, sends one request at a time, and acks only on an alarm whose counter
  equals the value it sent. It times out after 10 s and then disables sync for the window
  (`references/kwin/src/x11window.cpp:1883-1912, 1919-1945, 2257-2281`; `src/syncalarmx11filter.cpp:24-35`). A
  client therefore has to read the requested value, and the ClientMessage goes only to the connection that created
  the window (winit's). It also arrives before the `ConfigureNotify`.
- X never scales window contents. Without sync, a late frame shows the old pixels where bit gravity keeps them, and
  the background elsewhere.
- **Decided (D286):** sync on X11 is a documented limit with revisit conditions. gui-display sets bit gravity
  `NorthWest` through the XCB connection it already adopts, and the render thread holds its presents. Upgrading
  winit buys no sync (it acks too early). A vendored winit patch is a maintained fork of the event loop for the
  platform with the smallest share. Taking the event out of Xlib's queue races winit's reader.

## Failure classes this touches

Classes 1 (panic part-way: UI or render panic mid-resize), 3 (disposal mid-flight: window close, device loss or
remake mid-wait, a late frame after the main thread gave up), 11 (a referee that shares the path: the presented
size must be read from the texture and the window model, not the commit's claim), 13 (growth per frame: discarded
frames and the slot), 22 (a shutdown or wait held by user code: the main thread's wait is bounded), 25 (a budget
spent on a queue: the bound counts queueing on purpose, so tests must not gate fallback counts under load), 30 (a
wake consumed by a hold: an Expose, a frame callback or an owed present must survive the presentation hold), and
33 (due work behind a drained queue: the hold's deadline is due work). None names the bug itself, so ADR-0049 adds
class 36: a presented frame whose size differs from the size it is composited at.

## Surface recreation during implementation

winit 0.30.13's macOS `raw_window_handle_rwh_06` returns `HandleError::Unavailable` away
from main (`platform_impl/macos/window.rs:54–63`). raw-window-metal 1.1.0 also checks
`MainThreadMarker` before touching an NSView (`lib.rs:403`). When Metal reports a lost surface,
render retires it and declines the waiter. Main makes and pins the replacement in a user event.
Render installs and configures it, and sends the usual re-pin notification. Device recovery can
continue to use the existing surface.
