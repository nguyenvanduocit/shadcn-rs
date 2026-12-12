# What a node looks like and where it is hit: shapes, fills and user shaders (2026-12-12)

Issues #1042 (SHAPE-PATH) and #1043 (PAINT-FILL), owner ARCHITECT. The user (2026-12-12) asked that people be able
to render what we do not ship, "fancy or crazy" things such as a triangular button or a gradient button, and to
"research deeply, do it long-term, make it 100x better". This note holds the peer evidence. The decision is in
[ADR-0053](adr/0053-a-node-has-one-shape-and-any-fill.md).

The method follows AGENTS.md: the three or four closest peers read in depth (Flutter with Impeller, Jetpack Compose
with the Android framework, Skia Graphite and Ganesh, Chromium Blink), with others skimmed for contrast (Rive,
Vello, Makepad, Godot, HarfBuzz hb-gpu). The note records where each peer breaks. Nothing was built or measured
here. Every target below is a measurement the ADR assigns to a task.

## 1. Where we stand

- `Shape` is a closed, `Copy` enum: `Rect`, `Rounded`, `Stadium`, `Superellipse`
  (`crates/gui/src/shape.rs:22-41`). Background, border, ring, shadow, clip and hit all read it. Each one evaluates
  the box's signed distance on its own side: `rrect_sdf` and `shape_sdf` in `crates/gui/src/gpu/common.wgsl:25-110`,
  `clip_entry_cov` at `:179`, and on the CPU `Shape::contains` and `takes_pointer`
  (`crates/gui/src/shape.rs:231-268`) plus `corners_contain` (`:271`).
- Hit testing runs in two phases. An STR-packed R-tree per transform space (`crates/gui/src/clip.rs:650-700`) feeds
  an exact narrow phase, `HitView::takes` (`clip.rs:529-552`). The narrow phase undoes every transform, tests the
  shape with slop, then walks the clip chain and requires at least half of the pixel's coverage, using the same
  coverage formula the shader uses (`clip.rs:1-13`). The compositor's `Hit` carries a `Shape` by value
  (`crates/gui/src/compositor/mod.rs:185-200`). Because hit and paint already share one rule, a new shape kind only
  has to extend that rule. It must not fork it.
- Paint items that a shape drives (`RoundedRect`, `Band`, `Superellipse`, `Shadow`, `Gradient`, `Image`, `Backdrop`,
  `Blended`) all take a box, radii and a curve (`crates/gui/src/scene.rs:640-760`). None takes a path. `Item::Path`
  (`scene.rs` near `:785`) exists for figures and is drawn by our exact-area compute rasterizer
  (`crates/gui/src/gpu/path.rs:1-15`, ADR-0017). Its coverage and clip product have open defects
  ([ADR-0031](adr/0031-path-coverage-is-the-area-of-the-filled-and-clipped-region.md)).
- Fill: `scene::Gradient` is `Solid | Linear` (`scene.rs:948-960`). Stops are mixed in OKLab with premultiplied alpha
  (`crates/gui/src/gpu/common.wgsl:289-298`, `crates/gui/src/gpu/stops.wgsl`). There is no dithering anywhere in
  `gpu/`, and the surface is 8-bit sRGB only (`docs/m10/research-gpu-peers-C-pixels.md:169-186`).
  `BackgroundImage` holds only a `LinearGradient` (`crates/gui/src/style.rs:710-760`).
- Escape hatches: `Picture` (`crates/gui/src/chunk/mod.rs:308-320`) gives scene items in paint space. `ChunkKind`
  (`chunk/mod.rs:393-411`) gives user wgpu pipelines whose `pipelines()` are built when the renderer is made, from a
  process-wide registry filled before `run` (`crates/gui/src/chunk/runtime.rs:405-421`, `:895-915`). ADR-0016
  promised that every pipeline is built at startup. This gives us, for free, the rule Impeller had to fight for
  (section 2.1).
- We already own a banded curve encoder and coverage shader: Slug, ported from hb-gpu
  (`crates/gui/src/gpu/slug.rs:1-30`, `slug.wgsl`). hb-gpu also ships linear, radial and sweep gradient evaluation in
  WGSL, clipped by the same bands (`references/harfbuzz/src/hb-gpu-paint-fragment.wgsl:50-170`), and a cubic to
  quadratic converter (`references/harfbuzz/src/hb-gpu-cu2qu.hh`, used at `hb-gpu-draw.cc:141-175`).
- A lost device is rebuilt on the same surface and the committed scene is redrawn whole
  (`crates/gui/src/compositor/thread.rs:10-18`, `crates/gui/src/gpu/mod.rs:1365-1375`).

## 2. Peers, and where they break

### 2.1 Flutter (framework, Skia and Impeller)

**Shapes.** `ShapeBorder` (`references/flutter/packages/flutter/lib/src/painting/borders.dart:367`) is the
extension point. A subclass implements `getOuterPath(rect)` (`:542`), `getInnerPath(rect)` (`:563`), `paint`,
`scale`, and optionally `lerpFrom`/`lerpTo`. It may add `paintInterior` plus `preferPaintInterior` as a fast path,
which must "render the same pixels" as `drawPath` (`:586-659`). The library cannot check that promise.

Where it breaks:
- **Hit testing does not follow the shape unless you clip separately, and even then only sometimes.**
  `RenderClipRRect.hitTest` tests the rounded rectangle only `if (_clipper != null)`. With a plain `borderRadius`,
  the corners outside the curve still take the pointer
  (`references/flutter/packages/flutter/lib/src/rendering/proxy_box.dart:1737-1746`). `RenderClipPath`
  (`:2012-2021`) and `RenderPhysicalShape` (`:2298-2306`) follow the same pattern. `RenderClipRSuperellipse` tests
  only `_clip!.outerRect`, so a superellipse button is hit as its bounding box (`:1843-1852`). Paint and hit are
  two paths to one judgement (our failure class 26), and the second one drifted.
- **One shape is declared in several places.** A shaped Material button needs the shape on `Material`/`Ink`, again
  on `InkWell.customBorder` so the splash is clipped. The doc says "If this is null, the ink response will not clip
  its content" (`references/flutter/packages/flutter/lib/src/material/ink_well.dart:504-507`). It needs the shape a
  third time on a `ClipPath(clipper: ShapeBorderClipper(...))` (`proxy_box.dart:1460`) to stop corner hits, and
  focus highlight is painted only by widgets that pass the shape along.
- **Morphing snaps.** `ShapeBorder.lerp` tries four lerp directions, then returns `t < 0.5 ? a : b`
  (`borders.dart:514-521`). Any two shapes not written to know each other jump at the midpoint.
- **Borders need a user-supplied inner path.** `getInnerPath` exists because the engine cannot offset a path. Each
  shape author does geometric offsetting by hand.

**User shaders.** `FragmentProgram.fromAsset` returns a `Future`, so a shader cannot be used on the first frame
without async plumbing (`references/flutter/engine/src/flutter/lib/ui/painting.dart:5417-5463`). Uniforms are set
by float index (`setFloat(index, …)`, now deprecated in favour of by-name setters). The caller premultiplies
colours by hand (`painting.dart:6040-6085`). Nothing ties the Dart-side layout to the shader's declaration until
runtime.

**Shader jank, the failure report.** Under Skia, "When Skia first sees a certain type of draw operation on the GPU,
it needs to compile the corresponding shader. The compilation can be slow (20ms-200ms)", and warm-up "needs to be
run on each individual device … It can't be pre-computed"
(`references/flutter/packages/flutter/lib/src/painting/shader_warm_up.dart:11-41`). Impeller's answer is "All shader
compilation and reflection is performed offline at build time. All pipeline state objects are built upfront"
(`references/flutter/engine/src/flutter/impeller/README.md:17-20`, offline pipeline `:123-146`). **Runtime effects
are the exception, and they still stall.** `RuntimeEffectContents::BootstrapShader` warms only the default
`ContentContextOptions` (`references/flutter/engine/src/flutter/impeller/entity/contents/runtime_effect_contents.cc:149-158`).
`RegisterShader` blocks on `future.get()` while the backend library compiles the function (`:180-196`). `Render`
creates any other options variant (blend mode, stencil, sample count) with `CreatePipeline(…, /*async=*/false)` on
first draw (`:357-366`). So a user shader under a new blend mode or inside a clip still compiles on the frame path.

### 2.2 Jetpack Compose and the Android framework

**Shapes.** `Shape.createOutline(size, layoutDirection, density)`
(`references/androidx/compose/ui/ui-graphics/src/commonMain/kotlin/androidx/compose/ui/graphics/Shape.kt:26-40`)
returns a sealed `Outline`: `Rectangle | Rounded | Generic(path)` (`.../graphics/Outline.kt:38-104`). The size is an
input, so the shape is resolved against the laid-out box. We adopt that rule.

Where it breaks:
- **Pointer input follows the outline only through a clipping layer.** `withinLayerBounds` consults
  `layer.isInLayer` only when the coordinator `isClipping`. Otherwise `isPointerInBounds` is the measured rectangle
  (`references/androidx/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/node/NodeCoordinator.kt:1467-1483`).
  As a result, `Modifier.clickable().background(shape)` is hit as a rectangle, while
  `Modifier.clip(shape).clickable()` is hit as the shape. Modifier order is a hit-testing footgun.
- **Path outlines were convex-only for years.** `Outline.setConvexPath` carried the restriction until API 29 and was
  misnamed until API 30 (`references/android-frameworks-base/graphics/java/android/graphics/Outline.java:276-292`).
  Platform shadows and clipping were built for convex shapes.
- **Morph rebuilds a path on the UI thread on each frame whose progress changed, and handles only polygons.**
  `MorphPolygonShape` takes two `PolygonShape`s. It returns the cached `lastOutline` when progress is unchanged
  (`MorphPolygonShape.kt:94`) and the cached endpoint outlines at rest (`:85-93`). On every frame of a running morph it
  calls `morph.asComposePath(p, path, …)` and wraps the result in a new `Outline.Generic` (`:96-99`). It warns "Create
  a separate instance for each morphing element"
  (`references/androidx/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/shape/MorphPolygonShape.kt:31-100`).
  An unchanged Compose shape therefore costs nothing. The cost is per animated frame, on the UI thread. Arbitrary
  outlines (a cubic blob, a shape with a hole) cannot morph.
- **Shader brushes are re-created when the size changes.** `ShaderBrush.createShader(size)` is cached by
  `createdSize` only (`.../graphics/Brush.kt:829-862`).

### 2.3 Skia (Graphite and Ganesh)

Only `src/gpu` is in `references/skia`. The core shader and path code is not.

- **Analytic shadows and blurs cover rect, rrect and circle only.** Graphite's `AnalyticBlurMask` has exactly
  `kRect, kRRect, kCircle` (`references/skia/src/gpu/graphite/geom/AnalyticBlurMask.h:28-38`). Ganesh has a dedicated
  `ShadowRRectOp` (`references/skia/src/gpu/ganesh/ops/ShadowRRectOp.h`). Any other path falls back to rasterizing
  a mask and blurring it.
- **Clips: analytic where possible, otherwise depth or an atlas mask.** `can_apply_analytic_clip` handles simple
  shapes (`references/skia/src/gpu/graphite/ClipStack.cpp:1664`). The rest become depth-only draws or a coverage mask
  in the clip atlas, keyed by the clip stack's generation id (`ClipStack.cpp:1853-1889`).
- **Precompilation is combinatorial and left to the app.** `Precompile(context, paintOptions, drawTypes, …)` needs
  the client to enumerate paint options, draw types and render-pass descriptions. It skips renderers whose
  depth/stencil/MSAA needs do not match, with TODOs about mismatches
  (`references/skia/src/gpu/graphite/PublicPrecompile.cpp:105-140`). Anything not enumerated compiles on first use.
- **Dither is scaled to the target bit depth**: 1/255 for 8-bit, 1/1023 for 10-bit, and so on
  (`references/skia/src/gpu/DitherUtils.cpp:14-60`).

### 2.4 Chromium (Blink)

- **clip-path hit testing is exact. A `shape()` clip path is rebuilt on every hit query.** For a
  `ShapeClipPathOperation`, `ClipPathClipper::HitTest` builds the path with `GetPathWithObjectZoom` and intersects the
  location on each call (`references/chromium/third_party/blink/renderer/core/paint/clip_path_clipper.cc:505-509`).
  A geometry-box clip is tested directly as a rounded box (`:510-513`), and an SVG `<clipPath>` reference goes through
  `HitTestClipContent` (`:514-530`).
- **Path boolean operations are quadratic, so Blink caps them.** "Skia Path ops can have O(N^2) behavior
  (skbug.com/350478860)", `kMaxVerbs = 500` (`clip_path_clipper.cc:605-614`).
- **clip-path animation has many fallbacks to the main thread**, each a TODO under crbug.com/454365238
  (`clip_path_clipper.cc:214-225`, `:686-700`).
- **CSS gives a shape to clipping only, not to the box.** `clip-path` clips the element's own `box-shadow` and
  `outline` away (CSS Masking 1, "clip-path" applies to all painting). A triangular button therefore loses its
  shadow and focus ring. Authors work around it with `filter: drop-shadow`, which blurs the layer on every repaint.
- **Gradients.** Blink maps every CSS interpolation space onto Skia's `SkGradient::Interpolation`, including OKLab
  and OKLCH with gamut mapping, hue methods and premultiplied interpolation
  (`references/chromium/third_party/blink/renderer/platform/graphics/gradient.cc:215-290`). Gradients are always
  dithered ("Legacy behavior", `:361-362`). The conic gradient is a Skia sweep rotated by −90°
  (`gradient.cc:479-530`). The ramp is sampled once at the pixel centre, so hard stops, repeating gradients and the
  conic seam alias. That last point is an inference from the point-sampled shader construction in `gradient.cc`.
  Skia's shader source is not in `references/`.

### 2.5 Contrast: Rive, Vello, Makepad, Godot, hb-gpu

- **Rive** feathers any path analytically, by Gaussian-convolved polar segments
  (`references/rive-runtime/renderer/include/rive/renderer/gpu.hpp:72-79`). One PowerVR driver corrupted pixel-local
  storage on complex feathers, which forced an opt-in atlas path (`gpu.hpp:160-166`). Its pipeline manager compiles
  specialized shaders asynchronously and draws with a synchronously built **ubershader** in the meantime
  (`references/rive-runtime/renderer/include/rive/renderer/async_pipeline_manager.hpp:96-129`,
  `shader_compilation_mode.hpp:9-17`). This is the proven rule for engine-owned variants. It cannot cover user code,
  because user code is not in the ubershader.
- **Vello** bakes each gradient into a 512-sample ramp of packed 8-bit `u32` colours
  (`references/vello/research/vello_encoding/src/ramp_cache.rs:12`, `make_ramp` at `:118-140`). That quantizes the
  ramp before the colour space or the target is known, and it does not dither.
- **Makepad** is shader-first: every widget is a pixel shader with an SDF library, including Evan Wallace's
  rounded-box shadow (`references/makepad/draw/src/shader/sdf.rs:9-40`). Hit testing, however, is the rectangle
  plus an inset (`references/makepad/platform/src/event/finger.rs:501-510`). A round Makepad button is hit as a
  square.
- **Godot** 2D canvas shaders wait for compilation. `ubershader_iterations = 1` and
  `wait_for_compilation = … || ubershader_iterations == 1`
  (`references/godot/servers/rendering/renderer_rd/renderer_canvas_render_rd.cpp:473-505`), so the first draw of a
  `CanvasItem` shader blocks.
- **hb-gpu** evaluates linear, radial (two-point conical) and sweep gradients with pad, repeat and reflect, clipped
  by Slug coverage, all in WGSL (`references/harfbuzz/src/hb-gpu-paint-fragment.wgsl:50-170`). This is directly
  portable prior art for the three CSS gradient kinds on our existing Slug path. It too samples at the pixel centre.

## 3. Rules adopted from prior art (solved sub-problems)

| Sub-problem | Adopted rule | Source |
|---|---|---|
| Shape against the box | The shape is resolved from the laid-out size and direction, after layout, before paint. It never changes layout. | Compose `Shape.createOutline` (`Shape.kt:35`), Flutter `getOuterPath(rect)` |
| Exact hit on a path | The fill predicate at the point, after undoing transforms. ADR-0053 r2 extends it to "the painted coverage times the clip chain's kept coverage ≥ ½", which our `takes` already applies to clips | Blink `ClipPathClipper::HitTest` (`clip_path_clipper.cc:505-509`); our `HitView::takes` (`clip.rs:529-552`) |
| Fill rule resolved before distance queries | Boolean union of the flattened contours on an integer grid (Bentley–Ottmann intersection, Vatti winding classification), so winding is only 0 or 1 and every remaining edge separates inside from outside | Clipper's integer-coordinate robustness argument; our path rasterizer's `FIX` grid (`crates/gui/src/gpu/path.rs:61`). Blink caps Skia's quadratic path ops (`clip_path_clipper.cc:605-614`) |
| Band layout for per-pixel queries | Horizontal and vertical bands with an epsilon-widened band range. ADR-0053 r2 bands line segments, not quadratics | Slug paper; hb-gpu (`hb-gpu-draw.cc:141-175`, `hb-gpu-cu2qu.hh`); our `gpu/slug.rs:21-25` |
| Gradients | CSS Images 4 geometry for linear, radial and conic; interpolation-space list and hue methods as Blink maps them (`gradient.cc:215-290`); premultiplied by default; pad, repeat, reflect as hb-gpu (`hb-gpu-paint-fragment.wgsl:50-60`) | CSS Images 3/4, Blink, hb-gpu |
| Dither | Amplitude one code value of the target's bit depth, none on float targets | Skia `DitherRangeForConfig` (`DitherUtils.cpp:14-60`) |
| Shadows on non-box shapes | A mask of the shape blurred by a true Gaussian, cached until the shape changes | Graphite (`AnalyticBlurMask.h:28-38` covers only boxes; the rest use masks); Rive's atlas fallback (`gpu.hpp:160-166`) |
| Shader compile | All pipelines built before the first frame, as Impeller does for its own shaders (`impeller/README.md:17-20`). Our ADR-0016 already does this for built-ins and `ChunkKind` (`chunk/runtime.rs:895-915`). | Impeller |
| Polygon morph | Feature-matched cubic interpolation between two rounded polygons, a single cached match per pair | androidx graphics-shapes via `MorphPolygonShape.kt:31-100` |
| Device loss | Rebuild the device and redraw the committed scene | ours (`compositor/thread.rs:10-18`), Chromium GPU process recovery |

## 4. Gaps no peer closes (where we invent)

1. **One resolved shape that every consumer reads, hit included, with no opt-in.** Flutter needs three to four
   declarations and still mis-hits superellipses. Compose depends on modifier order. Makepad and CSS never let the
   shape reach hit testing, shadow or ring together.
2. **Offsets without a user-supplied inner path.** Border, ring, spread, inset shadow and hit slop on an arbitrary
   outline all derive from one signed distance to the boundary of the filled region. That boundary is normalized
   first, so overlapping or self-intersecting contours leave no buried edges. The distance is exact up to a reach
   carried in the cache key. No peer gives the shape author this for free. Flutter makes them write
   `getInnerPath`. Chromium has no way to put a ring on a clip-path.
3. **A user shader that never compiles after the first present.** Impeller and Graphite still compile per options
   variant. Our template keeps clip, coverage, opacity and blend inside the shader, so each user shader has exactly
   one pipeline per target format, built before the first present. An unregistered shader draws a fallback for the
   whole session, so readiness is never a replay input. The zero-stall claim covers macOS Metal and the fixed draw
   state only, until the other configurations are measured.
4. **Time-driven fills that cost the UI thread nothing and the idle frame nothing.** The time uniform is written by
   the render thread. Damage is the running node's region. A paused fill leaves no damage.
5. **Morph between any two outlines, off the UI thread, with hit testing following the presented frame.** Contours
   are matched by assignment. A contour with no partner, such as the hole of a disk becoming a ring, grows from its
   centroid, so both endpoints are exact.
6. **Gradients filtered over the pixel's two-dimensional footprint.** Hard stops, repeating gradients and the conic
   seam get exact area weights from the second antiderivative over the pixel square, with no aliasing. A
   one-dimensional `fwidth(t)` integration is wrong: it gives 1/4 where the area is 1/8 (ADR-0053 r2 §4.1).
   Gradients are also **dithered deterministically** and **interpolated in a chosen space with HDR stops**.
7. **Typed uniforms from a single declaration**, so the Rust struct and the WGSL struct cannot disagree.

## 5. Targets beyond the peers

The user asked for "100x". This table claims no multiplier over any peer, per the EXTEND-ADR r2 binding decision 6.
A multiplier would need a measurement of the peer on the identical fixture, and none was taken. Each row instead
gives two things:

- the peer's behaviour as read from its source, with file:line;
- our absolute target and how it is measured.

Where the peer number is a stall and our target is zero, the gap needs no multiplier. Bench timings are recorded,
not gated, until RELEASE (D114).

| # | Axis | Best peer today (evidence) | Our target | How measured |
|---|---|---|---|---|
| T1 | First-use stall of a user shader | Skia compiles a shader when it first meets a kind of draw operation, "20ms-200ms" (`shader_warm_up.dart:11-15`; this is about Skia's own draw-op shaders, not user shaders). Impeller builds runtime-effect pipelines for non-default options synchronously on first draw (`runtime_effect_contents.cc:357-366`). Godot's canvas waits for compilation (`renderer_canvas_render_rd.cpp:476`, `:495`) | **No pipeline, shader module or bind group layout created after the first present, on any thread.** First-use frames meet their deadline on macOS Metal with the fixed draw state (other configurations not claimed). Total startup latency and per-shader cost recorded, with a per-shader target of ≤ 3 ms | `Drawn::pipelines_made` in `FILL-MEASURE` (0 after the first present). Live check `shader_first_frame_check`: 20 shaders, real click, present timestamps, which also catches a driver-deferred compile |
| T2 | Cost of an unchanged custom shape per frame | Compose caches: an unchanged morph returns `lastOutline` (`MorphPolygonShape.kt:94`). It rebuilds the path on the UI thread on every frame whose progress changed (`:96-99`). Blink rebuilds a `shape()` clip path on every hit query (`clip_path_clipper.cc:505-509`) | **0** encodes, 0 bytes uploaded, no submit, 0 hit-path rebuilds while unchanged. **0 UI-thread work** per animated frame | `SHAPE-MEASURE`: 1000 triangle buttons. A steady frame has `encoded = 0`, `uploaded = 0`, `submitted = false`; `setups`, `unmounts` and `bindings` do not rise |
| T3 | Hit-test agreement with paint | Flutter tests only the bounding rect for rrect and path clips without a custom clipper, and for any superellipse (`proxy_box.dart:1737-1746`, `:1843-1852`, `:2012-2021`). Compose hits the rectangle unless a clipping layer comes first (`NodeCoordinator.kt:1467-1483`). Makepad is rectangle-only (`finger.rs:501-510`) | **0 disagreements** between `hit` and the GPU's written `A·K` (area coverage times clip-kept coverage) at ≥ ½, asserted separately for isolated fills, composed clips and explicit hit areas, over 10⁶ seeded points per run, for points more than 1/128 px plus the flattening bound from any edge | `SHAPE-GEN` (oracle: marching squares on the f64 fill predicate) and the GPU readback referee (class 55) |
| T4 | Hit-test cost, N custom-shaped nodes | Blink rebuilds a `shape()` clip path for each query (`clip_path_clipper.cc:505-509`). Flutter's `RenderClipPath.hitTest` runs `Path.contains` on its clip (`proxy_box.dart:2012-2021`) | p99 ≤ 2 µs per query at 100 000 outline nodes, with the narrow phase limited to one band's segments | `hit_outline` bench (recorded); R-tree visits counted in `HitView::walks` |
| T5 | Shadow on an arbitrary shape | Skia is analytic only for rect, rrect and circle (`AnalyticBlurMask.h:28-38`); CSS clips the shadow away under `clip-path`; `drop-shadow` re-blurs on every repaint | An exact Gaussian on any outline, spread as a Euclidean offset (CSS Shapes `shape-margin`), inset shadows; **0 GPU work when unchanged**; a re-blur only on change | `SHAPE-MEASURE` steady frame; a shadow referee (f64 convolution of the oracle mask) ≤ 2 code values |
| T6 | Gradient quality | Vello quantizes to 512 8-bit samples (`ramp_cache.rs:12`); Chrome dithers (`gradient.cc:361-362`) but point-samples hard stops; we do not dither (`research-gpu-peers-C-pixels.md:173`) | ≤ 1 code value from an f64 CSS oracle away from stops; hard stops against an exact-area oracle (f64 clipping of the pixel by the linear strip, conic wedge or radial annulus, so no sample sits on a discontinuity): within 1 code value for linear (including the t = x + y, stop 1.5 fixture whose white area is exactly 1/8), and within 2 for radial and conic, including the seam, at ≥ 4 px from the centre; deterministic dither (two runs bit-identical); HDR stops above 1.0 on float targets | `FILL-GEN` referee; verdict on chatcn's gradient previews |
| T7 | Shape morph | Flutter returns `t < 0.5 ? a : b` for pairs that do not lerp (`borders.dart:514-521`). Compose morphs polygons only, rebuilding on the UI thread each frame (`MorphPolygonShape.kt:31-100`) | Any two shapes, continuous in t and endpoint-exact, with holes growing from their centroid; **0 UI-thread work per morph frame**; render-thread re-encode ≤ 20 µs at 64 curves (measured above that); edge blob ≤ 4 KB per frame at 64 curves; ≤ 2 shadow atlas entries per morphing node | `SHAPE-MEASURE` morph phase; morph bench at 64, 256 and 1024 curves; `SHAPE-GEN` continuity check (class 56) |
| T8 | APIs for a triangular, radial-gradient, shader-hover button | Flutter: `ShapeBorder` subclass, `ShapeDecoration`/`Material`, `InkWell.customBorder`, `ClipPath` + `ShapeBorderClipper`, `FragmentProgram.fromAsset` (a Future), `FragmentShader` setters, `AnimationController`, a `CustomPainter` or `ShaderMask`, plus a focus-highlight shape: 8 or more | **3 new concepts** (`Outline`, `Fill`, `Shader` with `uniforms!`), 25 lines, focus, ring, shadow, hit and a11y automatic | The code in ADR-0053 §7, compiled as a doc test when built |
| T9 | Determinism of shader output | Not promised by any peer | Bit-identical pixels for one build, adapter and driver; records equal to a cold rebuild everywhere; built-in fills within 1 code value across Metal and lavapipe; user shaders within WGSL's accuracy bounds | Cold check (`GUI_COLD_CHECK=1`); a capture run twice; the cross-backend check runs at RELEASE only (D302) |

## 6. Failure classes this work touches

Existing classes ([failure classes](failure-classes.md)): 1 (a user `OutlineSource::path` or uniform closure
panics), 5 (`PartialEq` on an outline with NaN), 11 (the hit referee must not reuse the bands), 13 (growth of
outline blobs and shadow masks), 17 (pipelines per renderer and window), 26 (paint, hit, ring and a11y each
re-deriving the shape), 31 (a morph at rest must pick the same path as the plain target shape), 36 (a shape
resolved at another size than the presented frame during a live resize), 39 (shader time read on another clock's
epoch), 44 (a hit point snapped to the `FIX` grid before the distance test), and 46 (masks aged in frames on a
path that stops drawing).

Class 48 was taken by TELEMETRY-DATA-LOSS (`docs/failure-classes.md:292`). ADR-0052 takes 49–53, and ADR-0053 takes 54–56.
Any further class from either ADR starts at 57. These numbers are provisional. They are assigned in
`docs/failure-classes.md` at acceptance and shift if the register has moved by then.

Proposed new classes, defined in ADR-0053 §9:
- **54.** A pipeline made after the first present. The scope is pipelines, shader modules and bind group layouts.
  First-draw blob and mask work is measured separately.
- **55.** An edge judged in two precisions.
- **56.** A transition that snaps where its kinds differ.

## 7. Verdict exposure

- shadcn upstream: radial and conic gradients appear in 1 site-chrome file (`references/shadcn-ui/apps/v4/components/block-viewer.tsx`)
  and in no registry demo. The shadcn verdict should not move, except for dithering (±1 code value on gradients),
  which moves toward Chrome because Chrome dithers.
- chatcn: 66 of 3478 previews use `radial-gradient(` or `conic-gradient(` (320 and 134 occurrences). Those are
  gains. `clip-path` appears in 253 files, but almost all of it is `inset(50%)` (sr-only) or an inset reveal, which
  are rectangles.
- Hard-stop antialiasing is a deliberate improvement over Chrome. It goes in `better.tsv` with the oracle
  comparison as its evidence.
