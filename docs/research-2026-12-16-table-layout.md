# Research: table layout (TABLE-LAYOUT, #290, #1174), 2026-12-16

Task TABLE-LAYOUT, engine lane (layout). The design is D352 in `docs/decisions.tsv`. This note reads how three
peers lay out an auto table, and where each one breaks. It names the rule we adopt and the one gap in prior art
that this project's goals leave.

## The failure

- **#1174 (cove, 2026-12-16).** The table is a chatcn markdown table with columns Test | Before | After. One
  first-column cell is the inline-code identifier `send_to_a_slow_starting_session_is_not_reported_unreachable`.
  That cell paints over the Before column.
- **Cause.** `crates/chatcn/src/content/table.rs` `body()` builds one grid per row, on equal `Track::Fr(1.0)`
  tracks with a minimum of 120 px per column.
  - A row's grid cannot see the other rows' cells, so it sizes its tracks without the identifier's min-content
    width.
  - Even if it could, a per-row `Auto` track would size each row separately, and the columns would not line up.
- **#290.** The same defect appears in shadcn's `table`, `table_row` and `table_cell` (STY-MAIA, DataTableDemo
  #330): the caller states `columns: &[Track]`, so an `Auto` column cannot be shared across rows.
- **What the reference does.** chatcn React (`registry/ui/table.tsx` v0.2.0) and shadcn React render an HTML
  `<table>`, which uses auto layout:
  - Each column is as wide as the min-content width of its widest unbreakable cell.
  - The table grows past its container, and the container (`overflow-auto`) scrolls.

## How peers do it

### Blink (LayoutNG tables), `references/chromium/third_party/blink/renderer/core/layout/table/`

1. **Column constraints come from every cell of every section.**
   - `table_layout_utils.cc:1453` ComputeColumnConstraints calls `:398` ComputeSectionInlineConstraints for each
     section. That function walks rows and cells directly, so the table reaches its grandchildren.
   - Each cell's constraint comes from `table_layout_algorithm_types.cc:121` CreateCellInlineConstraint:
     - Its min-content and max-content widths, from the cell's own ComputeMinMaxSizes in a measure cache slot
       (`:139-167`).
     - The min is raised to `min-width` (`:173-187`).
     - The max is `width` when one is set, and is capped by `max-width` (`:189-197`).
     - The constraint is "constrained" when `width` is set (`:198`).
   - Cells of one column merge by `:236` CellInlineConstraint::Encompass and `:260` Column::Encompass:
     - A constrained cell's max wins.
     - An unconstrained cell then adds only its min.
2. **Spanning cells.**
   - `table_layout_utils.cc:88` ApplyCellConstraintsToColumnConstraints sorts colspan cells by span, then by
     start (`:131-139`).
   - `:1829` DistributeColspanCellsToColumns runs `:1010` DistributeColspanCellToColumnsAuto for each one:
     - It spreads the cell's percentage over the non-percent columns by their max (`:1047-1094`).
     - It spreads the cell's min, then its max, through the width distribution itself (`:1110-1127`). Each
       column keeps at least what it had.
   - `:65` EnsureDistributableColumnExists makes at least one column of a span take a share.
     - Columns that no cell starts in are "mergeable" and take nothing.
     - The comment block at `:33-63` explains why: without it, a span over only-spanned columns would collapse.
   - An auto table grows by one column per cell, whatever the cell's span. A span past the last column is
     clipped (`table_layout_utils.h:155` ComputeMaxColumn).
3. **The table's width.**
   - `table_layout_utils.cc:1746` ComputeGridInlineMinMax computes GRIDMIN and GRIDMAX:
     - It sums the column mins and maxes.
     - It estimates a max from the percentages.
   - `table_layout_algorithm.cc:254` ComputeAssignableTableInlineSize:
     - A fixed inline size is used as given.
     - Otherwise the used width is at least GRIDMIN (`:271-282`).
   - The table is therefore never narrower than GRIDMIN, even inside a narrower parent. Its column locations
     come out wider than its box (`:563-572`).
4. **Distribution.** `table_layout_utils.cc:466` DistributeInlineSizeToComputedInlineSizeAuto implements CSS
   Tables 3 §3.9.4:
   - There are four guesses: min, percent, specified and max (`:481-528`).
   - The first guess that reaches the target is interpolated in proportion to each column's growth between
     guesses.
   - Past max, auto columns grow by their max; else fixed columns grow (when the target is constrained); else
     percent columns.
   - Rounding is assigned to the last column that took a share, so the sizes sum to the target exactly.
   - An exact match with the max guess copies each column's max untouched (`:600-611`). This avoids a
     rounding wrap, the bug its test `DistributeColspanAutoExactMaxSize` pins.
5. **Rows read the columns from the constraint space.**
   - `table_constraint_space_data.h:22` TableConstraintSpaceData carries `column_locations` (`:177`), plus
     sections, rows and cells, to the section and row algorithms.
   - `table_row_layout_algorithm.cc:38-175` places each cell at `column_locations[start].offset`.
   - The data compares equal (`:99`), so a section's or row's cached layout is reused only when the table data
     is unchanged.
   - The table caches its column constraints on the layout object (`table_node.cc:29-41`,
     `layout_table.cc:158-171`) and drops them when the constraints are dirty.

**Tests and bugs.**
- `table_layout_utils_test.cc`: `:55` DistributeColspanAutoPercent, `:93` ...SizeUnconstrained,
  `:121` ...SizeConstrained, `:149` ...ExactMaxSize, `:187` ComputeGridInlineMinMax.
- `layout_table_test.cc`: `:207` WidthPercentagesExceedHundred, `:230` CloseToMaxWidth,
  `:260-298` OutOfOrderHeadAndBody, OutOfOrderFootAndBody and OutOfOrderHeadFootAndBody.
- crbug 531752 (`table_layout_utils.cc:1097`): Firefox and Chrome differ on colspan min distribution.
- crbug 313072 (`table_layout_algorithm.cc:233,341`): `IsAuto` handling of a table's width.

### Servo (layout 2020), `references/servo/components/layout/table/layout.rs`

- **The table lays out every cell itself.**
  - `:269` compute_cell_measures, `:467` compute_column_measures, `:559` distribute_colspanned_cells_to_columns
    (sorted by span: tests `:3117`, `:3143`), `:649` compute_grid_min_max, `:760` distribute_width_to_columns
    (the spec's text quoted step by step, `:767-799`), `:1073` layout_cells_in_row.
  - Row and row-group boxes are derived afterwards from the row and column dimensions: `:2544` get_row_rect,
    `:2560` get_row_group_rect.
  - Rows and groups therefore have no layout of their own, only fragments.
- **Where it breaks.**
  - `:496-497` TODOs: column elements' lengths, and fixed layout, are not in the measures.
  - `:1505` "should first distribute space to row groups and then to rows".
  - `:1585-1590` "a pretty large hack" for the grid's size, and broken orthogonal flows.
  - `:2868` "this should be cached": no constraint cache.
  - csswg-drafts 4418 (`:1256`, `:1341`): row height distribution follows LayoutNG, not the spec.

### Ladybird, `references/ladybird/Libraries/LibWeb/Rust/src/layout/table_formatting_context.rs`

- **The table formatting context owns everything.**
  - `:907` calculate_table_grid builds the slot grid, with spans (`:713-805` the slot cover).
  - `:1926` compute_cell_measures, `:2350` compute_table_measures, `:538` distribute_inline_size (the spec's
    steps as comments).
  - `:3568` position_row_boxes places row boxes at the columns' summed width, after the cells.
  - `:1290` reuse_inline_layout keeps the inline pass when the input is unchanged.
- **Bug-named tests** (`references/ladybird/Tests/LibWeb/Layout/input/table/`): `avoid-div-by-zero-in-table-measures.html`
  (a lone colspan=2 cell: every column's max is 0), `colspan-overflow-crash.html` and `col-span-crash.html` (a
  span past the grid), `missing-cells-with-span.html`, `colspan-width-goes-to-unconstrained-columns.html`,
  `infinite-padding.html`, `clip-spans-to-table-end.html`. WPT `css/css-tables/width-distribution/` and
  `colspan-001/002`.

### WebKit

- The WebKit checkout in `references/webkit` holds only `Source/WebCore/platform`, not `rendering/`, so
  `AutoTableLayout.cpp` is not available to cite. Blink's legacy `AutoTableLayout` derives from it. LayoutNG
  replaced it with the code above, and its tests carry the legacy differences
  (`table_layout_utils.cc:1077` "Legacy forces max_inline_size to be at least 1px").

### Taffy

- Taffy has no table algorithm. `Display` is Block, FlowRoot, Flex, Grid or None
  (`references/taffy/src/style/mod.rs:251-266`).
- Its only table hook is `is_table()` (`:224-227`): a block parent does not stretch a table wrapper box.
- gui's grid `Auto` tracks size within one grid, and per-row grids cannot share contributions (D352).
  Subgrid was rejected in D352: rows would still need table distribution, through two subgrid levels.

## The rule we adopt (prior art, no change)

- **The distribution rules are Blink's**, ported to f32 in `crates/gui/src/layout/engine/typed/table/columns.rs`:
  - cell constraints;
  - column merge;
  - colspan spreading (sorted, a distributable column ensured, a span clipped to the grid);
  - GRIDMIN and GRIDMAX;
  - the four-guess distribution with the remainder assigned to the last column, and the exact-max copy.
- **Blink's unit-test numbers are our unit tests**: `typed/table/columns/tests.rs`.
- **Rows read the column grid from their table, as Blink's rows read TableConstraintSpaceData.**
  - The grid is written on each row node.
  - A different grid drops the row's cache, as Blink's comparison at `table_constraint_space_data.h:99` does.
- **Each node keeps its own algorithm and cache.** We did not take Servo's and Ladybird's shape, where the table
  lays out every cell and derives the row boxes. That shape would bypass the engine's per-node machinery
  (relayout boundaries, overflow unions, out-of-flow hand-off, the cold check), which every other container goes
  through.

## The gap prior art leaves, for this project's goals

1. **Verifiable incrementality.**
   - Blink caches column constraints on the table and drops them on any cell change. It then re-measures through
     the cells' own caches. We do the same: the cells' caches answer all but the changed one. A cell's change
     reaches the table because every row and group is asked for its content, so none is a relayout boundary
     (Flutter's rule, ADR-0014).
   - Peers have no referee for this. Ours (Phase B) is the seeded layout generator, which gains table edits:
     - cell text growing past its column;
     - colspan changing;
     - a row added or removed;
     - a header cell widening.
   - Every step is judged against a cold rebuild.
   - A second referee checks, from the boxes alone and with no reference to the distribution:
     - no cell's text exceeds its cell;
     - the columns align across sections;
     - the scroll range covers the table.
   - The per-row-grid variant must fail that referee (`crates/gui/tests/table_layout.rs`).
2. **Two measures a node.** A cell is asked twice, for its min-content and max-content widths (ADR-0027's
   bound). Its height is asked at its column width, and its layout at that width and the row's height. That is
   the bound typed containers already hold.
3. **The scale trade-off stays as D352 put it.**
   - The table container serves non-virtual tables.
   - A virtual table keeps `list::Columns`, whose columns grow to the widest cell seen.
   - Revisit if a virtual table must match content-sized columns exactly; that would need an off-thread
     contribution scan over the data.

## Failure classes this touches (`docs/failure-classes.md`)

- A missed write or a stale answer: a cell's change that does not reach the table, or a row cached under an old
  grid.
  - Covered by `write_grid`'s equality check, and in Phase B by the generator's cold-rebuild referee. A broken
    variant that skips `invalidate` must fail it.
- Extent: column sizes are sums of admitted lengths; GRIDMAX at 100 % is clamped to `EXTENT` (`columns.rs`
  `grid_min_max`).
- Division by zero (Ladybird `avoid-div-by-zero-in-table-measures`): every share divides by a total only when
  it is above 0, otherwise by a count of at least 1 (`columns.rs` `Share::take`).
- A span past the grid (Ladybird `colspan-overflow-crash`, Blink ComputeMaxColumn): clipped in
  `Constraints::finish`. Tested by `colspan_widens_only_when_wider`.
