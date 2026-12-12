# ADR-0053: A node has one shape, and any fill

**Status.** Proposed 2026-12-12 by the architect, for issues #1042 (SHAPE-PATH) and #1043 (PAINT-FILL), revised
the same day for review round 2 of EXTEND-ADR. The r1 → r2 changes are listed per issue in §14. The ADR is not
accepted. Acceptance needs four things:

- a performance-dx-lead consult on the hot paths named in §11: per-pixel outline evaluation in clip chains, outline
  normalization, total startup latency of user pipelines, and the shadow mask budget;
- the product-manager's scope call (release or post-release, D115);
- Dnnn rows recorded with `guard.py decide`;
- failure classes 54–56, which are added to `docs/failure-classes.md` only on acceptance (§9).

**Relations.**

- Extends ADR-0022 (a style is a typed value): `Shape` gains an outline variant, and `background` and
  `background_image` become `fills`.
- Extends ADR-0016's rule that every pipeline is built at startup to user shaders.
- Reuses the band layout of ADR-0017's Slug encoder.
- Hit testing changes from "shape holds the point" to one coverage-product rule (§3.4), which also changes
  HIT-INDEX-GEN's referee.
- Inherits ADR-0031's open coverage × clip product for painting and does not widen it.
- Shares the transform composition, the pure-scope fault and the logged-decision rule with ADR-0052 (§8, §9).
- The web target is ADR-0047's (§12).

Research note, with every peer citation: [research-2026-12-12-shape-paint](../research-2026-12-12-shape-paint.md).

## 1. Context

The user (2026-12-12) wants people to render what we do not ship out of the box: "a triangular button, or a gradient
button", "powerful and atomic enough", "long-term", "100x better".

Today a node's look is closed in two places.

- **Shape.** `gui::shape::Shape` is a closed `Copy` enum of boxes (`crates/gui/src/shape.rs:22-41`). A triangle drawn
  with `drawing(Picture)` inside a button is still hit-tested, clipped, shadowed and focus-ringed as a rectangle.
  Every consumer reads `Shape`, including the compositor's `Hit` (`crates/gui/src/compositor/mod.rs:185-200`).
- **Fill.** `scene::Gradient` is `Solid | Linear` (`crates/gui/src/scene.rs:948-960`). User GPU code exists only as a
  `ChunkKind` data chunk (`crates/gui/src/chunk/mod.rs:393-411`), not as the node's look.

Issue #1042: a click on a bounding-box corner outside the triangle misses the button, and the ring, shadow and clip
follow the triangle. Issue #1043: an animated user-shader fill shows no compile stall on first appearance, repaints
only itself while animating, and repaints nothing while idle.

Binding invariants (AGENTS.md):

- no redraw in a steady frame;
- a read invalidates one phase of one node;
- time only through `gui::clock`;
- no unsafe outside `crates/gui-display`;
- library code does not panic;
- ordinary wrong user code leaves the engine correct, and hostile code gets a fault that names it;
- every step equals a cold rebuild;
- WebGPU is kept.

## 2. Options considered

Shape:

- **S1, chosen.** A path variant that every consumer reads through one resolved, normalized form.
- S2. A `ShapeBorder`-style trait, called per consumer.
- S3. A separate clip-path and hit-path on top of box shapes.

Fill:

- **F1, chosen.** A closed `Fill` enum of gradient kinds plus one `Shader` variant spliced into our template.
- F2. User shaders only through `ChunkKind`.
- F3. A shader graph or DSL.

Compile:

- **C1, chosen.** Every user pipeline is built before the first present. Clip, coverage, opacity and blend stay
  inside the template, so a shader needs one pipeline per target format.
- C2. Lazy compile with a fallback draw.
- C3. Precompile combinations enumerated by the app.

§6 explains each rejection.

## 3. Decision: the shape

### 3.1 Types

```rust
// gui::shape
#[derive(Clone, Debug, PartialEq, Default)]          // no longer Copy: Outline holds an Arc
pub enum Shape {
    #[default]
    Rect,
    Rounded(Corners),
    Stadium,
    Superellipse { radii: Corners, k: f32 },
    /// Any outline, resolved against the border box after layout.
    Outline(Outline),
}

/// A user outline: immutable, shared, compared by value (as `chunk::Drawing` compares pictures).
#[derive(Clone, Debug, PartialEq)]
pub struct Outline { /* Arc<dyn Erased> + FillRule + HitArea */ }

/// What makes an outline. `path` runs in ADR-0052's pure scope (§9) on the UI thread, when the value or the box
/// size changes. It never runs per frame or in a steady frame.
pub trait OutlineSource: std::fmt::Debug + PartialEq + Send + Sync + 'static {
    /// The outline of a border box of `size` (logical px, origin at its top left) in direction `dir`.
    fn path(&self, size: Size, dir: Direction) -> crate::figure::Path;
}

impl Outline {
    pub fn new(source: impl OutlineSource) -> Self;
    pub fn path(path: Path) -> Self;                                         // fixed logical coordinates
    pub fn unit(path: Path) -> Self;                                         // [0,1]² stretched to the box
    pub fn polygon(points: impl IntoIterator<Item = (f32, f32)>) -> Self;   // fractions of the box
    pub fn rounded(self, radius: f32) -> Self;      // every polygon corner rounded (graphics-shapes rule)
    pub fn fill_rule(self, rule: FillRule) -> Self; // NonZero (default) | EvenOdd
    pub fn hit(self, area: HitArea) -> Self;
}

/// Which painted part takes the pointer. Every choice names something that is painted, so hit and paint read
/// one band with one width (§3.4).
pub enum HitArea {
    Shape,      // the filled region (default)
    Border,     // the painted border band; its width is the node's `.border(w)`, never declared twice
    None,
}
```

`Outline::new` boxes the source once, per the generic-edge rule. The blob is keyed by the produced path's content
key (`figure::Path::key`, `crates/gui/src/figure.rs:393`), so `OutlineSource` needs no `Hash` bound (§3.2).

### 3.2 One resolved, normalized form

After layout, each node's `Shape` and border-box size become a `Laid` value. It is the only thing any consumer reads.

```rust
pub(crate) enum Laid {
    Box { bounds: Bounds, radii: Corners, k: f32 },     // today's four kinds, SDFs unchanged
    Outline(Arc<LaidOutline>),
}
pub(crate) struct LaidOutline {
    key: OutlineKey,     // (path content key, size, dir, rule, scale bucket, reach bucket)
    edges: EdgeBlob,     // the normalized boundary as line segments, in horizontal and vertical bands
    bounds: Bounds,      // tight bounds
    inscribed: Bounds,   // a box wholly inside, for clip elision and the HitArea::Shape fast path
    reach: f32,          // the encoded reach R: sd is exact for |sd| <= R, clamped beyond (§3.3)
    hit: HitArea,
}
impl Laid {
    /// Signed distance from p to the boundary of the filled region, negative inside, exact for |sd| <= R,
    /// clamped to ±R beyond (logical px).
    pub(crate) fn sd(&self, p: (f32, f32)) -> f32;
}
```

The `Box` arm keeps today's `rrect_sdf` and `shape_sdf` exactly.

**Normalization: distance is taken to the boundary of the filled region, not to source curves** (#1049). The source
path is encoded on the CPU in three steps.

1. **Flatten.** Each curve is cut into lines at 1/16 device px for the node's scale bucket.
2. **Resolve the fill rule.** The lines are snapped to the path rasterizer's fixed grid (`FIX` = 1/256 px,
   `crates/gui/src/gpu/path.rs:61`). A sweep-line boolean then computes the boundary of the filled region under the
   fill rule. The sweep is Bentley–Ottmann intersection, then Vatti-style winding classification: an edge is kept only
   where the fill predicate differs on its two sides. Integer coordinates make intersection and classification exact,
   which is the same robustness argument Clipper makes.
3. **Band.** The result is disjoint, consistently oriented contours whose winding is only 0 or 1, banded as Slug
   bands its curves (band caps and `BAND_EPSILON`, `crates/gui/src/gpu/slug.rs:21-25`).

Two overlapping same-winding rectangles become one union contour, so the overlap has no interior edge to draw a stripe
along. A pentagram's buried edges are gone the same way.

This runs in gui, with no new crate. It is O((n + k) log n) for n segments and k crossings. Blink caps Skia path ops
because they are quadratic (`clip_path_clipper.cc:605-614`, skbug.com/350478860).

Caps:

- 4096 source curves and 32,768 flattened segments. Past either cap the node gets a fault and its bounding `Rect`.
- Non-finite points make the outline empty, with a fault.

Both fallbacks follow from the input alone, so a cold rebuild produces them too.

**Evaluation.** `sd` takes its sign from a crossing count through the point's band (winding is 0 or 1 after
normalization). Its magnitude is the minimum distance to the line segments in the point's band. Coverage in the
target's pixels is `cov(p) = clamp(0.5 − sd(p)/|∇_dev sd|, 0, 1)`, where `∇_dev sd` is the device-space gradient of
`sd` (§8). This is how box shapes work today. The WGSL `laid_sd` and the Rust `Laid::sd` are line-for-line ports, as
`clip.rs` mirrors `common.wgsl` (`crates/gui/src/clip.rs:1-13`).

**Re-encode triggers.** An outline is re-encoded when any of these changes:

- the path content key;
- the size or direction;
- the largest device scale over the node, crossing its power-of-two bucket;
- the reach, crossing its power-of-two bucket (§3.3).

A frame that changes none of them encodes and uploads nothing. A ring that grows from 2 to 3 px re-encodes once,
when it enters the next bucket. It does not re-encode every frame of its animation.

### 3.3 Reach: an exact distance up to R, clamped beyond (#1050)

A band holds every segment within R of the band. Any segment within R of a point p in the band is therefore in the
band's list, so `sd(p)` is exact whenever `|sd| ≤ R`. A query that finds nothing within R returns ±R with the right
sign.

R is the largest of the following, rounded up to a power of two in logical px:

- the border width;
- ring offset + width;
- shadow spread;
- hit slop;
- one device px for antialiasing;
- the shader's declared distance reach (`Shader::wgsl(…).distance(px)`, 16 px by default).

R is part of the key. `FillIn.sd` is documented as this truncated distance. A shader that wants a glow 40 px deep
declares `.distance(40.0)`. A full nearest-boundary query at any depth would need a second acceleration structure on
the GPU, and no consumer in this ADR needs one.

### 3.4 Each consumer, and the one hit rule (#1051, #1066)

Coverage functions, each in device pixels at point p:

- `C_shape(p) = cov(p)` (§3.2), the filled region.
- `C_border(p) = clamp(cov(p) − cov_at(p, sd + w), 0, 1)`, the band `−w < sd ≤ 0` for the border width w.
- `C_ring(p)` is the band `o < sd ≤ o + w`, outside the shape.
- `K(p)` is the clip chain's kept coverage as the screen showed it: today's `keeps` (`crates/gui/src/clip.rs:529-552`),
  with layer resampling included.

The hit rule is the same for both `Laid` arms and every `HitArea`:

```
hit(p) ⇔ A(p) · K(p) ≥ ½,  where
    HitArea::Shape   →  A = C_shape at an edge moved out by the slop s:  clamp(0.5 − (sd − s)/|∇_dev sd|, 0, 1)
    HitArea::Border  →  A = C_border with its band widened by s on both sides
    HitArea::None    →  A = 0
```

With zero slop, `A·K` is exactly what paint writes at p, because paint multiplies the shape's coverage by the clip
chain's. The counterexample from r1 is therefore consistent: 0.1 device px inside a shared edge, the product is 0.6 ×
0.6 = 0.36. Paint shows 0.36 and hit refuses.

ADR-0031 says the product is not the area of the intersection, and that is a defect of paint. Hit follows the screen,
not the ideal, and changes when ADR-0031 does.

For box shapes this replaces "`takes_pointer`, then `K ≥ ½`". The difference appears only where a shape edge and a
clip edge are within one device px of each other. HIT-INDEX-GEN's referee changes with it (§10).

The `inscribed` fast path skips the band query only for `HitArea::Shape` with zero slop and `K = 1`.

| Consumer | `Laid::Box` | `Laid::Outline` |
|---|---|---|
| Fill (every layer of `fills`) | `shape_cov` | `C_shape` |
| Border, solid | `Band` / `Superellipse` items | `C_border`. One width: per-side widths exist only on box shapes |
| Border, dashed or dotted | as today | `Path::dashed` of the normalized boundary, stroked by the exact-area rasterizer (ADR-0017). This is not a hit area: `HitArea::Border` hits the solid band |
| Focus ring and `ring` | CSS `outset` radii (`shape.rs:50-80`) | `C_ring`: a Euclidean offset with round joins, as CSS Shapes `shape-margin` |
| Outer box shadow | analytic, as today | `cov` at `sd − spread` rendered into a mask, blurred by a true separable Gaussian, cached in the shadow atlas by `(key, σ, spread)` while at rest, and transient while morphing (§3.5) |
| Inset shadow | as today | the same mask, inverted and clipped to the shape |
| Clip of children | clip entry: rect, radii, curve | a clip entry of kind outline. `clip_entry_cov` evaluates `laid_sd` in the clip's own space. The clip is left out of an effective chain only when the child lies in `inscribed` |
| Hit | the rule above | the rule above |
| Hit broad phase | R-tree on the box grown by slop | R-tree on `bounds ∪ box` grown by slop |
| Accessibility | the border box, plus the node's `Affine` | tight `bounds` plus the node's `Affine`. Our adapter already sets bounds and a transform (`crates/gui/src/access.rs:1749-1751`). An AT hit-test action goes through `hit` |
| Layout, scroll into view | the border box | the border box. A shape never changes layout (§8) |

### 3.5 Morph (#1054, #1068)

A transition of `Shape` under `.transition(Properties::SHAPE)` is continuous and endpoint-exact.

- **Box to box.** Today's radius and curve interpolation.
- **Any other pair.** Both ends are normalized (§3.2) and split into contours. The match runs once on the UI thread
  when the transition starts:
  1. Contours are paired by minimum-cost assignment on centroid distance plus the difference in signed area. Signs
     differ for outer contours and holes, so an outer contour never pairs with a hole.
  2. Paired contours are resampled to equal cubic counts by arc length. The start point is chosen to minimize the
     summed squared distance. Two polygons use graphics-shapes feature matching instead
     (`MorphPolygonShape.kt:31-100`).
  3. An unmatched target contour, such as the hole that appears when a disk becomes a ring, grows from its own
     centroid: the contour scaled by t about its centroid. An unmatched source contour shrinks to its centroid the
     same way.

  At t = 0 a zero-size contour has no area, and normalization drops it, so the first frame equals `from` exactly. At
  rest the plain target `Laid` replaces the morph (failure class 31). More than 16 contours on either side is a
  cross-fade of the two shapes instead of a morph, stated in the API docs.
- **Per frame.** The match travels to the compositor as a track in `motion::Curves`, next to opacity and transform
  (`crates/gui/src/compositor/mod.rs:1-20`). Each presented frame, the render thread interpolates the control
  points, normalizes and bands. The UI thread does nothing per frame. There is no curve cap below §3.2's 4096. Cost
  is linear in segments: the budget is 20 µs at 64 curves, and the cost is measured above that (§10).
- **Hit during the morph.** `Presented` publishes the `t` it drew. A hit query evaluates the morph at that `t` on the
  CPU, once per presented frame and cached, so the pointer meets the shape on screen.
- **Shadow while morphing.** A morphing shadowed node has one transient atlas slot, sized to the union of both
  endpoints' bounds plus the blur margin. It is rewritten in place each frame and freed at rest, when the keyed entry
  takes over. Atlas entries per node stay at 2 or fewer. Per-frame cost is one mask render plus one blur on the GPU.
  Uploads are the edge blob only, at most 4 KB for 64 curves, measured.

## 4. Decision: the fill

```rust
// gui::paint
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Solid(Color),
    Linear(Linear),          // CSS Images 3/4 linear-gradient()
    Radial(Radial),          // circle | ellipse, extent keyword or explicit size, `at`
    Conic(Conic),            // `from` angle, `at`, stops in turns or degrees
    Image(ImageFill),        // an image or pattern tile: size, position, repeat
    Shader(ShaderFill),      // a user shader (§5)
}
pub struct Stops { stops: Arc<[Stop]>, space: Space, hue: Hue, spread: Spread }
pub enum Space { Oklab /* default, as today */, Oklch, Lab, Lch, Srgb, SrgbLinear, DisplayP3, Rec2020 }
pub enum Hue { Shorter, Longer, Increasing, Decreasing }
pub enum Spread { Pad, Repeat, Reflect }
```

- **Node API.** `.fills(…)` takes layers top first, with any solid colour at the bottom, as CSS backgrounds do.
  `.background(color)` is a one-layer `Fill::Solid`. `background_image` is removed. A bound `.fills(move || …)`
  re-records one node.
- **Geometry.** CSS Images 4, with evaluation ported from hb-gpu
  (`references/harfbuzz/src/hb-gpu-paint-fragment.wgsl:50-170`). Interpolation spaces and hue methods follow Blink's
  mapping (`gradient.cc:215-290`). Interpolation is premultiplied, as today (`crates/gui/src/gpu/common.wgsl:289-298`).
  Stops are f32 linear-light colours in the stops table. Nothing is baked into an 8-bit ramp.

### 4.1 Footprint filtering (#1052, #1069)

The colour of a pixel is the area-weighted sum over the ramp segments its footprint covers.

- **Map.** For each gradient kind, t is mapped through its analytic local Jacobian: linear is constant, radial is the
  gradient of the radial t, conic is `(−dy, dx)/r²` of the unwrapped angle. `fwidth` of a wrapped or clamped value is
  never used.
- **Area of each segment.** Over the pixel square, t is locally affine, `t = t₀ + a·x + b·y`. The area fraction where
  t lies in a segment `[s₀, s₁)` is the closed form

  `w = [F(t₀+a/2+b/2) − F(t₀+a/2−b/2) − F(t₀−a/2+b/2) + F(t₀−a/2−b/2)] / (a·b)`

  with `F` the second antiderivative of the segment's indicator (piecewise quadratic). When `|a|` or `|b|` is below
  1e-4 it falls back to the one-dimensional difference.
- **Colour of each segment.** The segment's colour at `clamp(t₀, s₀, s₁)`, converted to the output encoding. The
  pixel is `Σ wᵢ·cᵢ`, blended in the same encoded space edge antialiasing uses.
- **Fixture.** A unit pixel with t = x + y over [0, 2] and a black-to-white hard stop at 1.5 gives `w_white = F(2) −
  2F(1) + F(0) = 0.125 − 0 + 0 = 1/8`. That is the exact area. One-dimensional `fwidth` integration gave 1/4.
- **Conic seam.** CSS's conic seam is a hard stop between the last and the first stop. The footprint interval is
  split modulo one turn and the seam is weighted as a stop. No averaged line appears.
- **Centre and repeats.** At the centre the footprint covers the whole turn, and the true area average is drawn. A
  repeating footprint that spans more than 8 periods takes the period's mean colour, which is the exact limit and
  shows no moiré.

Smooth segments are point-sampled at the clamped centre, as every peer samples. Only the stop weights are exact. The
two-dimensional rule is exact for linear gradients and first-order for radial and conic. FILL-GEN carries the
fixtures above (§10).

### 4.2 Dither and transitions

- **Dither.** Triangular-PDF noise of one code value at the target's bit depth, Skia's range rule
  (`references/skia/src/gpu/DitherUtils.cpp:14-60`). It is hashed from the device pixel position only. Float targets
  are not dithered.
- **Transitions.** `.transition(Properties::FILL)` runs on the compositor as `motion::Curves` tracks, so the UI
  thread does no per-frame work (#1068):
  - Two fills of one kind with equal stop counts lerp stop by stop in their interpolation space.
  - Two fills of one shader lerp their uniforms: `uniforms!` makes every field a float. The render thread writes the
    interpolated block into a per-node live-parameter slot of at most 256 B per frame.
  - Any other pair cross-fades. Nothing snaps (class 56).

## 5. Decision: user shaders

### 5.1 What a user writes

```rust
gui::uniforms! {                          // one declaration makes the Rust struct and the WGSL struct
    pub struct Glow { hover: f32, tint: Color }
}
pub static GLOW: Shader<Glow> = Shader::wgsl("glow", include_str!("glow.wgsl"));
gui::paint::register(&GLOW);              // before gui::run
```

```wgsl
fn fill(in: FillIn, u: Glow) -> vec4f { /* straight colour, the canvas's encoding */ }
```

`FillIn` provides:

- `pos`, logical px from the border box's top left;
- `size`, `uv` and `scale`;
- `sd`, the truncated signed distance of §3.3;
- `time`, seconds since the fill started running;
- `px`, the device pixel.

The pure helpers are prefixed `gui_`. `uniforms!` is `macro_rules`: it takes fields of `f32`, `[f32; 2]`, `[f32; 4]`
and `Color`, and emits both structs with WGSL alignment.

### 5.2 Validation: an allowlist on the call graph (#1057)

`register` validates in two stages. Both use naga, which moves from gui's dev-dependencies to a normal dependency,
together with `wgpu-naga-bridge` for device capabilities (`crates/gui/Cargo.toml:108-115`). The version is pinned to
the one wgpu builds, so no second copy compiles.

1. **Standalone.** The user source is parsed together with a pure prelude that declares only `FillIn`, the uniforms
   struct and the pure `gui_` helpers. Template resources (`records`, `props`, `color_atlas`, `globals`;
   `crates/gui/src/gpu/shaders.wgsl:72-83`) do not exist in this module. A reference to them fails name resolution.
   The stage also rejects:
   - any global declaration;
   - entry points;
   - a `fill` signature that differs;
   - identifiers in the `gui_` namespace;
   - anything naga's validator refuses, including derivative uniformity.
2. **Assembled.** In the spliced module, the set of functions reachable from `fill` is computed. The global variables
   their expressions reference must be ⊆ the allowlist, which is empty: the user's code reaches only its parameters.
   Identifiers that collide with template names are rejected.

The template replaces a non-finite output component with transparent and counts the event in `Drawn`.

### 5.3 Compile: before the first present, never after (#1053, #1058)

**Prohibition.** **No pipeline, shader module or bind group layout is created after the first present, on any
thread.**

- Registered shaders are validated at `register`.
- Their pipelines are created when the renderer is made, on worker threads in parallel, before the first present.
  This differs from `ChunkKind` today, whose pipelines are built one after another
  (`crates/gui/src/chunk/runtime.rs:905-912`).
- The draw state never varies: one premultiplied blend, sample count 1, the canvas format, and the device's
  dual-source choice. Each shader therefore has one pipeline per target format.

**A shader not registered before the first present** is ordinary wrong code, and its rule is deterministic: its nodes
draw the shader's declared fallback fill for the whole session, and a fault names it ("register it"). It is never
compiled later. Its output depends only on the code's registration set, so two replays of one session are identical
at every frame. The cold check sees the same fallback.

**What the zero-stall claim covers.** macOS Metal, the configuration above, measured by the live check (§10).

The creation counter proves that we create nothing after the first present. It cannot see a driver that defers its
own compile to first draw. The live check therefore also judges presented-frame timestamps on the first use of each
shader. Total startup latency is recorded, not only per-shader cost.

Other configurations are not claimed until measured: a float or HDR target, MSAA, Vulkan or DX12 drivers that defer
compiles, and WebGPU. The persisted `wgpu::PipelineCache` on Vulkan is an optimization, not part of the claim.

### 5.4 Uniforms, time, damage

- **Uniforms.** Uniforms are the node's fill value, inline in its record. A changed value re-records that node's
  chunk: one node, paint phase. Transitions use the live-parameter slot (§4.2).
- **Running.** `ShaderFill::running(bool)` puts the node in the compositor's running set as a `motion::Curves` track.
  Each presented frame, the render thread writes one frame-time uniform and damages the running nodes' visible
  regions. When `running` goes false, the time freezes in the record. The next frame has no damage and submits
  nothing.
- **Clock.** `time = present_stamp − start_stamp`, computed in f64 and handed over as f32. Both stamps are on
  `gui::clock`'s epoch: the start is the logged UI turn time (ADR-0050), and the present stamp is the frame's target
  presentation time (ADR-0015). Scenarios script both.

### 5.5 Device loss, slow shaders, and logged decisions (#1057, #1072)

**Device loss.** Each submission records which user shaders it drew. After a loss, the suspects are that set. If a
second loss follows within 600 frames, the suspects become the intersection of the two sets.

- If the intersection is one shader, it is disabled for the session and a fault names it.
- If it holds several, all of them are disabled, and the fault names each one and says it could not isolate them.
- The existing recovery rebuilds the device (`crates/gui/src/compositor/thread.rs:10-18`).

**Slow shader.** GPU frame time comes from the existing timestamp queries (`scene::GpuPasses`). When 60 consecutive
presented frames that drew running user shaders each exceed twice the frame interval, every user shader in those
frames gets `Fault::ShaderSlow { names, gpu_ms }`. The frame result is that their `running` is paused: time freezes
and their damage stops. Every frame up to then is presented late, never dropped and never blank.

**A slow `OutlineSource::path`** gets `Fault::OutlineSlow { type, ms }` past 4 ms. Its output is used unchanged, so
the fault is a report only and changes no pixel. A hang is ADR-0051's hang incident.

**Logged decisions keep replay deterministic.** A disable or a pause changes output. Each one is applied at the next
UI turn and logged there as an input line: `obs shader disable|pause <names>`, using ADR-0040's field log v4 and
ADR-0050's turn lines. Replay applies the logged line at its turn and reads no wall clock and no GPU timing. The cold
check sees the same records, because the decision is state written by a logged input.

### 5.6 Determinism and the cold check

- **What the cold check compares.** Records, `Laid` keys and edge blobs (bit-equal: the encoder is deterministic and
  integer-snapped), uniforms, fallbacks and the hit table (`HitIndex::rebuilt`). Never pixels or time. Every scenario
  also runs with `GUI_COLD_CHECK=1`.
- **Which fault answers are cold-equal.** Each comes from the input alone:
  - a panicking `OutlineSource` gives `Rect` at that size;
  - an over-cap outline gives its bounding `Rect`;
  - an unregistered shader gives its fallback.

  None depends on a last good answer. A disable or pause comes from a logged input (§5.5).
- **What pixels are promised:**
  - bit-identical for one build, adapter and driver;
  - built-in fills and shapes within 1 code value across backends;
  - user shaders within WGSL's accuracy bounds only.

  Cross-backend checks run at RELEASE only (D302).

## 6. Alternatives rejected

- **S2, a per-consumer trait.** Each method is a second path to one judgement, which is how Flutter drifted (paint by
  path, hit by `outerRect`; `proxy_box.dart:1843-1852`). Authors would also have to write inner paths
  (`borders.dart:563`).
- **S3, a separate clip-path and hit-path.** CSS clips the box's own shadow and ring away. Compose's modifier order
  decides hit (`NodeCoordinator.kt:1467-1483`).
- **Distance to source curves (r1).** It draws buried edges (#1049). Normalization fixes it at the source.
- **A coverage-mask atlas for outline clips** (Graphite, `ClipStack.cpp:1853-1889`). It is the fallback in §13 if
  analytic clip chains miss budget.
- **The exact-area rasterizer for outline fills.** It is exact for sub-pixel features but has no distance, so
  borders, rings and slop would need a second judgement. Figures keep it.
- **F2, `ChunkKind` only.** A chunk has no shape, coverage or record, so a shader button would be a chunk under a box.
- **F3, a DSL.** Another language. WGSL is native on WebGPU.
- **C2, lazy compile with a fallback until ready.** Readiness becomes an unlogged input (#1053), and an ubershader
  cannot contain user code. Godot's canvas blocks (`renderer_canvas_render_rd.cpp:473-505`).
- **C3, app-enumerated precompile.** It is combinatorial and misses anything not enumerated
  (`PublicPrecompile.cpp:105-140`). Our template has no combinations.
- **A per-outline SDF texture.** It is resolution-dependent and costs memory per node.

## 7. The ladder: which rung to reach for

Every rung sits inside a node. Focus, accessibility, hover and press, the hit area and the ring always come from the
node's `Interaction` and `Shape`.

| Rung | Use it for | Hit and focus |
|---|---|---|
| 1. `Shape` + `fills` + border, ring, shadow | Any static look: triangles, blobs, gradients, images | The node's shape |
| 2. `Fill::Shader` | A per-pixel look of the node's own shape: glows, noise, animated sheens | The node's shape |
| 3. `drawing(Picture)` | Several vector items or text inside the node | The node's shape. Sub-parts are not hit separately (§12) |
| 4. `ChunkKind` | GPU data, compute, millions of points (ADR-0018) | The node's shape, plus the kind's CPU hover |
| 5. `canvas::World` | A zoomable scene of objects | The node's shape. Objects are hit by AABB today (§12) |

### 7.1 The user code (#1042 and #1043 together)

```rust
use gui::paint::{Fill, Radial, Shader, Stops};
use gui::prelude::*;
use gui::shape::Outline;

gui::uniforms! { pub struct Glow { hover: f32 } }
pub static GLOW: Shader<Glow> = Shader::wgsl("glow", include_str!("glow.wgsl"));

pub fn triangle_button(label: &'static str, on_click: impl Fn(&ClickEvent) + 'static) -> Div {
    let i = Interaction::new();
    let ramp = Stops::new([(0.0, oklch(0.78, 0.16, 250.0)), (1.0, oklch(0.42, 0.21, 285.0))]);
    div()
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .size(140.0, 120.0)
        .shape(Outline::polygon([(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)]).rounded(8.0))
        .fills(move || [
            GLOW.with(Glow { hover: if i.hovered() { 1.0 } else { 0.0 } }).running(i.hovered()),
            Radial::circle().at(0.5, 0.66).stops(ramp.clone()).into(),
        ])
        .transition(Properties::FILL)
        .shadow(Shadow::new(0.0, 8.0, 18.0, 0.0, black().alpha(0.35)))
        .ring(Ring::focus())
        .on_click(on_click)
        .child(text(label))
}
// at startup: gui::paint::register(&GLOW);
```

```wgsl
fn fill(in: FillIn, u: Glow) -> vec4f {
    let edge = exp(-max(-in.sd, 0.0) / 6.0);                          // light hugging the inside edge (sd exact to 16 px)
    let sweep = 0.5 + 0.5 * sin(in.time * 5.0 - in.pos.y * 0.08);
    return vec4f(1.0, 0.95, 0.85, u.hover * edge * sweep * 0.7);
}
```

The example needs three new concepts: `Outline`, `Fill`/`Stops`, and `Shader` with `uniforms!`. It behaves as
follows.

- A click in a bounding-box corner misses.
- The ring, shadow and any child clip follow the rounded triangle.
- The first frame shows the shader, because it was compiled before the first present.
- Hovering animates only this node, and the hover fade runs on the compositor.
- Leaving freezes time, and idle frames are empty.

## 8. Transforms, and the interface with ADR-0052 (#1070, #1071)

**Composition order.** The same sentence appears in both ADRs: *a layout's placement and a node's style transform
are two separate nodes of the transform tree, the placement node the parent of the style node: world = parent ·
placement · style.* The compositor's `motion::Curves` write only the style node, so a placement turn is never
overwritten by a style animation.

ADR-0052 decides what a placement may carry. In its r2 text that is a translation, any rotation and a uniform
positive scale; a non-uniform scale or a skew belongs only to the node's own style transform. ADR-0053 consumes any
affine the composed chain yields, including non-uniform scale and skew from style transforms. A uniform placement
scale needs no rule of its own: each mapping below goes through the composed chain, so it already covers it.

- Paint coverage divides by the device-space gradient of `sd`, so edges stay one device pixel wide.
- Border, ring and spread are local widths, so they scale with the placement.
- The shadow mask is rendered at the chain's largest device scale, which includes the placement scale, so a scaled-up
  child gets a mask that is sharp, not one that is magnified.
- Hit undoes the whole chain, including the placement scale, before the rule of §3.4.
- Accessibility receives the composed `Affine`.

The shape lives in the node's own untransformed border-box space, which a shape never feeds back into layout. Text
wrapping around shapes (`shape-outside`) is out of scope.

How each consumer maps through the chain:

- **Paint.** `sd` is in local logical px. Coverage divides by the device-space gradient of `sd`, so a scaled, skewed
  or turned outline keeps a one-device-pixel edge (§3.2). Border, ring and spread widths are local, so they scale with
  the transform, as CSS borders and Chrome's focus ring do.
- **Shadow.** The mask is rendered in local space at the chain's largest device scale and blurred there, then
  composited through the affine. An anisotropic scale gives an anisotropic blur on screen, as CSS paints a
  transformed element's shadow.
- **Hit.** `undone` maps the point into local space through the whole chain (`crates/gui/src/clip.rs:517-552`). The
  rule of §3.4 is then evaluated there, with `|∇_dev sd|` from the same chain. Clip entries are tested in their own
  spaces, as today.
- **Accessibility.** Tight bounds in local space plus the chain's `Affine`, which our adapter already passes
  (`access.rs:1749-1751`).
- **Ink overflow.** A star's points can lie outside the box. They join the node's ink bounds for damage and the hit
  broad phase, not its layout size.

**Hit spaces under scrolling (#1071).** Every turned placement makes a hit space. Today the space tree is refit once
a frame over all S spaces (`clip.rs:622-648`), so a long list of slightly turned rows would refit every mounted row
on every scroll frame. The rule:

- A space under a scroller is stored in that scroller's content frame (ADR-0048). The canvas-level space tree holds
  one entry per scroll group, not per row.
- A scroll frame refits only the groups. Per-frame work is O(groups + spaces whose own transform changed).
- A virtual list mounts only visible rows plus overscan, so a group holds O(visible) spaces.

`HIT-SPACE-MEASURE` counts refits per scroll frame. With 10⁵ rows, each turned 2° by a user layout, steady scrolling
refits one group and 0 rows per frame.

## 9. Failure classes

**Numbering.** Class 48 was taken by TELEMETRY-DATA-LOSS ("A floor that trusts a record from a clock that can
jump", `docs/failure-classes.md:292`). ADR-0052 takes 49–53, and this ADR
takes 54–56. Any further class from either ADR starts at 57. These numbers are provisional. They are assigned in
`docs/failure-classes.md` at acceptance and shift if the register has moved by then.

**Existing classes**, each with a test written before the code:

| Class | Hazard here | The test |
|---|---|---|
| 1 | `OutlineSource::path` panics | Deterministic `Rect`. The next frame is as if the piece were absent |
| 5 | NaN in an outline | Keyed by content bits, not `==` |
| 11 | A referee sharing the encoder | Oracles below share no flattening, sweep or bands |
| 13 | Blobs, masks and transient slots grow | Bounded, with a test |
| 17 | User pipelines per renderer and window | Bounded resources |
| 26 | Paint, ring, hit and a11y each re-derive the shape | One `sd` and the one rule of §3.4 |
| 31 | A morph at rest takes another raster path | The rest frame is bit-equal to the plain target |
| 36 | Shape resolved at a size other than the presented frame's | The presented frame's size is used |
| 39 | Shader start stamp on another clock's epoch | Both stamps on `gui::clock`'s epoch |
| 44 | Hit point snapped to the `FIX` grid before the distance test | The query point is never snapped; only the edges are |
| 46 | Masks and blobs aged in frames while nothing draws | Aged by the clock, as `GpuRenderer::rest` does |

**New classes:**

- **54. A pipeline made after the first present.** Is any pipeline, shader module or bind group layout created after
  the first present, on any thread, when a feature first appears? Show every registered shader and fill kind for the
  first time after startup. `Drawn::pipelines_made` after the first present must be 0, and the live check's
  first-use frames must meet their deadlines.

  The scope is deliberately pipelines only. A first-appearing outline's blob upload and its shadow mask render are
  bounded per-feature first-draw work, measured in `SHAPE-MEASURE` (#1067). Atlas pages fall under class 13's
  budget.
- **55. An edge judged in two precisions.** When the CPU (hit, a11y) and the GPU (coverage) evaluate one geometry,
  can the CPU's `A·K` and the GPU's written coverage disagree about ≥ ½?
  - Seed points at and near edges: one `FIX` quantum and one ULP either side.
  - Read back the GPU coverage and compare it with the CPU formula, within 1/255.
  - The known instance is a band index computed in f32 on one side and f64 on the other (Slug's `BAND_EPSILON`).
- **56. A transition that snaps where its kinds differ.** Does a value animated between variants that cannot lerp
  directly jump? Examples: two outlines with different contour counts, a linear and a radial gradient, two shaders.
  Flutter's `ShapeBorder.lerp` returns `t < 0.5 ? a : b` (`borders.dart:514-521`). Sample t densely. Each step's
  change must stay under a bound: Hausdorff distance of the oracle's filled region for shapes, OKLab ΔE for colour.

## 10. Verification

Engine lane.

**SHAPE-GEN** extends HIT-INDEX-GEN (`crates/gui/src/clip/index_gen.rs`).

Generated inputs:

- convex, concave and self-intersecting polygons under both fill rules;
- overlapping same-winding contours, pentagrams, holes and cubic blobs;
- degenerate and non-finite points;
- every `HitArea` and slop;
- today's transforms plus non-uniform scale and skew;
- clip chains with outline clips;
- morphs at random t, including disk to ring.

The oracle shares nothing with the encoder. It evaluates the fill predicate from the original curves in f64, by
winding over 4096-step uniform flattening. It extracts the filled region's boundary by marching squares on a
1/128 px grid in a local window. Distance is taken to that boundary, with tolerance 1/128 px plus the flattening
bound.

Assertions:

- `Laid::sd` agrees with the oracle within the tolerance, for |sd| ≤ R, and gives the sign and ±R beyond. This
  includes the overlap-stripe case (#1049) and the diagonal hole (#1050).
- `hit` agrees with the oracle's `A·K`.

Broken variants that must be caught:

- distance to source curves (no normalization);
- bands built without reach;
- a reach missing from the key;
- even-odd read as nonzero;
- the hit rule using `sd ≤ 0` instead of `A·K`;
- the inscribed fast path taken for `HitArea::Border`;
- a morph `t` taken from the committed frame instead of the presented one.

**GPU agreement referee** (class 55). Headless readback. It asserts three things separately (#1051):

- an isolated fill against `C_shape`;
- a fill under a clip chain against `A·K`, including the shared-edge case;
- each explicit hit area against the coverage it names: a border with w = 4 at sd = −3 and +1.5 (#1066), and
  `None` and `Border` at the centre of a large outline.

ADR-0031's area oracle is reported beside the composed case but not asserted.

**FILL-GEN.** An f64 CSS Images 4 evaluator, written from the spec and sharing nothing with the WGSL, checks GPU
readback.

- **Away from stops,** against the evaluator's point sample at the pixel centre: within 1 code value.
- **At hard stops,** against an **exact-area oracle**. No sampled oracle is used, so no sample can fall on a
  discontinuity, for any fixture. The oracle computes each segment's weight `wᵢ` as the exact area of the pixel
  square intersected with the region where t lies in the segment, by f64 geometry that shares nothing with the
  antiderivative formula of §4.1:
  - **Linear.** The region is a strip between two parallel lines. Its area is the pixel square clipped by two
    half-planes (Sutherland–Hodgman), then the shoelace formula.
  - **Conic.** The region is a wedge between two rays from the centre. Its area is the pixel square clipped by the
    wedge's half-planes. The seam is the ray at the `from` angle, whose two sides carry the last and the first stop.
  - **Radial.** The region is an annulus between two circles, or ellipses mapped to circles by the gradient's affine
    (the area scales by its determinant). Its area is the pixel square intersected with each disk, by the exact
    circle-polygon intersection formula, one subtracted from the other.

  The oracle pixel is `Σ wᵢ·cᵢ`, with `cᵢ` coloured by §4.1's rule, so the comparison isolates the weights. Dither is
  off in these captures (the dither is checked below).

  Acceptance:
  - linear fixtures: within 1 code value of the oracle, since §4.1 is exact there and only float error remains;
  - radial and conic fixtures: within 2 code values for pixels whose centre is at least 4 px from the gradient
    centre. §4.1 linearizes t over the pixel, and that bound covers the curvature of a stop circle of radius ≥ 4 px
    and the angular change of a conic over one pixel at r ≥ 4 px;
  - pixels within 4 px of the centre: the error is recorded and reported, not gated.

  Fixtures:
  - t = x + y with a stop at 1.5, whose oracle and acceptance value is 1/8 exactly (#1052);
  - the conic seam with distinct end colours at r = 8 and r = 64 px (#1069);
  - a radial hard stop at radii 4.5, 32 and 500 px;
  - a repeating linear gradient over more than 8 periods, checked against the oracle's period mean.

  The conic centre pixel is a recorded case.
- **Dither.** The mean error is 0, the bound is 1 code value, and two captures are bit-identical.

Broken variants: one-dimensional `fwidth` integration, `fwidth` of the wrapped conic t, a dither keyed by time.

**Measures**, in `tools/measures.txt`:

- **`SHAPE-MEASURE`**, 1000 rounded-triangle buttons:
  - a steady frame: `encoded 0`, `uploaded 0`, `submitted false`;
  - a hover re-records one node;
  - a resize re-encodes one blob;
  - the first appearance of one shadowed outline: `pipelines_made 0`, the blob bytes and mask texels recorded;
  - a 2 s shadowed morph: UI `setups` and `bindings` 0 per frame, 2 or fewer atlas entries per node, edge-blob upload
    of 4 KB or less per frame.
- **`FILL-MEASURE`**, the button of §7.1:
  - `pipelines_made 0` after the first present;
  - a running frame's damage equals the node's visible region, with `encoded 0`;
  - a uniform transition does 0 UI work per frame;
  - a paused frame has `submitted false`;
  - an unregistered shader draws the same fallback on two replays.
- **`HIT-SPACE-MEASURE`**, §8.

**Benches**, recorded and not gated until RELEASE:

- `hit_outline` at 100,000 nodes;
- outline normalization per segment;
- morph per frame at 64, 256 and 1024 curves;
- shadow first blur and steady cost;
- total startup latency and per-shader cost for 1, 20 and 50 shaders.

**Live check (D290).** `shader_first_frame_check` runs a real window on macOS Metal with 20 registered shaders. A real
click shows the screen that uses them all. The check reads present timestamps, records total startup latency and
per-shader cost, and reports PASS when no first-use frame overran its deadline. FAIL exits nonzero. The run takes
under a minute.

## 11. Consequences

- `Shape` loses `Copy`. `Hit` and the roughly 20 files that read shapes take `&Shape` or clone an `Arc`. The hit table
  is rebuilt only on change, so steady cost does not move.
- `background_image` is replaced by `fills`, and callers move in the same task.
- The hit rule for box shapes changes only where a shape edge and a clip edge lie within one device px of each other.
  HIT-INDEX-GEN's referee moves to `A·K`.
- **Verdict.**
  - Box shapes keep their exact SDFs, so no existing shape pixel moves.
  - Dithering moves gradient pixels by up to 1 code value, toward Chrome, which dithers.
  - chatcn's 66 gradient previews gain.
  - Hard-stop filtering differs from Chrome and goes in `better.tsv`.
- **Hot paths for the performance-dx-lead:**
  - per-pixel `laid_sd` in clip chains, which a child inside `inscribed` skips;
  - normalization on the UI thread at resize and on the render thread per morph frame;
  - total startup latency;
  - the shadow atlas, including transient slots.

## 12. Open

- **Web (ADR-0047).** Use `createRenderPipelineAsync` before the first present. This is not claimed until the web
  backend is measured.
- **Backdrop and image inputs to shaders, and `Filter::Shader` over a layer.** Later rungs under the same template,
  validation and compile rule.
- **`Picture::hit` for sub-parts, and `World` objects hit by `Laid`.**
- **Long-running `time`.** An f32 of seconds steps by about 1 ms after 2.3 hours. A period hint may be needed.
- **ADR-0031's coverage × clip product.** Paint keeps it. Hit follows paint by §3.4 and moves when ADR-0031 does.

## 13. Revisit when

- Outline clip chains or normalization miss budget in `SHAPE-MEASURE` or a bench. Then move outline clips to a
  coverage-mask atlas keyed by blob key and device transform, and normalize on a worker.
- A user needs more than 4096 curves on a node, or hairline features. Then route the fill through the exact-area
  rasterizer and keep `sd` for bands and hit.
- Total startup exceeds 3 ms per shader on the dev Mac, or apps register more than 50 shaders. Then add a persisted
  Metal cache, or an explicit `register_later` that runs before a named screen first appears, still never on the
  frame path.
- Field incidents show the device-loss intersection disabling innocent shaders. Then isolate each shader's first
  draw in its own submission.

## 14. r1 → r2

| Issue | What changed, and why |
|---|---|
| #1049 | Redesigned. Distance is taken to the normalized boundary of the filled region. A sweep boolean on the `FIX` grid makes winding 0 or 1, so buried edges are gone (§3.2). The referee derives the boundary independently, by marching squares on the f64 fill predicate (§10) |
| #1050 | `sd` is a truncated distance, exact up to R and clamped beyond. R includes the shader's declared reach, is bucketed, and is in the key, so a growing ring re-encodes at bucket crossings (§3.2, §3.3) |
| #1051 | Redesigned. There is one hit rule, `A·K ≥ ½`, with the hit area's coverage times the clip chain's kept coverage: what paint writes. It holds for box and outline shapes. The inscribed fast path is limited to `HitArea::Shape`. The GPU referee asserts isolated, composed and explicit-area cases separately (§3.4, §10) |
| #1052 | Footprint filtering is two-dimensional: exact segment area weights from the second antiderivative over the pixel square. The 1/8 fixture is in FILL-GEN (§4.1) |
| #1053 | An unregistered shader draws its fallback for the whole session, deterministically. Nothing compiles after the first present, on any thread (§5.3) |
| #1054 | Contours are matched by assignment, and unmatched contours grow from or shrink to their centroid, endpoint-exact. The 64-curve cap is removed, with cost measured (§3.5) |
| #1057 | Validation is two-stage: a standalone parse where template resources do not exist, then an empty global allowlist on `fill`'s call graph. Device loss blames by intersecting two submissions, through a logged decision. Non-finite output becomes transparent (§5.2, §5.5) |
| #1058 | The claim is scoped to macOS Metal and the fixed draw state. Driver-deferred compiles are judged by presented timestamps. Total startup latency is recorded. WebGPU and other configurations are not claimed (§5.3, §10) |
| #1059 | Classes renumbered 54–56 (provisional, after TELEMETRY-DATA-LOSS took 48 and ADR-0052 moved to 49–53), with 57 and up reserved. Peer comparisons corrected in the research note: Compose caches its morph outline, Blink rebuilds only shape clip paths, and the Skia quote is about a newly met draw operation. "100x" is replaced by absolute targets |
| #1066 | `HitArea::Stroke{width}` is replaced by `HitArea::Border`, which hits the painted border band with the border's own width (§3.1, §3.4) |
| #1067 | Class 54 is scoped to pipelines, shader modules and bind group layouts. First-draw blob and mask work is bounded and measured separately (§9, §10) |
| #1068 | One transient shadow slot per morphing node, so 2 or fewer entries. Uniform, stop and cross-fade transitions run as compositor tracks (§3.5, §4.2) |
| #1069 | Conic t is mapped through the analytic Jacobian of the unwrapped angle, and the seam is weighted as a hard stop (§4.1) |
| #1070 | world = parent · placement · style, in two separate transform nodes. 0053 consumes any affine, and states how each consumer maps through it (§8) |
| #1071 | Hit spaces under a scroller are stored in its content frame and refit per scroll group, not per row. Measured by `HIT-SPACE-MEASURE` (§8) |
| #1072 | `Fault::ShaderSlow` pauses running fills. `Fault::OutlineSlow` is report-only. Pause and disable are logged inputs at a UI turn, which replay applies without reading clocks. `OutlineSource::path` runs in ADR-0052's pure scope, inline or on a worker (§5.5, §9) |
| #1074 | naga moves to a normal dependency, with `wgpu-naga-bridge`. `ChunkKind` building is serial today, and ours is parallel. The key comes from `Path::key`, with no `Hash` bound. AccessKit gets bounds plus `Affine` (§3.1, §3.4, §5.2, §5.3) |

## 15. r2 → r3

| Issue | What changed, and why |
|---|---|
| #1052 | The FILL-GEN hard-stop referee is no longer a 16×16 supersampled oracle. On t = x + y with a stop at 1.5, that grid puts 8 sample centres exactly on the stop and gives 28/256 or 36/256, about 4 code values from the true 1/8. The referee is now an exact-area oracle: f64 polygon clipping for linear strips and conic wedges, circle-polygon intersection for radial annuli. No sample can sit on a discontinuity in any fixture. Gates are ≤ 1 code value for linear, and ≤ 2 for radial and conic at ≥ 4 px from the centre; pixels nearer the centre are recorded. The fixtures are listed in §10 |
| #1071 | Confirmed as the rule, unchanged: hit spaces under a scroller are stored in its content frame, and refit per scroll group, not per row. `HIT-SPACE-MEASURE` gates 1 group and 0 rows per frame for 10⁵ rows each turned 2° in steady scrolling (§8). ADR-0052 is being aligned to this gate |

## Files

- `crates/gui/src/shape.rs` (`Shape`, `Outline`, `HitArea`, `Laid`); a new `crates/gui/src/shape/outline.rs`
  (flatten, normalize, band, `sd`, morph match).
- `crates/gui/src/clip.rs` (the `A·K` rule, the scroll-group space tree); `crates/gui/src/compositor/mod.rs` (`Hit`).
- `crates/gui/src/gpu/common.wgsl` (`laid_sd`, the outline clip entry); `gpu/clips.rs`; `gpu/stops.wgsl` (radial,
  conic, two-dimensional footprint, dither).
- `crates/gui/src/scene.rs`; `crates/gui/src/paint.rs`; `crates/gui/src/compositor/motion.rs` (morph, running,
  uniform and stop tracks).
- A new `crates/gui/src/paint/` (`Fill`, `Stops`, `Shader`, `uniforms!`, `register`, validation).
- `crates/gui/Cargo.toml`: naga and `wgpu-naga-bridge` become normal dependencies.
- Generators and measures: `crates/gui/src/clip/index_gen.rs` (SHAPE-GEN), a FILL-GEN module, and
  `tools/measures.txt` (SHAPE-MEASURE, FILL-MEASURE, HIT-SPACE-MEASURE).
