# RATIO

The [r2 section](#r2) records the current contract, grid exception and verification.

## r1

D426 and [§9 of the layout research](../research-2026-12-12-layout-bridge-root.md) give the engine one owner for preferred aspect ratios.
This builds on the measure-then-place contract of e727091c, with 53184a1c on master.

### What changed

- `ratio.rs` owns the scalar. `transfer` uses the sizing box. `transferred_min_max` moves
  definite limits to an auto axis, honors the destination limits and lets a conflicting
  minimum win. Root, general grid and absolute positioning use style adapters to keep
  Taffy from freezing both dimensions before the box can measure.
- `Ratio::find` requires a usable ratio and one definite axis. On the dependent axis
  `automatic_minimum` checks for an automatic, content or intrinsic size, an automatic
  minimum, a non-replaced box and non-scrollable overflow. `settle` caps the content
  floor at the maximum and respects padding and border. See the
  [CSS Sizing 4 automatic minimum](https://drafts.csswg.org/css-sizing-4/#aspect-ratio-minimum).
- `initial_block_size` supplies the percentage basis before content growth. A column
  content probe can leave it indefinite (D425). A parent can impose a size by flexing
  or stretching. Natural line sizing, including equality with a maximum, preserves the
  initial basis. The tentative run measures. Only the settled run places (ADR-0055).
- Block, flex, grid, leaves, typed layout and the fast paths consume the shared rules.
  The cache distinguishes the indefinite question. `tools/check.sh` scans engine Rust
  files for direct ratio reads, Taffy transfers and local ratio arithmetic. Failure
  class 58 records how to test the ownership rule.

### Peer evidence

Searched with `target/refx/release/refx peers "aspect ratio" -a layout`. Paths below
are relative to `references/chromium/third_party/blink/renderer/core/layout/` for Blink
and `references/taffy/` for Taffy.

- Blink `length_utils.cc:283-310`, `:700-740` transfer the sizing box and limits.
  `length_utils.cc:687-689`, `:850-876` gate the content minimum. `:934-944`,
  `:1748-1751` and `:1819-1836` connect initial geometry to the child percentage size.
  See also `length_utils_test.cc:654-675`.
- Blink `flex/flex_layout_algorithm.cc:761-805`, `:927-965` and `:1190-1211`
  separate a measurement from imposed sizes and a ratio transfer.
  `grid/grid_layout_algorithm.cc:438-461` checks when ratio sizing affects grid sizing.
- Taffy `src/compute/mod.rs:216-255`, `src/compute/grid/types/grid_item.rs:335-430`,
  `src/compute/grid/alignment.rs:149-189,298-368` and `src/compute/oof.rs:541-573,656-721`
  resolve lengths in the parent. A prematurely known second axis skips measurement.
  Compare `src/compute/leaf.rs:41-64,154` and
  `tests/xml/block/block_aspect_ratio_fill_max_height__border_box_ltr.xml:4-13`.

### Chrome referee and issue evidence

`node crates/shadcn/verdict/layout.mjs engine/ratio_matrix --stdout` captured Chrome
145 at 800 × 600. Each case gets an independent engine root. The test subtracts the
page stacking offset and checks every descendant's position, size and depth.
The first 528 cases failed on 120 rows (254 rectangles) before the engine edits.
The measured leaf also returned 20 × 72 instead of 20 × 20 with an explicit minimum.
Seed 58 failed at step zero with a 28.846153 px child instead of 15 px.

| Issue | Matrix evidence | Before | After, matching Chrome |
| --- | --- | --- | --- |
| #1102 | `grid-block-autopct` | 60 × 30 | 60 × 75, children 15 and 60 at y = 0 and 15 |
| #1103 | `root-block-automax-height:20px;pct` | 40 × 20 | 60 × 20, children 10 and 60 |
| #1104 | `root-flex-autopct`, `block-flex-autopct`, `row-flex-autopct` | children 28.846 and 46.154 | 60 × 75, children 15 and 60 at y = 0 and 15 |
| #1108 | `start200-block-autopct`, `wrapStart-block-autopct`, `row-block-automax-height:75px;pct` | first child 0 or 37.5 | 75 high with basis 30 and first child 15 |

The wrapping line in #1108 uses `align-content:flex-start`. A separate control with
default line alignment stretches to 200 in Chrome. The matrix also exposed 24 failing
absolute cases and three failing inset controls when Taffy still owned that transfer.
The reverse transfer control `source-root` initially collapsed a percentage child to
zero. The box now keeps the styled 30 px source height and the child is 15 px.

### Broken variants

- Removing the dependent minimum's `is_auto()` check failed 102 of the then 603
  Chrome rows (212 rectangles). The seeded typed/CSS test also failed at 75 px
  versus 30 px even though the live and cold layouts agreed. It makes 64 edits
  per schedule to minimum and container display and checks both against Chrome.
- A direct `style.aspect_ratio()` in `stack.rs` failed the D426 scan with the source
  location and exit 1. Both mutations were reverted.
- The provisional placement variant still trips the one-placement check. With
  identical initial bases, a cache hit could hide a second placement. Only the
  broken run now bypasses those children's caches, including on generated trees.

### Verification on macOS

All filtered runs used `SHADCN_RS_AGENT=RATIO`, plain and with `GUI_COLD_CHECK=1`.

- `class58_ratio_matrix` passed all 661 cases. There are 13 placements × 3 inner
  displays × 16 combinations of minimum, maximum, percentage child, scrollability
  and definite height, plus 37 controls for column sizing, inline transfers,
  clamping, insets and definite source heights.
- The 58 existing Chrome fixtures retain their 57 matches and the existing
  `text_single_line` font advance exception. All 23 one-pass and 9 typed files pass.
  All 6,688 Taffy fixtures match. No new exceptions or `better.tsv` changes.
- During development, 12 text fixture differences and later 32 absolute fixture
  differences prompted replays of the original HTML with Taffy's Ahem CSS in
  Chrome 145, both directions and both box models. A block's text can grow to
  40 × 60 where the flex and grid examples have 40 × 20 boxes. The absolute
  `*_fill_max_height` example is 50 × 16.65625 with scroll height 90. The parent
  must constrain the fit-content space before measuring that text.
- The filtered leaf, cache, positioning, baseline, bridge, ratio and pass-count
  checks passed. The typed generator passed 637 seeds × 24 edits × four schedules
  in both modes. The ratio range is reproducible with
  `TYPED_FROM=2000000 TYPED_SEEDS=2000075`.
- `cargo run -q --release --locked -p gui --example layout_bench -- 5000 measure`
  reported 60,003 nodes. Sequential and parallel (seven layout threads) each had
  **170,007 layout misses and 60,000 leaf measures**. These are counts only.
- Gate command is `SHADCN_RS_AGENT=RATIO tools/check.sh` with the paths below.
  The first scoped run passed. The scoreboard warned about project-wide engine
  debt. The RATIO card has no open issues.

## r2

D433 and D434 supersede the r1 rules and grid result above. This revision follows
[§9.1](../research-2026-12-12-layout-bridge-root.md) on top of 9328b80c.

### What changed

- `ratio.rs` owns the private scalar in `Ratio`. An ordinary `StyleView` returns
  `None` for Taffy's ratio property. The real value travels as an opaque type,
  including natural image ratios. Only `get_grid_child_style` asks for the
  general-grid view. The token scan covers all Rust files under `layout/`
  except `engine/ratio.rs`, which also holds that adapter.
- Limits transfer from block to inline for auto sizing, including shrink-to-fit
  and implicit stretch. A flex main size or explicit stretch keeps its own
  constraints. The column content suggestion alone can take a tentative
  inline-to-block clamp. Own limits cap the content floor. A transferred maximum
  cannot reduce it. A flex text box can keep overflowing wrapped text outside
  its stretched line, while a block paragraph can grow.
- The shared transfer starts as soon as the width is known, including a width
  measured from content. An open block size takes the initial ratio height
  before content contributes. A natural cross size returned during placement
  leaves that percentage basis intact. An imposed size can replace it. Column
  content measurement still observes D425.
- The root uses the viewport for all container displays. Absolute positioning
  supplies the containing block before resolving percentage limits. The owned
  grid path handles fit-content and an auto track's content-based minimum.
  `LayoutRun` is in the closure inventory as a synchronous engine borrow.
- The layout generator has a separate range starting at seed 5,000,000. It
  changes the ratio, contexts, explicit zero minimum, px and percentage limits.
  `class58_generator_ratio_edits` runs eight seeds × 64 edits × four schedules.
  The longer filtered generator includes 37 new seeds in 674 × 24 × four.

### Peer checks

Used `target/refx/release/refx peers "aspect ratio" -a layout`. Paths use the
same bases as the r1 citations. Blink `length_utils.cc:671-720,776-804,826-880`
separates transferred inline constraints, the automatic minimum and the block
size computed from a resolved width. See `block_node.cc:1145-1160` for intrinsic
contributions, `flex/flex_layout_algorithm.cc:772-796,927-967,1174-1181` for
stretch, column measurement and ignored main-axis transfers, and
`grid/grid_layout_algorithm.cc:438-461` for the grid dependency.
Taffy `src/compute/mod.rs:210-279` supplies root sizes and
`src/compute/oof.rs:350-404,504-520,541-573,694-721` returns measured sizes
during placement. Its `src/compute/grid/types/grid_item.rs:335-363` and
`src/compute/grid/alignment.rs:345-375` resolve the area and fix both axes.

### Reviewer evidence

Commands used plain cargo with `SHADCN_RS_AGENT=RATIO`, then the same filters
with `GUI_COLD_CHECK=1`. Both initial runs of the new Chrome referee on r1
reported 319 differing rectangles. All 12 Codex rows and nine Claude failures
reproduced, as did #1119. Claude's two matching controls stayed green.

| Named rows | Chrome 145 and r2 |
| --- | --- |
| `absolute`, `inner_row`, `line`, `wrap` | 60 × 75, 60 × 60, line height 75, first child 15 in the wrap |
| `reverse`, `column`, `issue_1119` | 120 × 30, 400 × 20, 100 × 20 |
| `grid_pct`, `inset_pct` | 80 × 40 and 40 × 20 |
| `pct`, `fit` | First child 15 and 0 |
| `root_flex`, `root_grid` | 60 × 75 and 60 × 60 |
| `column_start`, `grid_start`, `absolute_block`, `absolute_flex`, `root_fit_content` | 100 × 50 |
| `grid_start_text`, `grid_start_paragraph`, `column_start_text` | 84.5 × 42.25 within one LayoutUnit plus 0.001 px |
| `grid_rows_20%`, `grid_rows_20px`, `absolute_pct_max`, `absolute_pct_min` | 40 × 20 for the maxima and 60 × 30 for the minimum |

The alias from Codex escaped the old scan in both runs. The new test feeds
three snippets to the actual scan and requires a failure at `stack.rs:1`.
The `Ratio` doctests compile construction, reject a private field read and
reject multiplying a renamed ratio by a scalar. The style test checks an
aliased method directly. The closure inventory first reported the missing
`LayoutRun` row and then passed in both modes. A separate word with a
24 px transferred maximum reproduced a 24 px width for a 30 px minimum.
It now gets 30 px, or 26 px with its own 26 px maximum.

The image harness originally set Taffy's replaced flag in addition to
the real image measure. Removing the redundant flag to exercise the GUI
path turned `cover-2199` and `cover-2206` red in both modes. An auto or
fit-content image root became 800 × 400. The adapter now reads
`Measure::replaced` and both roots retain their natural 20 × 10.

### Chrome generation and scope

The temporary review list was deleted. `ratio_cases.py` reconstructs the
12 × 4 × 23 seed from the reviews and §9.1. It adds the 25 named cases
independently and covers every feasible pair across the seven factors and
every feasible triple of the first four. The projection checks account for
the available auto-width sources per placement and the absence of child
boxes in text and image leaves. Both generated inputs are checked byte for
byte. Reproduce the HTML and goldens with the following stdout commands.

```sh
python3 crates/gui/tests/chrome_layout/engine/ratio_cases.py
python3 crates/gui/tests/chrome_layout/engine/ratio_cases.py --general-grid
node crates/shadcn/verdict/layout.mjs engine/ratio_cases --stdout
node crates/shadcn/verdict/layout.mjs engine/grid_ratio --stdout
node crates/shadcn/verdict/layout.mjs engine/ratio_matrix --stdout
```

- `class58_ratio_cases` checks 2,128 rows including all 1,104 seeds and
  all reviewer geometries. `class58_ratio_matrix` checks 661 rows. Fixed
  and fractional tracks exercise the owned grid path. All three Chrome goldens
  compare byte for byte on recapture. The tests check the placement
  bound and every box's position, dimensions and depth.
- **#1102 is superseded for the implicit grid by D434 and GRID-RATIO #1121.**
  The r1 ledger entry predates this decision. The exact no-template
  `grid-block-autopct` gets 60 × 30 against Chrome's 60 × 75. The engine
  grid gets 60 × 75, with the children at 0 and 15. The general-grid
  exception retains Taffy's ratio, which keeps the named percentage
  regression tests green. `grid_ratio_1121_general_grid_item_sizing` is
  the one ignored test, in a separate fixture with 166 generated rows and
  all 53 original no-template cases. Running it explicitly with
  `--ignored grid_ratio_1121` failed on 80 rows (165 rectangles) in each
  mode. There are no per-row waivers.
- #1103, #1104 and #1108 still match the r1 table. #1119 now follows
  Chrome. #1120 is covered by both the scan and type checks. The guard
  reports no open RATIO issues.

### Mutation evidence

Each mutation was applied separately and reverted. Counts below are
differing rectangles in `class58_ratio_cases`, identical plain and cold.

| Mutation | Differences | Example |
| --- | ---: | --- |
| Transfer an inline maximum into the block maximum | 185 | `absolute` collapses to 30 high |
| Let a transferred maximum cap the content minimum | 5 | `reverse` becomes 60 wide, #1119 becomes 40 wide |
| Use measured height as the percentage basis | 245 | A 75 px box gives its child 37.5 instead of 15 |
| Require an axis known before content | 54 | `column_start` becomes 10 high |
| Skip the min-auto precondition | 146 | A zero minimum lets content enlarge the box |

### Verification

The 58 pre-existing Chrome fixtures keep the existing font advance
exception. The 23 one-pass fixtures, nine typed files and all 6,688
Taffy comparisons pass in both modes. Replaying the affected Ahem text
fixtures with Chrome 145 confirmed Taffy's boxes and overflow in both
directions and box models. No new `better.tsv` entry was needed.
The filtered leaf, cache, positioning, pass, bridge and generator tests,
`every_kept_closure_is_reviewed`, and the Ratio and NodeStyle doctests
passed plain and cold.

`cargo run -q --release --locked -p gui --example layout_bench -- 5000 measure`
reported 60,003 nodes and **170,007 misses and 60,000 leaf measures** on
each of sequential and seven-thread parallel schedules. The one-minute
loads at the two launches were 6.45 and 6.11 on 10 CPUs. The counts
held after the image-root change. These are counts only.

The scoped `SHADCN_RS_AGENT=RATIO tools/check.sh` with the paths below
passed on 9328b80c, including the ownership scan and Clippy. The scoreboard
warned about project-wide engine debt (20 to 37). Forge reported the LLVM
fallback for gui. Checks ran serially after concurrent Cargo invocations
contended on per-unit locks.

### Merge paths

```text
crates/gui/src/layout/boxstyle.rs
crates/gui/src/layout/engine/block.rs
crates/gui/src/layout/engine/cache.rs
crates/gui/src/layout/engine/cache_precision_tests.rs
crates/gui/src/layout/engine/flex.rs
crates/gui/src/layout/engine/grid.rs
crates/gui/src/layout/engine/inline.rs
crates/gui/src/layout/engine/leaf.rs
crates/gui/src/layout/engine/mod.rs
crates/gui/src/layout/engine/ratio.rs
crates/gui/src/layout/engine/row.rs
crates/gui/src/layout/engine/sizing.rs
crates/gui/src/layout/engine/stack.rs
crates/gui/src/layout/engine/trace.rs
crates/gui/src/layout/engine/typed.rs
crates/gui/src/layout/engine/typed/tests.rs
crates/gui/src/layout/leaf.rs
crates/gui/src/layout/tests.rs
crates/gui/src/style.rs
crates/gui/tests/chrome_layout.rs
crates/gui/tests/chrome_layout/engine/grid_ratio.chrome
crates/gui/tests/chrome_layout/engine/grid_ratio.html
crates/gui/tests/chrome_layout/engine/ratio_cases.chrome
crates/gui/tests/chrome_layout/engine/ratio_cases.html
crates/gui/tests/chrome_layout/engine/ratio_cases.py
crates/gui/tests/chrome_layout/engine/ratio_matrix.chrome
crates/gui/tests/chrome_layout/engine/ratio_matrix.html
crates/gui/tests/process_state.rs
crates/gui/tests/typed_layout.rs
docs/failure-classes.md
docs/m10/ratio-handoff.md
tools/check.sh
```

contract-tests: class58_ratio_cases, class58_covering_array, class58_ownership_rejects_method_references, class58_only_the_general_grid_adapter_exposes_a_scalar, class58_generator_ratio_edits, class58_transferred_max_cannot_cap_a_words_minimum, every_kept_closure_is_reviewed, class58_ratio_matrix, class58_ratio_minimum_edits, class58_floor_requires_a_dependent_axis_and_all_automatic_minimum_conditions, class58_transfer_uses_the_sizing_box_and_the_stronger_minimum, class58_leaf_explicit_minimum_disables_the_content_floor_on_either_axis, l2f_ratio_block_matches_chrome_in_each_placement, l2f_ratio_min_height_zero_matches_chrome, the_gate_catches_both_items_of_a_baseline_row_laid_out_twice, the_referees_catch_a_ratio_run_that_lays_out_what_it_drops, typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit, taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree
