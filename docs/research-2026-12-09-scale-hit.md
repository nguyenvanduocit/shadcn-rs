# Presented transforms in hit testing

The user should be able to point at a control in a scaled preview or zoomable canvas and reach the control at its painted position. The compositor's presented snapshot owns target selection. The workload includes a windowed list with millions of logical rows and many points queried between consecutive presentations. The hit index must keep its layout-space index across transform samples and refit only the transform spaces.

## Chromium

CC's `PointHitsRect` inverts the local-to-screen transform, rejects a missing inverse and a failed projection, then tests the local rectangle (`references/chromium/cc/trees/layer_tree_impl.cc:2597–2623`). It checks ancestor clipping separately in its clip spaces (`layer_tree_impl.cc:2630–2682`). Blink builds `HitTestingTransformState` from the fragment property trees, rejects a singular accumulated transform, and constructs a local `HitTestLocation` from the inverse-mapped point and quad (`references/chromium/third_party/blink/renderer/core/paint/paint_layer.cc:1156–1213,1824–1865`, `hit_testing_transform_state.cc:58–66`). The hit result keeps the node and local position together (`core/layout/hit_test_result.cc:210–219`).

The Blink source cites Chromium issues 1423308 and 330051489 at `paint_layer.cc:1320–1324`, where the layer walk avoids dirty layout. In Chromium's HTML-in-Canvas path, a rotated canvas clip used its axis-aligned bounds for the final hit decision, admitting points outside the painted clip. This distinguishes the broad-phase bounds from the narrow-phase clip test. [Chromium issue 573454036](https://issues.chromium.org/issues/573454036)

CSS Transforms also requires suppressing rendering when the current transformation matrix is singular, with `scale(0)` as its example. [CSS Transforms §10](https://www.w3.org/TR/css-transforms-1/#transform-function-lists)

## Flutter

`RenderTransform` uses the effective paint transform, including its origin and alignment, for its children (`references/flutter/packages/flutter/lib/src/rendering/proxy_box.dart:2683–2728`). `BoxHitTestResult.addWithPaintTransform` removes perspective, tries to invert, and rejects the subtree if inversion fails. `addWithRawTransform` maps the point for child hit testing and pushes the transform onto the hit path so pointer delivery can use it (`references/flutter/packages/flutter/lib/src/rendering/box.dart:804–819,873–887`). A parent `RenderBox` may reject hits outside its own layout bounds before asking children (`box.dart:2957–2963`). Reports [#75747](https://github.com/flutter/flutter/issues/75747) and [#78120](https://github.com/flutter/flutter/issues/78120) describe visible, overhanging children that this rule makes unreachable.

## gui

Keep the hit rectangle and its property ID in layout space. The presented tree places transform spaces for the broad phase, inverse-maps each candidate point and checks the actual clip chain. Ancestors with an explicit clip constrain a descendant in the clip's own transformed space. Searching only the axis-aligned painted bounds would accept the corners outside a rotated rectangle. Baking new rectangles per row on every scale sample would rebuild the hit table during zoom.

Check that a child whose layout box is entirely outside its thumbnail viewport can be hit after scaling puts it inside. Exercise transform changes on mounted nodes, singular scale, and older presented frames. Revisit if the measured cost follows the number of rows under one transform or if painted points and dispatched points diverge.

## Layer placement

CSSOM View applies the element and ancestor transforms before enclosing an element's border boxes in its viewport rectangle. Floating UI takes the reference rectangle from the platform and uses a virtual reference rectangle for a context menu or pointer. A node anchor maps its four corners forward through the transforms of the layout that will draw the layer, so both move in the same frame. A pointer anchor uses the event's original window point. [CSSOM View element geometry](https://www.w3.org/TR/cssom-view/#dom-element-getboundingclientrect) [Floating UI platform](https://floating-ui.com/docs/platform) [Floating UI virtual elements](https://floating-ui.com/docs/virtual-elements)
