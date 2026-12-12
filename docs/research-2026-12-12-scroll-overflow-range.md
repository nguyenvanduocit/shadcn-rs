# Research: a scroll container's range includes its descendants' overflow (SCROLL-OVERFLOW-RANGE, issue 148)

Governing decision: ADR-0042 ("Overflow is not a layout answer"), first "Revisit when" item. Spec: CSS Overflow 3,
§2.2 scrollable overflow (<https://www.w3.org/TR/css-overflow-3/#scrollable>).

## What we do today

`place.rs` `frame_node` (the `scrolls || ex.behaviour.scroll.is_some()` branch) takes the range from the direct
children's margin boxes only: `e.right = max(cx + width + margin.right)`, `e.down = max(cy + height + margin.bottom)`,
then `max.x = e.right + padding.right + border.right - width` (LTR) or `border.left + padding.left - e.left` (RTL).
A label wider than its fixed row adds nothing: its overflow sits in the row's `scrollable_overflow_rect`, which
nothing in placement reads. Chrome scrolls to it.

## Blink (the reference)

`ScrollableOverflowCalculator` builds a box's scrollable overflow from four terms
(`references/chromium/third_party/blink/renderer/core/layout/scrollable_overflow_calculator.cc`):

1. **The padding rect** (`:97-113`): the box's padding box, the floor of the range.
2. **Each child's contribution, unpadded** (`AddChild`, `scrollable_overflow_calculator.h:44-52`, and
   `ScrollableOverflowForPropagation`, `.cc:263-320`): the child's border box united with its own scrollable
   overflow, except
   - a child that clips both axes (a scroll container, `ShouldClipOverflowAlongBothAxis`) or has layout containment
     contributes its border box only (`.cc:288-292`);
   - a child that clips one axis (`overflow: clip` on x or y) has that axis cut to its border box (`.cc:304-311`);
   - transforms map the result (`.cc:319-324`); we have none in layout (ADR-0042 "Revisit when" item 2).
   A nested scroll container therefore contributes only its border box: its own content is its own range.
3. **The in-flow bounds, padded** (`Result`, `.cc:117-131`): the union of the in-flow children's margin boxes
   (`box_fragment_builder.cc:296-345`, measured before relative positioning), grown by the
   container's padding on every side. Only a scroll container does this (`inflow_bounds && is_scroll_container_`).
   **End padding applies to the in-flow bounds only, never to a descendant's propagated overflow.**
4. **The scroll origin** (`AdjustOverflowForScrollOrigin`, `.cc:230-258`, applied to every child term in
   `AddOverflow`, `.h:72-81`): overflow before the scroll origin is cut at the padding rect's start edge. For
   horizontal LTR the origin is top-left, so left and top overflow are unreachable; for RTL
   (`HasLeftOverflow`, `layout_box.cc:3156-3165`) it is top-right, so the range reaches left and right overflow is
   cut.

Out-of-flow boxes are children of their containing block's fragment and go through `AddChild` (term 2), not the
in-flow bounds (term 3).

## Taffy (second peer)

The current Taffy (`references/taffy/src/compute/common/scrollable_overflow.rs:41-104`,
`compute_scrollable_overflow_contribution`) adopted Blink's rule in #1114/#1116/#1117 (CHANGELOG `:239`) and the
reversed-origin rework (`:26`):
- "End padding extends the in-flow child's margin edge, not its propagated overflow" (`:38-39`, code `:89-101`);
- a scroll container in one axis clips both (`:61-64`);
- wholly unreachable boxes are dropped and partial ones cut at the origin (`:80-87`,
  `finalize_scrollable_overflow` `:107-131`).
Its tests name the edge cases: `scroll_container_in_one_axis_clips_both_axes`, `clip_in_one_axis_does_not_clip_the_other`,
`wholly_unreachable_boxes_are_excluded_for_scroll_containers`, `end_side_overflow_is_captured_for_rtl_scroll_containers`,
`absolute_only_containers_include_scroll_container_end_padding` (`references/taffy/tests/hand_written/scrollable_overflow.rs:166-330`).

Our engine forked the older Taffy. `overflow.rs:7-52` is the old contribution (no end-padding-on-margin term,
no reversed origin). The CSS algorithms add the end padding to the **whole** union of a scroll container
(`flex.rs:2436-2447`, `stack.rs:1126-1133`, `row.rs:1529-1540`, `grid.rs:1731-1736`, `block.rs:788-797`,
`overflow.rs` `Union::rect`), so a descendant escape is padded; typed adds none (`typed.rs:2020-2040`). In RTL
flex, block, row and the leaf record contributions in an inline-start (mirrored) x frame
(`flex.rs:2280-2290`, `block.rs:1029-1039`, `row.rs:1506-1516`, `leaf.rs:287-296`), while typed and stack
record them physically. The orchestrator included the accumulator changes in issue 148.

## Rule adopted

The engine retains a rectangle in padding-box coordinates measured from inline start. A child's border box
and its visible overflow contribute separately from its in-flow margin bounds. Only those bounds receive
the parent's end padding. The block-end margin follows Chrome (the 70 × 30 golden), including where current
Taffy omits it. A descendant's border translates its padding-box overflow into its own border box before
propagation (the 113 × 107 golden). Opposing inline directions reflect that interval across the child's width.

Placement reads the retained rectangle, subtracts the viewport's client size and clamps each range to zero.
A handle still collects its direct children's positions and a virtual list accounts for the unbuilt rows.
An untracked scroller needs no child scan to get its range. ADR-0042's changed-child walk replaces escaping
edges when content shrinks and propagates a changed rectangle to placement.

The nested scroll, hidden, positioned, mixed-direction and padded cases have browser measurements in
`crates/gui/tests/chrome_layout/scroll_descendant{,_rtl}.chrome`. The per-axis clip rule remains ADR-0042 D127.
Transforms remain its second revisit condition.

## Round 2 measurements and model

The `scroll_inflow` Chrome 145 fixture measures ten scrollers. Blink takes a block or flex
item's normal-flow position before applying a relative inset. The shifted border still contributes
its physical edge. Blink appends the block-end margin to the collapsed end strut. On the reachable
side a negative margin can retract the padded flow edge as far as the opposite border. The shifted
150 px child therefore gives 100 px of travel, and the child with a −30 px end margin gives 50 px.
The 50 px grandchild with a 60 px collapsing margin gives 30 px. See
`box_fragment_builder.cc:303-350`, [CSS Position §3.3](https://www.w3.org/TR/css-position-3/#relative-position)
and [CSS 2 adjoining margins](https://www.w3.org/TR/CSS22/box.html#collapsing-margins).

Grid supplies its aligned track span before adding padding. Both a sparsely occupied 300 × 300 grid
and an empty second 100 px track extend the range. The independent test tree provides grid lines
and the normal-flow placements from a second layout with relative insets removed. Its model walks
adjoining block margins from the input tree. See Blink's `grid_layout_algorithm.cc:170-180` and
[CSS Grid overflow](https://www.w3.org/TR/css-grid-2/#overflow).

Chrome reaches `scrollTop = -100` in the column-reverse case. In the RTL row-reverse case the
reachable edge is physically to the right. The retained rectangle uses an inline-start coordinate
system, so the latter distance is negative in the handle's logical coordinates. The range and
input permission are distinct in Chrome. A programmatic jump can traverse the hidden horizontal
axis of the vertical scroller. See Blink's `layout_box.cc:3138-3165` and
[CSS Overflow 3](https://www.w3.org/TR/css-overflow-3/#overflow-properties).

The architect's follow-up is [the scroll-range root-cause design](research-2026-12-12-scroll-range-root.md),
D405–D409. The Chrome 145 fixtures in `chrome_layout/engine/scroll_inflow` exposed two differences
from the earlier reference model. A self-collapsing last block contributes the part of its end strut
that is still outside its flow position (20 px of travel in case 16). Overflowing, stretched
wrap-reverse lines fall back to flex-start (60 px on the reversed cross axis in case 13).
Taffy 0.15.1 treats this stretch fallback as safe start. Its current peer implementation distinguishes
stretch from the space-distribution keywords in `references/taffy/src/compute/common/alignment.rs:62-77`,
and exercises the reversed lines in `tests/hand_written/scrollable_overflow.rs:387-420`.
The 16 permission rows retain Chrome's computed overflow keywords and offsets after an actual DOM
jump, alongside the independently specified CSS Overflow 3 expectations.
