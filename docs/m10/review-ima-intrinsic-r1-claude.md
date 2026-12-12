# IMA-INTRINSIC r1 Claude review

**Verdict: FAIL.** The four repros failed the same way plain and with `GUI_COLD_CHECK=1`. The repro file is deleted.

## F1 (IMPORTANT, class 58, systemic): flex intrinsic widths re-derive item rules with preconditions missing

`flex_widths` in `intrinsic.rs` re-derives three flex-item facts with fewer conditions than the layout path:

- stretch eligibility;
- the used flex basis;
- the item's own width keyword.

Blink avoids this by reusing `ConstructAndAppendFlexItems(Phase::kRowIntrinsicSize)` (`flex_layout_algorithm.cc:2925-2931`).
Here, the container's intrinsic width disagrees with the width the same item is then laid out at.

- **(a) An item with an auto cross margin is stretched for its contribution.**
  - Where: `intrinsic.rs:589-599`, `mod.rs:1784-1787`, `1814-1818`. The layout path checks for auto margins at
    `flex.rs:997-999`. Blink: `ResolvedAlignSelf`, `flex_layout_algorithm.cc:277-288`.
  - Case: a height-100 row with an item that has `aspect-ratio:1` and `margin-top:auto`.
  - Result: ours is 100 wide, Taffy gives 0, and the item is laid out at 0x0.
- **(b) The flex basis ignores box-sizing.**
  - Where: `intrinsic.rs:582`. The layout path adds the adjustment at `flex.rs:1024-1026`. Blink:
    `flex_layout_algorithm.cc:2971-2972`.
  - Case: a content-box item with 10 px padding on each side and basis 50.
  - Result: ours is 50, Taffy gives 70, and the item is laid out at 70.
- **(c) Content-keyword widths on flex items are not applied.**
  - Where: `block_widths` selects the keyword (`intrinsic.rs:547-552`); `flex_widths` passes the raw pair through
    (`:601-630`).
  - Case: an item with `width:min-content` in a max-content row. Ours is 77, Taffy gives 21.
  - Case: an item with `width:max-content` in a min-content column. Ours is 21, Taffy gives 77.

## F2 (IMPORTANT): five seeded Taffy-oracle tests are red, and none is on the contract-tests line

- `flex_rows::flex_rows_lay_out_as_taffy_after_every_change`: seed 1 root is 1399, the oracle gives 1233.
- `flex_columns::flex_columns_lay_out_as_taffy_after_every_change`: seed 5 is 653 vs 784.
- `flex_wrap::wrapping_flex_lays_out_as_taffy_after_every_change`
- `grid_rows::grid_rows_lay_out_as_taffy_after_every_change`
- `block::block_flow_lays_out_as_taffy_after_every_change`

All five exit 101. Most mismatches are cold initial root widths. D375 requires these tests either green or a
documented Chrome exception.

## NIT

- `has_pair` (`intrinsic.rs:296`) is false for nodes answered from a fixed width or a ratio. Workers treat those as
  misses, which costs performance only.
- `trace::intrinsic` counts only horizontal questions, so the `counts[4] == 0` assertion relies on `intrinsic_parent`
  alone.

## Checked with no finding

- **Width-only key soundness.** Apart from the extra height key in F1(a), the width-only keys are sound.
- **Block keyword vs available height.** Block children always get max-content available height, so a block's
  keyword cannot drop the available height.
- **A wrapping column in max-content space** matches Taffy.
- **A percentage flex basis** resolves as Chrome does (91).
- **The engineer's 11 `intrinsic_` tests** pass plain and cold, and both broken variants are caught.

## Classes

- **58:** F1.
- **11:** `cold_answer` runs the same `intrinsic::width`. It catches stale caches, not algorithm errors, so only the
  external Chrome, Taffy and Blink comparisons found F1.

**FAIL**
