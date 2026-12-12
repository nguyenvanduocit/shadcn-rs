# SCROLL-OVERFLOW-RANGE r1: Codex review (paseo 219dbedd)

**Verdict: FAIL.** Four IMPORTANT findings.
- Each one comes from a repro on the public `ScrollHandle`, run plain and with `GUI_COLD_CHECK=1`. Both runs gave
  the same mismatches.
- Each was measured in Chrome 145.
- The repro file is deleted.

| # | Where | Repro | gui | Chrome |
|---|---|---|---|---|
| 1 | place.rs:759 | A 100 px tall `column-reverse` scroller holds a 200 px child with `flex-shrink: 0` | range 0 px | 100 px (`scrollTop = -100`) |
| 2 | block.rs:1046 | A 100 px border-box scroller with 20 px bottom padding holds a 150 px child shifted by `position: relative; top: 50px` | range 120 px | 100 px |
| 3 | overflow.rs:157 | The same padded scroller holds a 150 px child with `margin-bottom: -30px` and no shift | range 70 px | 50 px |
| 4 | grid.rs:1821 | A 100 px grid scroller has two explicit 100 px rows and one 10 px item in the first row | range 0 px | 100 px |

Cause of each:
1. Placement takes the vertical range from the bottom edge only, so the upper half of the child cannot be reached.
2. The block path uses the shifted position for the padded in-flow bounds. The child ends at 200 px, but gui lets
   the user scroll 20 px past it.
3. The margin is clamped to zero before padding is added, which gives 20 px of extra scroll. Chrome's range ends at
   the child's border edge.
4. The grid fallback builds the retained rect from the child boxes only. The empty second track adds no edge, so gui
   cannot scroll to it.
