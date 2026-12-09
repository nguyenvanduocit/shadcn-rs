# Isolated backdrop reads

Issue 268 is visible when a frosted panel fades as a group with overlapping
content. The GPU frame planner owns the ordering. The backdrop samples the
parent's pixels at the group's paint position, and the group's children,
mask, filters and opacity apply to the resulting group. A backdrop on a
descendant of that opacity group sees the group's own earlier content.
[Filter Effects Level 2, §§ 2–3](https://drafts.csswg.org/filter-effects-2/#BackdropFilterProperty)

ADR-0016 supplies the retained groups and damage model. ADR-0031 supplies
the coverage rule for transformed and clipped geometry. Keep coverage in
the existing draw and composite paths while mapping the read into the
filter's local grid.

- Chromium clips the backdrop input before saving the layer, initializes the
  layer with the filtered current canvas, and consumes opacity on restore.
  The filter result is also clipped to the render-pass bounds.
  `references/chromium/components/viz/service/display/skia_renderer.cc:1829-1866`.
  Skia's saveLayer implementation passes the prior device as the source,
  the new layer as the destination, and allows the filter to map between
  the two devices. `references/skia/src/core/SkCanvas.cpp:1043-1092`
  at the reference checkout's HEAD.
  Its off-axis test records a failure when the supplied backdrop bounds are
  clipped in the wrong space.
  `references/chromium/cc/trees/layer_tree_host_pixeltest_filters.cc:406-443`.
  [Chromium issue 41432457](https://issues.chromium.org/issues/41432457)
- Firefox WebRender assigns matching clips to capture and render primitives,
  records the filtered element's spatial node, and puts the capture chain in
  the preceding surface when the wrapper has a surface of its own.
  `references/webrender/gfx/wr/webrender/src/scene_building.rs:2636-2653,2676-2688,2715-2738`.
  Its regression fixture shows an inherited clip introducing an empty
  intermediate surface that would hide the real backdrop.
  `references/webrender/gfx/wr/wrench/reftests/filters/backdrop-filter-in-clip-surface.yaml:1-5`.
  [Firefox bug 2066633](https://bugzilla.mozilla.org/show_bug.cgi?id=2066633)

Use the parent pass as the input at the point it would composite the group.
Retain ordinary layers and keep damage bounded by the backdrop's dependency
and visible output. Drawing the isolated layer in advance would require
replaying the parent's paint prefix at each such layer. Revisit the scheduling
if measured frames with many overlapping backdrop panels exceed the frame
budget, or if damage cannot supply the parent samples in one pass.
