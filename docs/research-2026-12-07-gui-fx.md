# GUI-FX peer research

Issue 457 gives an already mounted scroll container an opt-in smooth jump. The scroll handle owns the exact offset, range and current programmatic motion. Layout and the compositor must keep agreeing about the offset shown, including after a scroll is replaced, interrupted or clamped. Work per frame should depend on the number of active scrolls, even on a page with a large retained tree.

- WebKit retargets from the currently sampled offset and clamps its new destination. Its resize code explicitly notes that changing only the destination can make the scroll go backwards. Rebase a clamped run from the offset actually laid out and keep its deadline. See `references/webkit/Source/WebCore/platform/ScrollAnimationSmooth.cpp:88-114`.
- Ladybird cancels an in-flight scroll before applying input, even when the input presses against an edge. Its regression fixture exercises rapid replacement and an instant request interrupting a started smooth scroll. See `references/ladybird/Libraries/LibWeb/Painting/Scrolling.cpp:217-246` and `references/ladybird/Tests/LibWeb/Text/input/smooth-scroll-promise.html:28-45`.
- Iced treats some wheel events as retargets and tests continuity of velocity. Its widget setting controls the default, while an explicit smooth request bypasses that setting. See `references/iced/widget/tests/scrollable.rs:315-359` and `references/iced/widget/src/scrollable.rs:262-277,2578-2585`. GUI-FX gives scrolling input immediate takeover and gives reduced motion precedence over an explicit smooth request.

Issue 424 applies axis scale after layout. The existing shared transform must drive paint and input geometry, and the accessibility bounds must reflect the same transform. A retained timeline should require only its changed binding and property data, with no layout algorithm or component setup during playback.

- WebRender preserves separate X and Y factors in its scale/translation fast path and rejects a matrix with rotation from that path. Its inverse code flags the zero-factor case because a collapsed axis cannot be inverted. See `references/webrender/gfx/wr/webrender_api/src/fast_transform.rs:44-72,89-107`. GUI keeps its shared affine path for both axis scale and rotation, including the existing singular-hit rule.
- Skia stores separate diagonal scale terms with skew terms in a complete matrix. In GUI the two local axes must likewise scale before rotation, or the wrong axis changes on a turned node. See `references/rust-skia/skia-safe/src/core/matrix.rs:215-242,410-420`.

The motion segment uses a quadratic ease-out evaluated on the scroll grid with integer arithmetic. This preserves scroll units at offsets beyond the precision of style transitions. The scroll referee compares positions at scripted times and checks the retained frame against a cold frame. Drift, reverse movement after a compatible shrink, or work continuing after takeover or disposal would invalidate the scroll design. The transform regression checks the presented hit area, accessibility bounds and per-frame setup, binding and layout counts.

## §3a. Render-thread glide (D244)

Programmatic scrolling of a mounted scroller should reach the requested target at display rate while the UI is idle. The compositor owns the shown offset until the UI takes it in. Sampling and commit reconciliation must visit only scrollers with motion or a new request, even when the committed scene has a large scroll table.

- Chromium uses a distance-based duration capped at a maximum. A retarget starts at the curve's current position with its derivative, keeps the segment when the target is unchanged, and protects against a timestamp older than the previous retarget. Input aborts by scroller identity. See `references/chromium/cc/animation/scroll_offset_animation_curve.cc:148-174,252-266,315-410` and `references/chromium/cc/input/input_handler.cc:143-157,2438-2446`.
- GUI's fling evaluates displacement at an absolute presentation time, accounts for exact offset deltas by generation, and carries the curve and its last sample through renderer recovery. A replacement renderer waits for its first scene before it can resume the curve. See `crates/gui/src/compositor/scroll.rs:255-310,486-555,945-976` at the parent revision.

Use a two-axis cubic that starts with the current velocity and ends with zero velocity. An independent oracle can evaluate the equivalent cubic Bézier, sample the presented offset, and check that input or a clamp prevents later motion. Any UI commit required solely by an intermediate sample, or a discontinuity at a retarget away from an edge, would invalidate the implementation.

## §3c. Foreground blur (D244)

Blur spreads a group's painting beyond its box, including during a glyph crossfade. The GPU owns the
retained source, filtered output bounds and damage. The compositor samples sigma at presentation time.
A tick should reuse the source raster even when sigma crosses a downsampling threshold or reaches zero.

- Chromium accumulates filter bounds in order. Both forward damage and reverse input bounds for Gaussian
  blur grow by three standard deviations, mapped through the transform and rounded out. Chromium
  documents the reverse-bounds failure in crbug.com/1385154. See
  `references/chromium/cc/paint/filter_operations.cc:63-86` and
  `references/chromium/cc/paint/filter_operation.cc:333-360`.
- Vello includes a zero-radius Gaussian regression and exercises both axes separately. See
  `references/vello/vello_tests/tests/filter.rs:243-255,1150-1158`.

Use the existing separable GPU passes over transparent surroundings for foreground blur. Keep the
input raster independent of the changing output bounds. A separable impulse response and an
incremental-versus-whole capture catch missing halos, stale old pixels and the wrong edge mode.

The foreground blur limit is 128 physical pixels of sigma. Five halvings bring it within the
shared pass's four-texel sigma budget. Grow the output by three effective sigmas per blur, round
out to whole pixels, and apply the layer's transform and output clip to the result. Enclosing
layers include their children's filtered output in their source bounds. The device texture limit
bounds the scratch region for oversized layers.

Non-finite transform and filter parameters use their identity values at style and animation
setters. Scale, opacity and brightness use one. Rotation, translation and the grayscale and blur
amounts use zero. An origin written as a mixed length uses zero for each non-finite term. A
negative blur also uses zero. The renderer applies the same blur rule when consuming a scene.

Opacity folding tests the output of each blurred subtree, including its nested outsets, as one
bound. A change to a descendant's halo also invalidates a fading ancestor's overlap decision.
The window clear colour stays independent of the root's filter. A static zero blur adds no layer
or pass, and an active blur curve can keep its source at zero. Colour filters run in the same
declared order at every sigma. The composite evaluates colours after the last effective blur
so colour-only layers keep their sampling and precision. At sigma of at most 0.05 physical pixels
all off-centre Gaussian weights round to zero in f32, so no Gaussian pass runs.
Backdrop blur and saturation use zero and one
for non-finite inputs. Pose and keyframe construction and playback use the same identity rule
for public-field input.
