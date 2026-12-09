# LIST-INSET-LIVE peer research

An item-aligned popup should clear overlays sized in the same turn that opens it. Layout owns the
geometry. The list owner interprets that geometry against its bounded row window and logical scroll
range. At million-row scale, the work stays within the layer and built window.

- Reka UI reads trigger, value, selected item and content rectangles within its positioning function.
  When a scroll button attaches, it can position again once. This accounts for geometry becoming
  available after the first position. See
  [SelectItemAlignedPosition.vue](../references/reka-ui/packages/core/src/Select/SelectItemAlignedPosition.vue#L49)
  (49–66, 200–222). D277 takes the placement-time read and uses the current layout pass, which lays
  out even dormant buttons before placement.
- Morphorm tests that an absolutely positioned child keeps its own geometry while the normal child
  fills the overlay container. See [overlay.rs](../references/morphorm/tests/overlay.rs#L131)
  (131–155). The overlay rectangle and the content viewport rectangle are independent inputs.

The former Select publisher ran after placement, so a cached height could describe a different layout
from the one used to align the row. D277 replaces the cache with references. Revisit if an overlay's
height depends on the final cut and requires further iteration, or another scroll owner needs overlays.
