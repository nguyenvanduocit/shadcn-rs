# T-449 · Apple GPU rendering and inspection

D575 keeps the visible contract at the canvas. A pixel of an ordinary frame
equals the corresponding canvas pixel. Resize reveals the root background
beyond the old frame. Overlay commands keep their original ordering.
A sparse edit produces disjoint scissors, including after the ninth rectangle.
The eight-rectangle limit bounds the pair search. After each insertion the
cheapest pair is joined, then overlaps are closed before painting.

## Data and command ownership

- Store maps a fresh series page on arm64 Metal only when primary mapping
  is available. The view is gone before unmap. Appends use the existing
  belt and growth copies the old prefix on the GPU. A CPU view is never
  obtained for a buffer already in flight. Direct writes still count as uploads.
- The ordered reduction assigns input runs in SIMD-group and lane order.
  Empty lanes participate in the group reduction and barrier. The last lane
  publishes the total, including when its own run is empty. Integer counts
  stay bounded by a page or four points per extended column. Keep the
  portable scan for devices without the requested features.
- M4 publishes both instance counts so changing a style can reuse the
  reduction. Scatter writes disjoint argument ranges in block order on
  large pages with first-instance support. Smaller pages use one draw each.
  In the pinned wgpu fork at 900344f, wgpu-hal/src/metal/icb.rs lines 34,
  404–425 and 633–645 gate native ICB generation on count, a device probe
  and pipeline support. A single draw covering the screen is a poor ICB
  candidate. The fork's metal/device.rs lines 1974–1984 document rejection
  of fragment pipelines reading textures.
- The final tile copy has a separate raw encoder. wgpu-core/src/command/mod.rs
  lines 544–552 and 1104–1108 forbid mixed recording. Its device/queue.rs
  lines 127–169 clear surfaces still marked uninitialized at present.
  The wgpu pass initializes the target before the native copy. Matching
  extents use DontCare, resize loads the clear. Only single-sample linear
  UNORM8 uses half. The tile kernel skips out-of-canvas positions.
  No app callback runs inside the raw encoder. The cache is local to the
  recording thread and keyed by Metal device and format. The command buffer
  must retain its resources. Failed pipeline creation leaves the WGSL copy.
- The pinned fork's metal/command.rs lines 504–526 select retained references
  and create the Metal command buffer. The raw encoder ends its render pass
  without finishing or committing that buffer. wgpu submits it in sequence.
  Revisit this boundary on a wgpu upgrade or if a release trace shows
  the extra clear and submission outweigh the native pass.

## Review

Codex traced frame order, page growth, zero runs, retained draws, clipped
resize and overlay fallback. Claude's read-only review identified direct
texture binding in a proposed ICB and the need to drain autoreleased
objects. The final design leaves ICB generation with wgpu and wraps the
native operations in autorelease pools. Claude verified the eight native
sites and revised ordering in round two. See [the workflow](../metal-simd.md).

## Verification on Apple M4, 2026-12-29

Xcode 26.2 built present.metallib. The skill validator, board, format and
Clippy checks passed. Four filtered gui-display site checks passed.
`python3 tools/metal.py smoke --require-tile --capture-canvas --name t449`
passed seven cases with cold checking enabled. Three 64×48 frames and
100×70, 48×36 and 100×36 resizes reported the tile path and matched every
expected pixel on the simulated window. The local trace is in
`reports/metal/t449.gputrace`. No full suite, large scatter ICB capture,
physical window check, shader validation layer or timing campaign ran.
