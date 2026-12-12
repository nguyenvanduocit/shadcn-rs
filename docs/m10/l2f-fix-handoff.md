# L2F-FIX engineer handoff

D425 supersedes D400's same-height rule for #1034. The root adapter leaves the ratio-dependent dimension for the block algorithm. Column flex base and content measurements start with indefinite block size and percentage basis. The cache distinguishes this probe from one where a ratio supplies the percentage basis. Final column placement supplies the flexed height. In a row, an item whose natural ratio height already fits the line keeps its natural percentage basis. An imposed stretch or min/max clamp still supplies the target height.

For #1040 grid requests hidden layout directly. An ordinary final layout request for a hidden child also goes through the recursive writer, bypassing cached output. The writer marks a changed layout as moved.

## Evidence

- Taffy applies the ratio before dispatch at `references/taffy/src/compute/mod.rs:228–255`. Its recursive hidden pass writes a whole zero layout at lines 472–486. Its grid fixture exercises a hidden fixed-size child at `references/taffy/test_fixtures/grid/grid_display_none_fixed_size.html:12–14`. Yoga lays out, hides and lays out again before checking that formerly nonzero fields clear at `references/yoga/tests/YGZeroOutLayoutRecursivelyTest.cpp:24–37`.
- Chrome 145, measured with `node crates/shadcn/verdict/layout.mjs engine/ratio_block`, gives 60 × 75 in block flow and under a flex row. Its auto-height flex column gives 60 × 60. The regression compares all three rectangles in each placement to its own part of the golden. Blink sets an indefinite initial block size when measuring a column item and clears the block percentage basis in `references/chromium/third_party/blink/renderer/core/layout/flex/flex_layout_algorithm.cc:799–810,886–894`.
- With the D425 assertion in place and before the flex change, plain and cold both gave column heights 75, 37.5, 60 against Chrome's 60, 30, 60. The row's first child also gave 37.5 against Chrome's 15. The existing `aspect_ratio_flex` Chrome fixture caught a forced max-height of 20 being lost during row placement; clamped items now retain that height.
- Before either fix the filtered tests failed. The root gave 60 × 30 and both nested engine cases gave 60 × 75. Seed 1040, edit 1, gave hidden child 4 order 5 live and 0 cold on all four schedules. Grid's preliminary order assignment survived a hit in the ordinary final layout cache.
- A deliberate variant returned `LayoutOutput::HIDDEN` without running the hidden writer. The generator caught stale layout on the first edit and order 3 versus 0 on edit 1, child 4. The variant was removed.
- Both L2F regressions, the flex column generator (300 seeds, three schedules, 40 edits) and `layout_matches_chrome` passed plain and with `GUI_COLD_CHECK=1`.

## Round 2 verification (D426)

`Ratio::find` checks the styled minimum on the ratio-dependent axis before applying the content-based automatic minimum. This preserves the distinction between `auto` and an explicit minimum, including a length that cannot yet resolve. Blink checks the logical minimum at `references/chromium/third_party/blink/renderer/core/layout/length_utils.cc:687`.

Chrome 145 measured two additional `engine/ratio_block` variants with `min-height: 0`, one in block flow and one in an auto-height column. Before the fix, `l2f_ratio_min_height_zero_matches_chrome` failed plain and cold with outer heights 75 / 75 / 60 (root / block parent / column parent), against 30 / 30 / 30. The column item itself was already 30. Both ratio tests now compare the enclosing parent's rectangle in each nested variant, as well as the item and its children.

The six reviewer tuples below give item height, first-child height and second-child y, in px. The same temporary probe ran against the layout engine at HEAD `69f2ffd6` (verified by a clean engine diff for that run) and against r2. Three cases still differ from Chrome and belong to RATIO #1108.

The three L2F contract tests, the 300-seed flex-column generator and the Chrome layout regression passed plain and with `GUI_COLD_CHECK=1` after the fix.

| Placement | HEAD | r2 | Chrome 145 (r1 review) |
| --- | --- | --- | --- |
| Auto-height column, item height 80 | (80, 40, 40) | (80, 40, 40) | (80, 40, 40) |
| 40px column, item flex-basis 10 | (75, 37.5, 37.5) | (60, 30, 30) | (60, 30, 30) |
| 200px row, flex-start items | (75, 0, 0) | (75, 0, 0) | (75, 15, 15) |
| 200px wrapping row, flex-start lines | (75, 37.5, 37.5) | (75, 37.5, 37.5) | (75, 15, 15) |
| Auto-height row | (75, 37.5, 37.5) | (75, 15, 15) | (75, 15, 15) |
| Auto-height row, item max-height 75 | (75, 37.5, 37.5) | (75, 37.5, 37.5) | (75, 15, 15) |

## Merge paths

- `crates/gui/src/layout/engine/mod.rs`
- `crates/gui/src/layout/engine/block.rs`
- `crates/gui/src/layout/engine/cache.rs`
- `crates/gui/src/layout/engine/flex.rs`
- `crates/gui/src/layout/engine/grid.rs`
- `crates/gui/src/layout/engine/sizing.rs`
- `crates/gui/tests/typed_layout.rs`
- `crates/gui/tests/chrome_layout/engine/ratio_block.html`
- `crates/gui/tests/chrome_layout/engine/ratio_block.chrome`
- `docs/m10/l2f-fix-handoff.md`

contract-tests: l2f_ratio_block_matches_chrome_in_each_placement, l2f_ratio_min_height_zero_matches_chrome, l2f_hidden_grid_edits_match_a_fresh_tree, flex_columns_lay_out_as_taffy_after_every_change, layout_matches_chrome
