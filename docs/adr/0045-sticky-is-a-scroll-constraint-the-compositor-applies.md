# ADR-0045: Sticky is a scroll constraint the compositor applies

Status: accepted 2026-12-09, built by GUI-STICKY. STICKY-MEASURE passes (D259), and the amendment for ADR-0048 is
D276. Both reviewers verified in r2 that constraint construction follows Blink's rules.
Proposed 2026-12-07 as part of GUI-FX (D246). Amended by ADR-0048 (D276).
The amendment section below supersedes the corresponding parts of §1–§6.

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

## Amended by ADR-0048 (2026-12-09, D276)

ADR-0048 put frame boxes under a scroller in its content space, moved the scroll offset onto the scroller's
content transform entry alone, and made the render thread resolve presented offsets on commit apply. Sticky
changes as follows. Everything not listed here stands, with D259's conditions as the acceptance criteria.

- **§1 API stands**, with D259(5): `Sticky` has `Default` and chainable constructors (`Sticky::top(0.0).left(0.0)`).
  Insets are logical px. With no scroll container ancestor, a sticky node is laid out in flow. Sticky combined
  with absolute or `Over` positioning is a fault that names the site.
- **§2 constraint.** The constraint's boxes (the node, its containing block, the scrollport) are in the nearest
  scroller's content space: the layout-space box minus the scroller's layout content origin. They no longer
  change with scroll, so a scroll never rewrites a constraint. A constraint changes only on a layout change of
  the node, its containing block or the scroller. A LIST-COORDS rebase is such a layout change: it rewrites the
  constraints in the same commit (failure class 34). The constraints live in a side table keyed by the sticky
  node's slot and indexed by the scroller's slot (ADR-0046, generation-checked at commit, D259(2)(3)).
- **§3 where the clamp runs.** The pure function stays single and lives in gui. Its input is the scroller's
  **shown** offset: the committed `scroll`, plus the compositor's live delta on a live frame, after the
  built-bounds clamp of D270(c). It never uses the owner's target offset. The clamp of §3 is the whole sticky
  evaluation, and it runs on the render thread in two places:
  - in the commit-apply resolve (ADR-0048 §3), for the sticky entries indexed under a scroller whose `scroll`
    changed, or whose constraint changed. It runs after that entry's ancestor scroll sum: scroll, then sticky
    (Chromium's order, `property_tree.cc:858-866`);
  - on each live compositor scroll frame (a fling with no commit), for the sticky entries indexed under the
    scrolled scroller only.

  The result is a displacement on the sticky node's own transform entry, rounded to whole device pixels as
  `scroll` is. The presented fractional part therefore stays the layout fractional part, pinned or not
  (failure class 31). A property value is written only when that rounded displacement changes (D259(1)).
  The UI no longer evaluates sticky for hit tests: it hits through the presented `HitView`, which already
  carries the displacement (failure class 26). The UI calls the same function in exactly two places. One is
  `Frame::to_window`, which uses the scroller's laid `applied` and serves anchors, the caret, devtools and tests.
  The other is AccessKit (next item).
- **§4 paint stands.** A sticky node gets its own transform entry. Its chunks are kept, and a steady frame does
  nothing.
- **§5 accessibility stands as narrowed.** A sticky node is an AccessKit node with a transform that carries its
  displacement. It is re-sent only on the scroll sync the UI already receives, never on a wake added for
  accessibility, and only when its rounded displacement changed (D259(4)). A wheel with sticky nodes therefore
  sends `access_sent == 1 + changed sticky nodes`, and the D273 cases without sticky stay at 1.
- **§6 stands.**
- **Verification changes.** The referee recomputes the displacement from the cold frame's content-space boxes and
  the presented shown offset. It is compared with `HitView::local`, AccessKit rectangles and `to_window` (ADR-0048
  window referee). The broken variant in Verification is replaced by two variants, and each must fail a test:
  - the live frame feeds sticky the owner's target offset instead of the shown, clamped offset;
  - the resolve skips the device-pixel rounding (this fails the class 31 raster-path test).

  The Files list drops `interact.rs`, because the UI hit test is `HitView`. It adds the commit-apply resolve.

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

### Constraint construction (GUI-STICKY r2)

Blink removes scroller padding from the sticky constraining rectangle
(`layout_box.cc:4226-4235`). GUI uses the laid content box for this constraint.
The rendering clip still uses the padding box. A direct child's containing block
extends the content box across the scroller's laid range. The sticky node's used
margins contract its containing block, following the default Blink path in
`layout_box_model_object.cc:591-604`.

Blink fits opposing insets by reducing the logical end inset, including into
negative values (`layout_box_model_object.cc:666-677`). GUI applies this once in
constraint construction and uses the containing block's direction to choose the
horizontal end. Top has precedence in the vertical axis.

The cold and seeded referees independently construct the geometry from the
laid content boxes, scroll range, margins and declared insets. The reference
geometry is published for debug checking. A provisional presentation
resolves the same live sticky table that its commit carries.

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
