# Retained overflow clips after a bound size change

The GUI painter owns the clip property a scroll viewport shares with its descendants.
A bound size edit must update that property even when rows keep their display lists.
This matters when a virtual list retains an off-window group heading or a large
scroll container shares one clip across many chunks. The check is the committed
clip chain after a bound resize, compared with a cold recording of the same frame.

The peer search started with `refx peers 'update overflow clip when box size changes retained paint properties' -a paint`. Two implementations place the size dependency on the clipping box.

- Blink compares the clipping box's stitched size against its previous size and
  marks the box for a paint-property update when overflow or border-radius clipping
  depends on it. The property's update reads the clipping fragment's overflow rect
  and puts it in the current clip tree. The builder also guards against a missing
  fragment, where applying the old clip could cut newly visible content.
  [Size invalidation](../../references/chromium/third_party/blink/renderer/core/paint/paint_property_tree_builder.cc#L4270)
  [Missing fragment guard](../../references/chromium/third_party/blink/renderer/core/paint/paint_property_tree_builder.cc#L3362)
  [Rect and property update](../../references/chromium/third_party/blink/renderer/core/paint/paint_property_tree_builder.cc#L3410)
- Flutter's custom clip render object drops its cached clip on a size change at
  layout. Render-object layout schedules paint, where `RenderClipRect` resolves the
  rect against the new size and passes the old clip layer for reuse.
  [Size comparison](../../references/flutter/packages/flutter/lib/src/rendering/proxy_box.dart#L1552)
  [Paint invalidation](../../references/flutter/packages/flutter/lib/src/rendering/object.dart#L2777)
  [Clip layer reuse](../../references/flutter/packages/flutter/lib/src/rendering/proxy_box.dart#L1644)

The existing property tree can carry this dependency without visiting the
clipped chunks. On placement of the clip owner, refresh the bounds of its
already allocated clip. Paint can keep using descendant placement to introduce
the clip and supply the layout-resolved corner values. A mismatch against cold
after the owner is placed, or a need to revisit unchanged descendants, would
invalidate this approach.

Clip ownership can end when overflow becomes visible. Blink clears its overflow
clip when the box no longer needs it. Flutter paints the child directly and
releases the clip layer when clipping is disabled. A retained slot in GUI can
be reused when clipping returns. Its former owner must stop updating it as soon
as the laid-out children stop naming it as their clipper.
[Blink overflow clip removal](../../references/chromium/third_party/blink/renderer/core/paint/paint_property_tree_builder.cc#L3463)
[Flutter clip layer removal](../../references/flutter/packages/flutter/lib/src/rendering/proxy_box.dart#L1657)
