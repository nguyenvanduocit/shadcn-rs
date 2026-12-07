# ADR-0045: Sticky is a scroll constraint the compositor applies

Status: proposed 2026-12-07 (architect, GUI-FX design step, split to task GUI-STICKY, D246). Not yet built. Consult
performance-dx-lead before acceptance, because the compositor scroll path is a hot path.

## Context

chatcn tables keep their header by scrolling only the body under a fixed header row. They cannot have a sticky
first column, and grouped lists cannot pin section headers (issues 300, 486). CSS `position: sticky` keeps a box
in its normal flow place until scrolling would carry it past an inset from the scrollport. After that it stays
at the inset, but never leaves its containing block.

Owner: gui (layout output, property trees, compositor). Workload: a 10k-row windowed table with a sticky header
row and a sticky first column, scrolled at display rate by a trackpad fling.

## Decision

1. **API.** `Div::sticky(Sticky { top, bottom, left, right: Option<f32> })` takes a value or a closure, bound in
   the layout phase. Sticky is a `Positioning`-independent attribute. It does not take the node out of flow, and
   `Lay` and CSS lay it out exactly as if it were not sticky.
2. **Sticky is not a layout answer** (as ADR-0042 holds for overflow). Layout records a constraint per sticky
   node, mirroring Chromium's `StickyPositionConstraint`
   (`references/chromium/cc/trees/sticky_position_constraint.h`):
   - its box relative to its nearest scroll container, for each axis;
   - its containing block's box relative to the same scroll container;
   - the scrollport's constraint rectangle (padding box);
   - the insets.

   No algorithm reads the sticky offset, and the offset never changes scrollable overflow.
3. **The offset is a pure function of the scroll offset.** `offset = clamp(...)` per axis, using Chromium's
   rule in `TransformTree::StickyPositionOffset` (`references/chromium/cc/trees/property_tree.cc:481-635`):
   - push the box down by `max(0, scroll + inset - box.top)`;
   - limit the push by `containing_block.bottom - box.bottom`;
   - apply the same rule to the other edges;
   - nested sticky ancestors shift the box and its cage.

   The function is written once, in gui, and called by both threads:
   - the **compositor** applies it to the node's transform property node on every frame it scrolls, so a fling
     moves sticky boxes with no UI work (ADR-0015, ADR-0016);
   - the **UI** applies it in its hit test and a11y boxes, with the scroll offset of the frame it has seen
     (ADR-0032).

   This follows Chromium's note that sticky must use the scroll offset the transform tree shows, not a newer one
   (`property_tree.cc:513-516`).
4. **Paint.** A sticky node gets a transform node (like a translating node). Its chunks are kept, and a scroll
   writes one property value per sticky node. A steady frame does nothing.
5. **Accessibility.** A scroll re-sends only the sticky nodes inside the container, because their boxes move
   relative to the content. This is an exception to "a scroll sends the container alone" (ADR-0021), bounded by
   the number of sticky nodes.
6. **Windowed lists.** A sticky row of a `virtual_each` is laid out only while it is in the window. Keeping a
   section's header mounted while its section scrolls ("pinned rows") is a list-window contract and **out of
   scope** here. File it as its own task once GUI-STICKY lands. A sticky header *outside* the list (the table
   header row) works with no list change.

## Peers

- **Chromium cc.** It evaluates the constraint per frame on the compositor (`property_tree.cc:481`). The
  constraint struct is in `sticky_position_constraint.h`, and the offset and merge tests are in
  `sticky_position_constraint_unittest.cc:242-350`, one for each edge. Use those four edge tests and the
  nested-shift test as our failure-class seeds.
  Where it breaks: `crbug.com/40053373` (`property_tree.cc:552`, invalid ancestor ids). The cause is that the
  sticky-ancestor links are rebuilt separately from the tree. Our constraint names its scroll container and
  sticky ancestors by frame slot (ADR-0046), validated at commit.
- **Flutter** has no sticky box. `SliverPersistentHeader` pins whole slivers, and that is a list-window
  feature. It is the precedent for the out-of-scope pinned-rows contract.

## Alternatives

- **Layout computes the offset from the scroll offset.** This puts every scroll frame through UI layout and
  breaks compositor-only scrolling. Rejected.
- **Emulate stickiness by splitting the table into fixed header and scrolling body (today).** This cannot do a
  sticky column, a section header or a sticky inside a non-table. Rejected as the final shape.

## Verification

- **Failure-class tests:**
  - edge cases taken from Chromium's unit tests;
  - a sticky node inside a nested scroller;
  - a fling where the UI is a frame behind, so the compositor and UI hit tests must agree for the frame shown;
  - a sticky node removed mid-fling;
  - a sticky node in a container that resizes.
- **Referee:** recomputes the offset from the frame's laid-out boxes and the shown scroll offset. A cold
  rebuild must give the same constraint.
- **Broken variant:** the UI using its newest offset instead of the seen one. It must fail the
  hit-test-agreement test.
- **Measure:** a scroll of a 10k-row windowed table with a sticky header gives 0 bindings, 0 layouts and
  1 property write per sticky node per frame.

## Revisit when

- Pinned rows inside `virtual_each` are taken up. That may move constraint ownership into the list window.
- Per-axis different scroll containers turn out to be needed. Chromium supports that, and this design records
  the nearest scroller per axis from the start.

## Files

`crates/gui/src/element.rs` (attribute), `layout/place.rs` (constraint record), `paint.rs` (transform node,
hits), `compositor/scroll.rs` and `compositor/mod.rs` (apply per frame), `interact.rs` (UI hit test),
`access.rs` (boxes), and `style.rs` (`Sticky`).
