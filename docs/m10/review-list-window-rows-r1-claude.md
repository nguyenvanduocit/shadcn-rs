# LIST-WINDOW-ROWS r1: Claude review

**Verdict: FAIL.** The 11 filtered contract tests pass, plain and with `GUI_COLD_CHECK=1`. The repros below failed.
The repro file `repro_list_window_rows_claude.rs` has been deleted.

## IMPORTANT 1 (architectural): a zero-height run longer than the visible budget breaks jumps, the wheel and cold equality, and can leave the viewport blank

**Code path:** `crates/gui/src/list/virtual_list.rs`.
- `bound_window` (1642-1667): `visible = ext.window_start(top)` includes the zero rows at the leading edge. Then
  `start = preferred + 1 - limit` and `stop = start + limit`, so the slice is one contiguous block that ends at
  `preferred`.
- `compute_at` (1517): `preferred` is `anchor.row`.
- Result: when a zero run longer than V_ROWS touches the viewport, the zero rows use up the budget, and the
  positive-height rows inside the viewport are not built. The scroll position then clamps to what was built.

**Repro:** 4,000 rows of 24 px, rows 40..3039 at 0 px, a 400 px viewport, default prefetch.
- **Wrong landing.** `scroll_to_row(30)` settles at top 560 with row 30 at y=160. The control (100 zero rows) gives
  top 720 with row 30 at y=0. This breaks D413: a request lands on its row.
- **Frozen wheel.** Ten wheel steps of +24 px leave top at 560. Only the window moves (13..431 up to 23..441). The
  11th step jumps 424 px.
- **Blank viewport.** At top 960 the window is 2384..3041, and 47 of 50 sampled pixels are unpainted, because rows
  3041..3056 (24 px, inside the viewport) are not built.
- **Cold mismatch.** With `check_cold(true)` the structural referee fails at the jump: the source lists keys 6..679,
  but the mount holds 13..430. Class 11, and it breaks D452 (3).
- **Head fixture:** 8 px head, 120 zero rows, 500 px tail, 25 px viewport. `scroll_into_view(118)` moves `view_top`
  from 0 to 8 and leaves the sampled pixels white.

**Why the tests miss it.** In `row_budget_frame`, the 500 px tail sits inside the 25 px viewport, but the expected
rows are `0..limit`. The referee expects the visible tail to be missing, so it agrees with the bug.

**This needs an architect ruling.** D452 (1) does not say which visible rows the budget keeps. Rows of at least
1 device px that intersect the viewport always fit within V_ROWS. A single contiguous range cannot keep them when a
zero run sits between them. D452 rejected collapsing the run, but it did not rule on a window made of two ranges.

**Proposed new class:** "A second bound that disagrees with the first's geometry."

## IMPORTANT 2 (minor; classes 20, 37): the debug fault fires on ordinary lists, then its latch hides the real misuse

`virtual_list.rs:3355` arms the fault whenever `w.clipped` is set, and `3418-3425` reports even when the count is 0.
- Two lists with no zero rows print "reached its row budget (0 built rows below one device pixel)": 3 px rows in a
  1,000 px viewport, and 24 px rows in a 7,000 px viewport.
- When the same 3 px list then collapses to 0 px (1,000 sub-pixel rows), no fault fires, because of the latch
  `fault.is_none()`.

Fix: report only when the count is greater than 0, or only when the visible side was clipped.

## NIT
1. **Generator.** `replay` (`list_outputs.rs:1173`) uses only 24 px rows. `row_budget_frame` is a fixed shape. Add
   jumps, the wheel and inserts across a zero run longer than V_ROWS with positive rows on both sides.
2. **Cost.** `bound_window` runs `window_start`, `row_at` and up to 3 `offset_of` seeks, each O(log n), per
   `compute_at` call even when nothing is clipped. D453 (5) allows at most 2 compares per side. This cost is per
   interaction, not per row or per frame.
3. **Fault.** `field::fault` gets only the type name of the enclosing function. `RowSource.site` is available, as
   `row_role_fault` uses. The count covers only the built rows of the placement.
4. **Anchor index.** When rows collapse to 0 px, the anchor index jumps from 0 to 590 at top 0 with no input. Nothing
   visible changes.

## PLAUSIBLE
- **Late jump after a collapse.** `scroll_to_row(2000)` is not applied in its "jump" frame #5. It is applied in frame
  #6, which has no cause.

## #1156
The list cases rose +1.83 to 2.85%, and the control `flat_same_nodes`, which has no list, rose +2.42%. Steady list
counters stay 0. This fits build or tree drift, not list work, so filing it to PERF-DX is correct. I did not
re-measure.

## Already correct
- The fault is debug-only, once per list, and never consumed by a fork.
- Jumps into an all-zero run reach row 2000 through `scroll_into_view`, `scroll_to_row`, `scroll_to(Anchor)` and
  `scroll_to_row_centred`, and the cold check passes.
- A repeated `scroll_into_view_inset` returns false.
- A scale change updates the budget on the layout pass, and the next `compute_at` uses it.

## Failure classes probed
9, 11, 13, 20, 34, 37, 59/60.
