# T-450 · Preserving a frame from input to presentation

The workload is a scrolling window with overlapping canvas marks, signed chart
coordinates and layered filters. The compositor owns event order. The chunk
runtime owns draw order and the renderer owns the complete window image.

## What we borrowed and where it stops

* Chromium [input_handler_proxy.cc L264–299 and L475–493](https://github.com/chromium/chromium/blob/main/third_party/blink/renderer/platform/widget/input/input_handler_proxy.cc#L264)
  bounds scroll dispatch and avoids resampling a queued event twice. Its
  [deadline test L1375–1427](https://github.com/chromium/chromium/blob/main/third_party/blink/renderer/platform/widget/input/input_handler_proxy_unittest.cc#L1375)
  exercises the timer. Use our existing frame deadline, without adding a timer.
  After UI handoff consume up to eight consecutive wheel messages before that
  deadline. Leave the first other message at the front. Skip resize and gesture
  recovery. This does not late-latch a command buffer already submitted.
* Chromium [occlusion_tracker.cc L243–282](https://github.com/chromium/chromium/blob/main/cc/trees/occlusion_tracker.cc#L243)
  and [filter tests L902 onward](https://github.com/chromium/chromium/blob/main/cc/trees/occlusion_tracker_unittest.cc#L902)
  show why alpha, masks and filters break opaque coverage. Only look ahead
  inside a single unmasked, unfaded box run. Require an opaque rectangle
  extending over one pixel beyond every edge. Eight candidates bound the
  search. A missed cover leaves a redundant draw. CPU planning still owns LOD.
* Google Filament [Froxelizer.cpp L763–784](https://github.com/google/filament/blob/main/filament/src/Froxelizer.cpp#L763)
  uses bitsets to compact membership. Our painter order requires a stable rank.
  Count earlier bits in a 256-lane block, write a separate indirect command
  per block and keep zero and partial blocks in order. Atomic append alone
  would let translucent marks switch places. Chunk signatures include frame
  bounds and opacity eligibility. Direct draw remains available without
  first-instance support or scratch buffers. ARM NEON splits four signed
  chart coordinates by word and the scalar path handles the remainder.
* Microsoft [MiniEngine BlurCS.hlsl L37 and L105–128](https://github.com/microsoft/DirectX-Graphics-Samples/blob/master/MiniEngine/Core/Shaders/BlurCS.hlsl#L105)
  loads a halo before the workgroup barrier. Skia [GrBlurUtils.cpp L403–414](https://github.com/google/skia/blob/main/src/gpu/ganesh/GrBlurUtils.cpp#L403)
  expands bounds by three sigma. Use an 8×8 output with a 12-texel halo
  on one axis per pass. All lanes load before edge lanes exit. Keep our
  intermediate UNORM rounding, transparent foreground, mirrored backdrop and
  scratch parity. Other formats, larger radii and resampling keep fragment
  passes. Analytic shadows still use shadow_alpha in shaders.wgsl.
* Pinned wgpu 900344f [queue.rs L387–400](https://github.com/gfx-rs/wgpu/blob/900344f/wgpu/src/api/queue.rs#L387)
  requires full pixels. [Metal L860](https://github.com/gfx-rs/wgpu/blob/900344f/wgpu-hal/src/metal/mod.rs#L860)
  ignores damage. Send clipped hints only on compatible incremental frames.
  Drop hints on resize, stale frames and overlays. Keep the full final copy
  until a backend guarantees preserved contents and a valid buffer age.

The six-frame synthetic window covers movement, growth, shrink and mixed
resize. Its independent fill catches a shared canvas and copy error. No
app callbacks, clocks, unsafe sites or surface lifetimes are added.
Real display latency, memory traffic and general scene replay remain outside
this evidence. No benchmark is part of this batch.
