# SCROLL-OVERFLOW-RANGE r1: Claude review

**Verdict: FAIL.** Two IMPORTANT findings. Each has a code path and a repro that was run; the Chrome numbers were
measured in Chrome 145.

## F1 (IMPORTANT, architectural, regression): a vertical-only scroller now scrolls sideways
**Root cause:** the compositor decides whether an axis scrolls from the size of its range, not from that axis's
`overflow` style.

**Code path:**
- scroll_area.rs:791-795: the axis without a bar is set to `Overflow::Hidden`.
- place.rs:704: `scrolls` is true if either axis is Scroll.
- place.rs:756-760: `max.0 = own.right - client_width` is computed on both axes, with no check of the axis style.
- compositor/scroll.rs:787 (`held`) and :1658 (`wheel_takes`): a wheel is taken on any axis whose range is above 0.

**Effect:**
- Before, the range on a Hidden axis was almost always 0 (`max(0, 100-200)`).
- Now a 500 px label in a row gives `max.0 = 300`.
- In Chrome, user input never scrolls an `overflow-x: hidden` axis.

**Repro:** a vertical scroller (`overflow_x Hidden`, `overflow_y Scroll`, 200×100) with rows holding a 500 px label.
- The range is (300, 200).
- After a sideways wheel, the offset is (120, 0); it should be 0.

**Proposed new failure class, "Permission read from a magnitude":** a consumer decides whether something is allowed
from the size of a value, not from the style or state that grants it.

## F2 (IMPORTANT, systemic + class 35): the padded in-flow bounds are not Chrome's
**Root cause:**
- Each algorithm takes its in-flow bounds from the child's final box: its location after the relative inset, its own
  margin, and the item box.
- Blink takes them from the layout's own in-flow geometry: the offset before the relative inset, the block-end
  margin strut, and for grid the track area.
- The new model in `tests/common/scrollable_overflow.rs:84-96` repeats the same rule, so the referee agrees with the
  bug (class 35).

**Instances:**
- **(a) Relative inset:** flex.rs:2311, row.rs:1532, block.rs:1046. Blink box_fragment_builder.cc:317 uses the
  original offset, without relative positioning.
- **(b) Grid:** grid.rs:1573, :1810 pad each item's margin box. Blink grid_layout_algorithm.cc:170-180 uses the size
  of the tracks.
- **(c) Block-end margin:** block.rs:1019 reads the child's own `margin.bottom`. Blink box_fragment_builder.cc:303-315
  uses the end margin strut, which includes a margin collapsed through from a grandchild.

**Measurements** (scroller 200×100, padding 10):

| Shape | gui | Chrome 145 |
|---|---|---|
| Block child 180×90 at left 30, top 30 (relative) | (30, 40) | (20, 30) |
| Same child in a flex scroller | (30, 40) | (20, 30) |
| Grid with 300 px column and row tracks, one 50×20 item at start | (0, 0) | (120, 220) |
| `div > div(height 50, margin-bottom 60)` | (0, 0) | (0, 30) |

These four shapes should become Chrome fixtures in `scroll_descendant.html`.

## What holds
- **Incrementality:** 40 seeded edits on each of 4 shapes (LTR and RTL, block and flex column). Live `max` equals
  fresh, and scroll-to-end clamps. Passes plain and cold.
- **Task and L2F-GATES tests:** chrome_layout, scroll_overflow_range, and the L2F-GATES 3/3 all pass.
- **Tests outside the contract list that assert scroll ranges:** 7 pass, 1 ignored.
- **Readers of the frame:** only place.rs:756 reads `scrollable_overflow_rect`. Paint, a11y and lists read
  `Scroll.max`. No new walk per frame or per row.
- **Spec cases:** a nested scroller adds only its border box, clipping is per axis, the start side is unreachable, and
  out-of-flow boxes are not padded.

## NIT
- In RTL, Taffy keeps the scrollbar gutter on the right, while Chrome puts it on the left. gui never sets
  `scrollbar_width`, so nothing is affected today.
