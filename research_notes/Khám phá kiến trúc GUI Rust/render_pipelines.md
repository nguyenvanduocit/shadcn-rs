# Production render pipelines and frame scheduling (Flutter, Chromium cc/RenderingNG, Android HWUI, Compose, Core Animation, wgpu present)

Scope: techniques for incremental layout/paint/composite, off-main-thread animation, and low input latency that the shadcn-rs plan (retained Taffy tree + relayout boundaries, retained paint chunks with epochs, clip table, group layers, damage on persistent canvas, frame latency 1) does not yet cover, plus conflicts with that plan. Local clones used: `references/flutter` (sparse: `packages/flutter/lib/src/rendering`, `scheduler`; commit 203c0c4, 2026-11-20) and the existing `references/wgpu` (commit c8265cc, 2026-11-20). Session budget limited primary-source coverage of Apple and desktop present APIs; see Gaps.

## Flutter: RenderObject pipeline, relayout/repaint boundaries, compositing, Impeller, scheduling

### Takeaway
Flutter computes relayout boundaries **dynamically on every layout call** from four conditions (parent ignores size, sized-by-parent, tight constraints, root), not from a static "fixed-size box / scroll container" list, and it splits paint invalidation into "repaint this layer" vs "only update this layer's properties" (`markNeedsCompositedLayerUpdate`), which is exactly our "opacity/transform only re-composite" idea but driven from the render object. Impeller's lesson for us: build every pipeline state object up front.

### Cited Findings
- Relayout boundary rule, verbatim: `_isRelayoutBoundary = !parentUsesSize || sizedByParent || constraints.isTight || parent == null;` and directly after it, an early return when `!_needsLayout && constraints == _constraints` — [flutter object.dart:2870-2871](https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/rendering/object.dart) (local: `references/flutter/packages/flutter/lib/src/rendering/object.dart:2870`).
- Rationale: "If a parent does not use the child's size" it need not relayout when the child changes; with tight constraints (min = max) "the parent need not relayout when the child relayouts, even if it uses the child's size"; a clean child returns immediately if given the same constraints; the child's layout cannot depend on its position, so the parent can reposition without relayout — [Inside Flutter](https://docs.flutter.dev/resources/inside-flutter).
- Each render object is visited at most twice per layout (down and up); intrinsic dimension/baseline queries add subtree walks mitigated by "aggressive caching"; shrink-wrapping does not need intrinsics — [Inside Flutter](https://docs.flutter.dev/resources/inside-flutter).
- Build may run *during* layout for descendants of the render object currently laying out (how lazy lists / LayoutBuilder work), safe because a render object is never revisited after its layout returns — [Inside Flutter](https://docs.flutter.dev/resources/inside-flutter).
- Dirty lists are depth-sorted: layout `dirtyNodes.sort(a.depth - b.depth)` (shallowest first, object.dart:1165), compositing bits shallowest first (object.dart:1245), paint `b.depth - a.depth` (deepest first, object.dart:1321). Depth is monotonic but never decreased on reparenting (object.dart:2121-2149) — [object.dart](https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/rendering/object.dart).
- `markNeedsPaint` walks up to the nearest repaint boundary that already has a layer (`isRepaintBoundary && _wasRepaintBoundary`) and enqueues only that node; otherwise marks the parent — object.dart:3345-3390.
- `markNeedsCompositedLayerUpdate`: a repaint boundary "may update the properties of that composited layer without repainting their children"; used by `RenderOpacity` "to update the layer opacity without repainting children"; falls back to `markNeedsPaint` if no layer exists yet — object.dart:3405-3425; `RenderOpacity.updateCompositedLayer` returns an `OpacityLayer` at proxy_box.dart:954.
- `alwaysNeedsCompositing` (e.g. hardware video) and `isRepaintBoundary` changes require `markNeedsCompositingBitsUpdate`, a separate pre-paint pass deciding which subtrees need layers — object.dart:3089-3110, 3217.
- Scheduler phases per frame: `transientCallbacks` (animation tickers) → `midFrameMicrotasks` → `persistentCallbacks` (build/layout/paint) → `postFrameCallbacks` — scheduler/binding.dart:162-200; `handleBeginFrame` at :1229, `handleDrawFrame` at :1341.
- Impeller "compiles all shaders and reflection offline at build time. It builds all pipeline state objects upfront. The engine controls caching and caches explicitly." Default on iOS, Android API 29+ (Vulkan), and on macOS/Linux/Windows as of Flutter 3.47; web still Skia (page reflects 3.50, updated 2026-08-21) — [Flutter Impeller docs](https://docs.flutter.dev/perf/impeller).

### Inferences
- **Gap in our plan**: our relayout boundaries are static (fixed-size boxes, scroll containers). Flutter's dynamic rule is strictly more general: any node laid out with tight constraints (e.g. every child of a stretch/fixed flex track, every `width: 100%; height: 100%` fill) is a boundary for that frame. Recommend computing `is_boundary` at layout time from (a) Taffy-resolved known_dimensions both Some (tight), (b) parent does not consume the child's size (absolutely positioned children, overlay roots), (c) root, plus our explicit static ones. Store it per node and reset on parent re-layout (Flutter resets children's flag at object.dart:2205).
- The "same constraints → return" early-out is what makes boundaries pay off. Taffy's per-node cache keyed by (known_dimensions, available_space, run_mode) is the equivalent; make sure our style diff does not clear the cache of clean children and that dirtying stops at a boundary.
- Adopt depth-sorted dirty queues: layout shallowest-first (a parent layout may lay out a dirty child anyway, so skip already-clean ones), paint deepest-first. Use a monotonic depth that is only increased, as Flutter does.
- `markNeedsCompositedLayerUpdate` maps to an explicit third invalidation level in our tree: `NeedsLayout > NeedsPaint(chunk re-record) > NeedsLayerProps(re-composite only)`. Our plan has group layers but should make "property-only" invalidation a first-class dirty bit, not a side effect of animation code.
- Impeller lesson: our uber-shader already avoids per-material shader compilation, but wgpu pipeline creation for every variant (MSAA count, blend mode, surface format, offscreen layer format, mask vs color atlas) should happen at renderer init or behind a `wgpu::PipelineCache`, never lazily on first use mid-frame.

### Gaps
- Flutter engine raster cache heuristics (which pictures/layers get cached after N frames) and Impeller tessellation/stencil-then-cover details live in the engine repo (`engine/src/flutter/impeller/README.md`), not fetched this session.
- Flutter jank metrics (FrameTiming build/raster durations) not fetched.

## Chromium cc / RenderingNG: property trees, paint chunks, layerization, threaded scroll/animation, input

### Takeaway
Chromium's central idea not in our plan is **property trees**: four separate trees (transform, clip, effect, scroll), with every paint chunk tagged by a 4-tuple of property-tree state. Compositor-thread scroll and transform/opacity animations then just mutate tree nodes; layerization merges chunks except those expected to change on the compositor. Input latency work is centred on resampling scroll input at BeginFrame.

### Cited Findings
- Pipeline: animate → style → layout → pre-paint (build property trees, invalidate display lists and tiles) → scroll → paint → commit → layerize → raster → activate → aggregate → draw; "visual-effect animations and scrolls can skip layout, pre-paint, and paint" — [RenderingNG architecture](https://developer.chrome.com/docs/chromium/renderingng-architecture).
- Main thread runs up to and including commit; the compositor thread "processes input, performs scrolling and animations, computes layerization"; animations are ticked by "mutating existing property trees" and re-running only the compositor lifecycle; Chromium "often does not wait for raster to finish", using sync tokens resolved before draw — [RenderingNG architecture](https://developer.chrome.com/docs/chromium/renderingng-architecture).
- Four property trees: transform (also holds scroll offsets as 2D matrices), clip (overflow clips), effect (opacity, filters, masks, blend, clip-path), scroll (scroll chaining, needed for compositor scrolling). Each element has a property tree state 4-tuple; trees are "much easier and faster to send around" than full DOM state — [RenderingNG data structures](https://developer.chrome.com/docs/chromium/renderingng-data-structures).
- Paint chunks = contiguous display items sharing the same property tree state; they are the input to layerize; "Layerize merges chunks by default. It does not merge chunks whose state is expected to change on the compositor thread, such as compositor-thread scrolling or transform animations." — [RenderingNG data structures](https://developer.chrome.com/docs/chromium/renderingng-data-structures).
- Display item caching: unchanged layout objects copy their display items from the previous list; an unchanged stacking context is skipped and its whole sequence copied — [RenderingNG data structures](https://developer.chrome.com/docs/chromium/renderingng-data-structures).
- Viewport is split into tiles each with its own GPU texture; renderer can update one tile or move tiles while scrolling. Render passes are lists of quads; some effects need intermediate passes; aggregation can remove unnecessary intermediate textures — [RenderingNG data structures](https://developer.chrome.com/docs/chromium/renderingng-data-structures).
- Long-term effort "to move all scrolling, non-layout-inducing animations, and image decoding off of the main thread"; image decodes on compositor thread (2017) — [RenderingNG overview](https://developer.chrome.com/docs/chromium/renderingng).
- Scroll input: `ScrollPredictor` "resamples GestureScrollUpdate events on InputHandlerProxy at BeginFrame signal, before events been dispatched" — [scroll_predictor.h](https://chromium.googlesource.com/chromium/src/+/80.0.3987.116/ui/events/blink/scroll_predictor.h). Newer flags (in `components/input/features.h`) describe synthetic scroll prediction when the event queue is empty and using VSync time minus 5 ms as the frame boundary — [features.h](https://chromium.googlesource.com/chromium/src.git/+/main/components/input/features.h) (summarized from search results, not fully read). A 2014 vsync-aligned input proposal had status "Prototype implemented, shipping on hold" — [design doc](https://docs.google.com/document/d/1L2JTgYMksmXgujKxxhyV45xL8jNhbCh60NQHoueKyS4/export?format=pdf).

### Inferences
- **Extend the clip table into property tables**: transform table (incl. scroll offset as a translation node), clip table (exists), effect table (opacity, later blur/blend), scroll table. Each paint chunk stores `(transform_id, clip_id, effect_id)`; instances reference the chunk's state rather than baked positions. Then "scroll as translation" and "opacity/transform animation only re-composite" become the same operation: write one table entry, re-upload one small uniform/storage buffer, redraw. This is cleaner than per-feature group layers.
- **Conflict with "retained group layers"**: Chromium does not allocate a layer per group; it merges chunks unless they are expected to change on the compositor. Recommend layerization as a decision, not a structural given: a group gets its own offscreen texture only when (a) its effect needs isolation (opacity over overlapping content, blur, blend) and (b) it is animating or expensive. Otherwise apply transforms/opacity per instance via the property tables (see Android `hasOverlappingRendering` below).
- Display item caching by "copy previous item sequence for unchanged stacking context" matches our epochs-keyed chunk replay; the extra trick is skipping the whole subtree walk at a clean stacking context/repaint boundary, not just per-node replay.
- Input: resample/coalesce pointer and wheel events at frame start (our BeginFrame equivalent: the vsync/redraw callback), not on arrival; apply scroll deltas to the scroll-table node in the same frame without running layout. Prediction is optional and later.

### Gaps
- cc scheduler deadlines (BeginImplFrame deadline, main-thread "high latency mode"), damage tracking in Viz (`DamageTracker`, `SurfaceAggregator` damage), and Delegated Ink were not fetched; I found no primary source this session. Search terms: "cc/scheduler/scheduler.cc deadline", "viz DisplayDamageTracker", "Delegated Ink Trail explainer".

## Android HWUI / RenderNode and Jetpack Compose phases

### Takeaway
Android's RenderNode is the closest analog to a retained per-node paint chunk with properties: changing alpha/translation/elevation does not re-record the display list, and alpha on non-overlapping content uses a fast path with no offscreen buffer. Compose's key idea is **phase-scoped state tracking**: a state read in draw invalidates only draw, a read in placement only re-runs placement — a natural fit for our Vue-style reactive core.

### Cited Findings
- "Each RenderNode contains both a display list as well as a set of properties that affect the rendering of the display list… A RenderNode only needs its display list re-recorded when its content alone should be changed. RenderNodes can also be transformed without re-recording the display list" — [RenderNode reference](https://developer.android.com/reference/android/graphics/RenderNode).
- Static vs transient property separation: `setElevation` (static) vs `setTranslationZ` (animated delta); `setTranslationX/Y` exist "for animation uses despite the functional overlap with setPosition" so an animation "need only concern itself with animating the lift… without needing to know the initial starting value" — [RenderNode reference](https://developer.android.com/reference/android/graphics/RenderNode).
- `setHasOverlappingRendering(false)`: "Non-overlapping rendering can use a fast path for alpha that avoids rendering to an offscreen buffer." `setUseCompositingLayer`: RenderNode "will already promote itself to a composition layer if it's useful for performance or required for the current combination of setAlpha and setHasOverlappingRendering" — [RenderNode reference](https://developer.android.com/reference/android/graphics/RenderNode).
- Compose phases: composition → layout (measure, place) → draw. "Compose tracks state reads within the different phases." Reads in measure/placement schedule layout (placement and measure have separate restart scopes); reads in `Canvas`/`drawBehind` "run only the draw phase" — [Compose phases](https://developer.android.com/develop/ui/compose/phases).
- Deferred reads: `Modifier.offset { … }` lambda reads state in placement, so scroll-driven changes "only restart the layout and drawing phases" instead of recomposition — [Compose phases](https://developer.android.com/develop/ui/compose/phases).
- Single-pass rule: "The Compose runtime requires only one pass through the UI tree to measure and place all the nodes… if each node was visited multiple times, the traversal time increases exponentially." — [Compose phases](https://developer.android.com/develop/ui/compose/phases).
- Backwards writes: `onSizeChanged` → write state → read in a layout modifier causes a multi-frame loop and a visibly wrong first frame; phases never go backwards in one frame — [Compose phases](https://developer.android.com/develop/ui/compose/phases).

### Inferences
- **Not in our plan, high value**: tag each reactive subscription with the phase that read it (build, measure, place, paint, composite-property). A signal write then sets the minimal dirty bit: build-read → rebuild component; measure-read → `NeedsLayout` on that node; place-read → reposition without re-measure; paint-read → re-record that chunk; property-read (opacity, transform, scroll offset) → write property table only. This directly realizes AGENTS.md "only what depends on a change is rebuilt, laid out and repainted" below component granularity. Expose closure-taking style setters (`offset(|| …)`, `opacity(|| …)`, `draw(|cx| …)`) analogous to Compose lambda modifiers.
- Detect backwards writes: in debug builds, panic or warn when a signal read in build/layout is written during layout/paint of the same frame (Compose documents the pattern; we can enforce it).
- Separate "layout position" from "animated offset/scale/opacity" fields on every node (RenderNode static vs transient). Animations write only the transient fields, so ending an animation never needs the start value and never dirties layout.
- Opacity fast path: if a group's chunks do not overlap (common: a single card background + text), multiply alpha into instances and skip the offscreen layer. Overlap test can be conservative (bounding-box overlap among chunk rects).
- Compose's intrinsic policy (intrinsics allowed as a separate, cached query; measuring a child twice is forbidden) matches Flutter's. Taffy does call child measure multiple times (min/max-content probes); our relayout-boundary cache must memoize those probes per node or grid/flex-heavy UIs go superlinear.

### Gaps
- Android RenderThread / `RenderNodeAnimator` (property animations run on RenderThread, e.g. ripples) and the HWUI architecture page: the source.android.com URL I tried returns 404; not verified this session.
- Compose `graphicsLayer` reference and Modifier.Node invalidation APIs (`invalidateDraw`, `invalidateMeasurement`, `invalidatePlacement`, `invalidateLayer`) not fetched; believed to mirror the phases above.

## Off-main-thread animation in a single-process Rust app

### Takeaway
Every production system that animates "off the main thread" does so only for properties that do not need layout or paint (transform, opacity, scroll offset, some clips), by mutating a retained property structure owned by another thread (Chromium compositor thread, Android RenderThread/RenderNode properties, Flutter layer properties). With property tables in place, a Rust render thread can own the scene and tick those animations itself.

### Cited Findings
- Chromium: compositor ticks animations by mutating property trees; layout/pre-paint/paint can be skipped so such animations "can be run entirely on the compositor thread and skip the main thread"; main thread runs up to commit, which "copies property trees and the display list to the compositor thread" — [RenderingNG architecture](https://developer.chrome.com/docs/chromium/renderingng-architecture).
- Chromium's browser process "combines the main and compositor threads into one render and compositing thread, since it has no long main-thread tasks" — [RenderingNG architecture](https://developer.chrome.com/docs/chromium/renderingng-architecture).
- Android: properties change without re-recording display lists — [RenderNode](https://developer.android.com/reference/android/graphics/RenderNode); Flutter: opacity updates the layer without repainting children — object.dart:3405.

### Inferences
- Recommended split: **main/UI thread** owns reactive graph, component build, Taffy layout, hit testing, accessibility tree, chunk recording, and winit event loop (macOS requires winit on main). **Render thread** owns the wgpu device/queue, retained chunk buffers, property tables, atlases, layers, and an animation list of `(table, id, curve, start_time)` it samples at its own frame time. Main sends a `Commit { chunk_updates, property_updates, animations_started/cancelled, damage }` per frame; render thread can produce frames without a commit (scroll fling, transform/opacity transitions, caret blink).
- Chromium's browser-process note is a useful precedent: if the UI thread never has long tasks, one thread is fine. Given the project already has a mailbox for cross-thread values (commit c4fb22f), a render thread is a later optimization, but the data model (property tables + commit) should be designed now so it is thread-ready.
- **Conflict with "frame latency 1"**: a pipelined main→render commit adds up to one frame of latency for anything that needs layout/paint, unless commit is synchronous (main waits for render thread to pick up the commit before handling the next event batch). Only compositor-only changes (scroll, property animations) get the latency benefit. Decide explicitly; Chromium accepts the pipelining.
- Hit testing must use the same scroll offsets the user sees: if the render thread advances scroll, it must publish the current offset back (atomic per scroll node) before main hit-tests the next pointer event.

### Gaps
- Apple Core Animation render server (implicit animations committed in CATransactions and interpolated out-of-process) and SwiftUI's rendering path: no primary source fetched this session (WWDC "Explore UI animation hitches and the render loop", 2021, is the expected source).

## Frame pacing and latency on desktop (winit + wgpu)

### Takeaway
In wgpu 30, `desired_maximum_frame_latency` maps to DXGI `SetMaximumFrameLatency` (with a waitable object), Vulkan image count = latency+1, and Metal `maximumDrawableCount` = latency+1; the project currently sets 2, which conflicts with the planned latency 1.

### Cited Findings
- wgpu docs: Vulkan swapchain image count = `desired_maximum_frame_latency + 1`; DX12 calls `IDXGISwapChain2::SetMaximumFrameLatency`; Metal sets `CAMetalLayer.maximumDrawableCount` to latency+1; OpenGL ignores it; "DX12 + Mailbox: Limits framerate to desired_maximum_frame_latency * Monitor Hz"; "Vulkan/Metal + Mailbox: If this is set to 2, limits framerate to 2 * Monitor Hz" — `references/wgpu/wgpu-types/src/surface.rs:856-866` ([wgpu repo](https://github.com/gfx-rs/wgpu)).
- wgpu DX12 creates swapchains with `DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT` and obtains `GetFrameLatencyWaitableObject` — `references/wgpu/wgpu-hal/src/dx12/mod.rs:1385, 1588-1595`.
- wgpu Metal backend reads `presentsWithTransaction` from the layer — `references/wgpu/wgpu-hal/src/metal/surface.rs:424`.
- shadcn-rs currently configures `present_mode: AutoVsync, desired_maximum_frame_latency: 2`, surface `usage: RENDER_ATTACHMENT` — `/Users/firegroup/projects/shadcn-rs/crates/gui/src/gpu/mod.rs:226-232`.
- Flutter and Chromium both drive the frame from a vsync/BeginFrame signal and run animation ticks first in the frame (Flutter `transientCallbacks` before `persistentCallbacks`, scheduler/binding.dart:162-200; Chromium "Animate" stage first) — [RenderingNG architecture](https://developer.chrome.com/docs/chromium/renderingng-architecture).

### Inferences
- Change the config to `desired_maximum_frame_latency: 1` when implementing the plan, and keep `Fifo/AutoVsync` (Mailbox with latency 1 caps at monitor Hz on DX12 per the doc, so no gain). On Metal this yields `maximumDrawableCount = 2`, the minimum CAMetalLayer accepts.
- Sample animation time from the predicted present time (vsync target), not `Instant::now()` at frame start, so motion stays even when frame work varies; winit does not expose vsync timestamps, so this needs platform hooks (CVDisplayLink/CADisplayLink on macOS, DXGI frame statistics, Wayland presentation-time).
- Measure input-to-photon roughly with event timestamp → `queue.submit` → present timestamps in the existing devtools (commit b38e436 added CLI debugging), and only then decide on render-thread work.

### Gaps
- Not verified with primary sources this session: CADisplayLink on macOS 14+ (`NSView.displayLink`), ProMotion `preferredFrameRateRange`, Wayland `wp_presentation` / `wp_fifo_v1` / `wp_commit_timing_v1`, winit's `pre_present_notify` and Wayland frame-callback throttling, and whether `presentsWithTransaction` should be enabled during live resize (Apple's documentation page returned no body text; the commonly cited pattern is commit → `waitUntilScheduled` → `drawable.present()`, unverified).

## Damage and partial present: what wgpu offers today

### Takeaway
Released wgpu 30.0.2 (2026-11-12) has no public damage API; `Queue::present_with_damage` is only in wgpu's Unreleased changelog and is merely a compositor hint on Vulkan (`VK_KHR_incremental_present`) and EGL (`swap_buffers_with_damage`), ignored on Metal and DX12. There is no buffer-age query, so our plan's persistent canvas texture (full copy to the swapchain each frame, scissored redraw into the canvas) is the right design.

### Cited Findings
- Unreleased CHANGELOG: "Add `Queue::present_with_damage`, which takes the regions that changed since the last present as a hint for the compositor. Implemented for Vulkan (`VK_KHR_incremental_present`) and EGL (`EGL_KHR_swap_buffers_with_damage` / `EGL_EXT_swap_buffers_with_damage`); ignored elsewhere." (PR #10152); `hal::Queue::present` gained `damage_rects` — `references/wgpu/CHANGELOG.md:179, 265` (section "## Unreleased" at line 43; latest release v30.0.2 2026-11-12 at line 450) — [wgpu CHANGELOG](https://github.com/gfx-rs/wgpu/blob/trunk/CHANGELOG.md).
- Metal and DX12 hal present ignore damage (`_damage_rects`) — `references/wgpu/wgpu-hal/src/metal/mod.rs:853`, `dx12/mod.rs:1743`; Vulkan uses it only if `incremental_present` is supported — `vulkan/swapchain/native.rs:663`.
- No `buffer_age` / `EGL_EXT_buffer_age` usage anywhere in wgpu-hal (grep, same commit).
- Historical: iced's 2020 damage-tracking issue was blocked on wgpu lacking Vulkan present regions (wgpu #682) — [iced issue #367 via goodfirstissue](https://www.goodfirstissue.org/iced-rs/iced/issues/367). Firefox WebRender saw multiple partial-present glitches on Linux EGL/X11 and NVIDIA after suspend/resume, and kept partial present behind non-default prefs in places — [Bugzilla 1743051](https://bugzilla.mozilla.org/show_bug.cgi?id=1743051), [Bugzilla 1677892](https://bugzilla.mozilla.org/show_bug.cgi?id=1677892).

### Inferences
- Plan is consistent: redraw only damaged regions into a persistent canvas texture (scissor), then copy/blit the full canvas to the swapchain texture each frame. Swapchain contents must be treated as undefined each frame since there is no buffer age.
- Required change: copying with `copy_texture_to_texture` needs the surface `usage` to include `COPY_DST` (currently only `RENDER_ATTACHMENT` in gpu/mod.rs:227) and support varies per backend; a fullscreen textured-triangle blit avoids that dependency.
- When wgpu ships `present_with_damage` (next major after 30), pass the frame's damage union to it; on Vulkan/Wayland and EGL it lets the system compositor skip work, nothing else changes. Keep damage as a short list of rects (merge when count > ~8), since it then doubles as the present hint.
- Damage must include property-table changes: moving a transform/scroll node damages old ∪ new bounds of all chunks under it. Chromium avoids re-rastering on scroll by moving tiles; our equivalent for big scroll containers would be a per-scroller offscreen layer (tile cache) promoted only while scrolling, otherwise scroll damages the whole scroll viewport.

### Gaps
- DXGI `Present1` dirty rects/scroll rect and CAMetalLayer partial update: wgpu does not expose them (DX12/Metal ignore damage); no primary Apple/Microsoft docs fetched to confirm OS-level constraints.
- Wayland `wl_surface.damage_buffer` usage by wgpu's Vulkan WSI under `VK_KHR_incremental_present` depends on the Mesa/driver WSI; not verified.
