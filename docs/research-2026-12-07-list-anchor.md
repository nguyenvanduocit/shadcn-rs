# LIST-ANCHOR research

The reader should keep the same row in the same place when rows above it change.
`ListState` owns this invariant across layout and compositor gestures. The target
is 10,000 and 1,000,000 rows with work bounded by the window. A different row
key, a changed screen offset, or more binding work at the larger size refutes it.

- Chromium selects an anchor before layout and applies the measured delta as a
  stationary scroll adjustment. Its scrollbar-drag test checks anchoring while
  the user moves the scroll position. See
  `references/chromium/third_party/blink/renderer/core/layout/scroll_anchor.cc:622-666,722-768`
  and `references/chromium/third_party/blink/renderer/core/layout/scroll_anchor_test.cc:329-380`.
- Flutter issues a scroll-offset correction and relays out when the leading
  children's measured positions contradict the current offset. See
  `references/flutter/packages/flutter/lib/src/rendering/sliver_list.dart:22-27,140-192`.
- TanStack Virtual captures a keyed row and its offset before an edit. It
  resolves the key against fresh measurements before committing the visible
  range. Its code describes the one-frame jump when that correction comes
  later, and the invalid offset possible at the viewport boundary. See
  [virtual-core/src/index.ts](https://github.com/TanStack/virtual/blob/main/packages/virtual-core/src/index.ts)
  and [issue 1229](https://github.com/TanStack/virtual/issues/1229).
- The existing GUI reorder path already holds a mapped anchor until the
  window settles. Splice has the index mapping at hand, so it can reuse that
  hold without a full-list key search or a second scroll writer.

On wake, AccessKit must receive the logical rank and full set size on the
retained option node. Layout owns that projection, and a visibility change
should nominate the affected rows through the same path as a role change.
The D253 peer research cites the reka Listbox virtualizer, which attaches
position and set size directly to a mounted option
(`references/reka-ui/packages/core/src/Listbox/ListboxVirtualizer.vue:166`).

Radix item-aligned Select measures the selected item's text against the
trigger value and sets the viewport scroll as part of placement. The
measurement uses a mounted item and the DOM viewport has the entire extent.
Its horizontal clamp regression is recorded in [issue 2049](https://github.com/radix-ui/primitives/issues/2049).
See `references/reka-ui/packages/core/src/Select/SelectItemAlignedPosition.vue:132-185`
and [SelectItemAlignedPosition in select.tsx](https://github.com/radix-ui/primitives/blob/main/packages/react/select/src/select.tsx).
GUI's retained virtual window has a local scroll coordinate and a separate
logical extent, so transferring that placement directly would give two
writers to the local offset.
