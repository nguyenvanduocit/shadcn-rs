# TABLE-LAYOUT handoff (#290, plus the cove report of chatcn table overflow)

TABLE-LAYOUT is an engine-lane task (layout) with a cap of 3. The canonical design is D352 in
`docs/decisions.tsv`.

## Symptom (cove, 2026-12-16)

A chatcn markdown table has the columns Test | Before | After. One of its first-column cells is
`send_to_a_slow_starting_session_is_not_reported_unreachable`, written as inline code. That cell paints over the
Before column.

`crates/chatcn/src/content/table.rs` `body()` gives each row its own grid on equal `Track::Fr(1.0)` tracks, with a
minimum of 120 px per column. Because the rows are separate grids, no column can grow to fit its widest cell and
stay aligned with the other rows. #290 is the same defect in shadcn tables (STY-MAIA, DataTableDemo #330).

## Reference: chatcn `registry/ui/table.tsx` v0.2.0, from https://chatcn.dev/r/table.json

- The table uses auto layout (no `table-fixed`), `w-full`, `border-separate border-spacing-0`.
- `th`: `whitespace-nowrap`, `h-9`, `px-3`, `text-13`, `font-medium`, and a sticky `top-0`.
- `td`: `px-3 py-2.5`, `align-top`, `tabular-nums`, `text-pretty`, `min-w-24`.
  - A prose column (any body cell longer than 24 characters after trimming) gets `min-w-48`.
  - There is no `break-words` and no `break-all`, so a long token widens its column.
- Numeric columns are aligned right.
- `td code` is set to 0.85em.
- The wrapper `section` is `overflow-auto` with a max height of 400. The table scrolls on both axes under the sticky
  header.
- The first column is pinned (sticky start) only when the table overflows sideways and the first cell is at most
  40% of the client width.

## Design (D352)

One gui table container, laid out with CSS Tables 3 auto layout.

- Header, body and footer are pass-through row groups.
- Each row is a real box: it keeps its role, background, hover and hit testing.
- The cells are the column items, and colspan is supported.

Everything happens in one pass:

1. Measure each cell's min-content and max-content inline size. Those feed the column constraints.
2. Distribute colspan cells over their columns.
3. Distribute the table's width by the auto-layout rule.
4. Lay out the rows on the shared columns.

The peer code is Blink's `table_layout_utils.cc` (ComputeColumnConstraints :1453,
DistributeColspanCellsToColumns :1829, DistributeInlineSizeToComputedInlineSizeAuto :466).

Virtual tables keep `list::Columns`.

The task adds a "table container" section to ADR-0027 for the architect to accept.

## Scope

- **Engine:** the table container in gui layout, as specified in D352.
- **shadcn:** `table`, `table_row` and `table_cell` move onto the container. They currently use per-row grids with
  `columns: &[Track]`. Remove that `Track` API; there is no backward compatibility.
- **chatcn:** `content/table.rs` `body()` adopts the reference rules above, so a markdown table matches chatcn React.

## Sequencing with IMA-MEMBRANE (the owner prioritised this task on 2026-12-16)

IMA-MEMBRANE has uncommitted, uncompiled edits across `crates/gui/src/layout/engine/**`, `crates/gui/src/style.rs`
and `boxstyle.rs`. The merger commits whole files, so two tasks must not hold hunks in the same file. The work is
split into two phases.

**Phase A (now, `/Volumes/Build` hung, nothing compiles):**
1. Research note `docs/research-2026-12-16-table-layout.md`. Read how Blink, Servo (layout table), Ladybird
   (TableFormattingContext) and WebKit lay out auto tables, with file:line citations. Include their bug-named tests
   and how Taffy lacks tables.
2. The ADR-0027 "table container" section, for the architect to accept.
3. The table algorithm in NEW files only, under `crates/gui/src/layout/table/` or `layout/engine/table.rs`. Claim
   them with `guard.py claim TABLE-LAYOUT <path>` once the files exist.
4. The red tests and Chrome goldens in NEW test files.
5. The shadcn `table.rs` and chatcn `content/table.rs` rewrite.

Do not edit files IMA-MEMBRANE touched: anything under `layout/engine/` other than a new table file, `style.rs`,
`boxstyle.rs`, `layers.rs`, `patch.rs` and `docs/api/gui.txt`. List the hook edits those files need (`Display`, the
engine dispatch, the cache) in this handoff.

**Phase B (after IMA-MEMBRANE merges):** wire the hooks into those files, compile, run the gates, then review.

## Phase A status (2026-12-16, engineer r1)

Written, not compiled (`/Volumes/Build` hung).

| What | Where |
| --- | --- |
| Research note (Blink, Servo, Ladybird with file:line and bug-named tests; WebKit's rendering code is absent from `references/webkit`; Taffy) | `docs/research-2026-12-16-table-layout.md` |
| ADR-0027 section "Table container" (accepted with amendments A1–A5, D468) | `docs/adr/0027-…md` |
| Column rules, pure f32: Blink's cell constraints, merge, colspan spread, GRIDMIN/GRIDMAX, four-guess distribution, locations | `crates/gui/src/layout/engine/typed/table/columns.rs` |
| Unit tests: Blink's own numbers (`table_layout_utils_test.cc:55,93,121,149,187`), the #1174 case, colspan, fixed and percent | `typed/table/columns/tests.rs` |
| Engine driver: `table()` (Kind::Table), `row()` (Kind::TableRow), `intrinsic`, `row_intrinsic`, `Grid`, `write_grid` | `crates/gui/src/layout/engine/typed/table.rs` |
| Element API: `gui::layout::table::{table, table_rows, table_row}` | `crates/gui/src/layout/table.rs` |
| Chrome goldens (seven fixtures, `auto_width` for D468 A4, generated with Chrome 145 by `node crates/shadcn/verdict/layout.mjs --dir table_layout`, which now takes `--dir`) | `crates/gui/tests/table_layout/*.html`, `*.chrome` |
| Harness: Chrome box comparison, the cove referee (each text's min-content measured alone ≤ its cell; columns align; the container scrolls), and its broken variant (the old per-row `Fr(1)` grids must fail it) | `crates/gui/tests/table_layout.rs` |
| shadcn rewrite (below) | `crates/shadcn/src/table.rs`, doctest in `lib.rs` |
| chatcn rewrite: reference rules, prose column `min-w-48`, sticky header, one box scrolling both axes, the frame as the labelled region | `crates/chatcn/src/content/table.rs` |
| chatcn cove scenario | `crates/chatcn/tests/it/table_layout.rs` (+ `mod` line in `it/main.rs`) |

**Claims.** Settled 2026-12-16: the engineering-manager narrowed IMA-MEMBRANE's claim to the files it changed, and
`engine/typed/table.rs`, `engine/typed/table/`, `layout/table.rs` and `tests/table_layout*` are TABLE-LAYOUT's.

### D468 revision (2026-12-16, engineer r1)

The architect accepted the ADR section with amendments A1–A5 (D468). Phase A now follows them. **D468 is
canonical:** where an older line of this handoff disagrees, D468 wins.

- **A1, keyed and not evicted.** In `typed/table.rs`:
  - `write_grid` only stores the grid, on each group and row, and invalidates nothing. A grid equal to the one held
    keeps the held `Arc` (`shared`), so most key compares are a pointer compare.
  - A run reads the grid only through `grid_of`.
  - `row_intrinsic` never reads a grid.
  - Groups are `Kind::TableRows` (`table_rows()`), and only those and direct rows give cells. Any other child (a
    caption) is stacked, with no cells.
- **A2.** `Grid`'s fields are private. `Grid::admitted` is its only constructor (no `Default`), and it admits
  every offset, width and the total at `Site::Grid`. Test: `table::tests::a_grid_admits_its_lengths`.
- **A3.** The module doc states the bound in ADR-0055 terms. The ADR's step 1 no longer names `nested`.
- **A4.** `layout::table::table()` sets `style.table = true`. The width rule was already
  `clamp(GRIDMIN, available, GRIDMAX)` for `AtMost`; that is what block asks an `is_table` item for, with
  `known_dimensions` NONE (`block.rs:1274`).
  - New Chrome golden `tests/table_layout/auto_width.{html,chrome}`, picked up by the harness's directory scan.
    Under a 500 px block parent the table is 91.47 px, and under a 200 px one it is 200 px with its text
    wrapped.
- **A5.** `table_row_grid` is removed from `shadcn/src/table.rs`. Virtual rows use only `table_row_on(&Columns,
  …)`.

### Phase B hooks (files IMA-MEMBRANE holds)

1. `engine/typed.rs`:
   - `Kind::Table`, `Kind::TableRows` and `Kind::TableRow` (with docs).
   - `mod table;` (as `pub(super) mod table` so `intrinsic.rs` reaches it) and `pub(crate) use table::Grid;`.
   - In `run`, the `match typed.kind` gets `Kind::Table => return table::table(view, &f, q, cells)` and
     `Kind::TableRow => return table::row(view, &f, q, cells)`. Each returns the whole output, so put the arms
     before `line`/`stack` and return early.
   - **`Kind::TableRows` runs exactly as `Kind::Column`.** Wherever typed tests `kind == Column` (the axis
     `x = kind != Column`, `Typed::column`, the intrinsic arm, `testing.rs:1351,1458,1465`), a group must act as
     a column. Add `fn is_column(self) -> bool { matches!(self, Column | TableRows) }` and use it, so no site can
     miss the group.
   - `typed::intrinsic` must never see `Table` or `TableRow` (hook 3).
   - The driver reads typed's private `Frame` and its fields, `Limit` (`known`, `less`), `Member` (`in_line`,
     `keep`, `pos`, `size`, `baseline`), `Q`, `ask`, `gather`, `measured`, `outer` and `finish`. It is a child
     module, so no visibility changes are needed.
2. `engine/mod.rs`, `Node`:
   - The field `pub(crate) table: Option<std::sync::Arc<typed::Grid>>`. Doc: "the column grid its table wrote (a
     table group or row): part of this node's cache key, compared by value (D468 A1); read in a run only through
     `typed::table::grid_of`".
   - `table: None` in the constructor (`:1222`).
   - The field is layout state, not style, so it must survive `patch`.
   - A cold rebuild starts at `None`, and the table writes it before any group or row runs.
3. **The grid in the cache key (A1).**
   - Each `NodeCache` entry (`cache.rs:95`, the key beside `reads`) gains `grid: Option<Arc<Grid>>`.
   - `store`/`store_for` (`cache.rs:1416`, `:1433`) take the node's `table`.
   - `lookup` (`cache.rs:1366`) and its callers (`Node::cached`, `mod.rs:1348`; `compute_missed`) pass the node's
     current `table`. A hit needs `same(a, b)`: both `None`, or both `Some` with `Arc::ptr_eq || **a == **b`.
   - The intrinsic pair cache is not keyed, because `row_intrinsic` reads no grid.
   - Every non-table node holds `None`. Its cost is 8 bytes per entry and one pointer compare.
   - The broken variant, under `cfg(any(test, feature = "testing"))`, is a flag that makes `lookup` ignore `grid`.
     The generator's referee must catch it (hook 8).
4. `engine/domain.rs`: `Site::Grid` ("a table's column offsets and widths, sums of cell answers that cross to its
   groups and rows; D468 A2"), so R-b's identity variant covers it. Add the grid to R-a's hostile-magnitude
   inputs: a cell whose min-content is `E+1` or `inf`.
5. `engine/intrinsic.rs`:
   - `impl IntrinsicCx { pub(super) fn over(children: &'a mut [Node<S, L>], worker: &'a mut L::Cx, stats: &'a mut RunStats, schedule: Schedule) -> Self { Self { children, worker, stats, schedule, block: None } } }`.
   - At `:705`, before `typed::intrinsic`:
     - `Kind::Table` → `typed::table::intrinsic(&mut node.children, cx.worker, cx.stats, cx.schedule, &style)`;
     - `Kind::TableRow` → `typed::table::row_intrinsic(node, …)`;
     - `Kind::TableRows` goes on as a column.
     Use the fields of the local `cx` there, and mind the borrow of `node.children` inside `cx`.
6. **Stretch (A4).**
   - `style.rs`: `Style` gets `pub(crate) table: bool` (default `false`, no public setter; only
     `layout::table::table()` sets it, at `layout/table.rs`). It is copied into `BoxStyle` by `settled`.
   - `boxstyle.rs:455`: `impl BlockItemStyle for BoxStyle` gains `fn is_table(&self) -> bool { self.table }`.
     `ratio.rs:609` already forwards `is_table`.
   - The flag must also stop `shares_bfc` (`block.rs:756`). It already reads `is_table`.
7. `layout/mod.rs` (not IMA's): `pub mod table;` beside `pub mod lay;`. `docs/api/gui.txt`: `layout::table::*`,
   and the three `Kind`s.
8. **Generator (A1's referee).** Table edits are drawn into the seeded layout generator: a cell's text grows past
   its column, a colspan changes, a row is added or removed, a header cell widens, and the table is asked at two
   widths in one pass. Each step is judged against a cold rebuild.
   - Broken arms: the grid left out of the key (hook 3), and the table asked at two widths without hitting both
     (the count of row `Layout`s per pass, A3).

### Phase B work after the hooks

- **Compile.** Run `columns::tests` and `table::tests` first, then
  `cargo test -p gui --test table_layout` plain and with `GUI_COLD_CHECK=1`, then
  `cargo test -p chatcn --features gallery --test it table_layout::`.
- **The parent-clamp question.** If a CSS parent writes an `Exact` width on the table's box instead of the table's
  answer, `unbreakable_scrolls` shows it: the scroll range is 0 where Chrome has 285. The fix is in the table: a
  table under a non-scrolling parent with `Exact` width answers its used width. Check Taffy block/flex take
  `layout_output.size`.
- **Callers of the removed Track API** (no backward compatibility). Each takes the shadcn API as rewritten:
  - In a non-virtual body, `table_row(&tracks, sel)` becomes `table_row(sel)`; drop its `.grid_columns(…)`.
  - A virtual table (`table_body_virtual`, or a body that grows by `flex`) becomes `table_virtual()`. Its header
    and body rows lay out only on one `list::Columns`, through `table_row_on(&columns, …)` (D468 A5): `Px`, `Fr`
    and `Auto` cover every site.
  - All of these move in the same merge that removes the Track API.
  - `table_empty(&cols, x)` becomes `table_empty(n, x)`.
  - Files:
    - `shadcn/examples/stress/scenes.rs` (virtual, `:747`, `:916`, `:1824`);
    - `shadcn/examples/docs/pages/table.rs` (`:279`, `:285` grid tracks; `:386-411` `Px`/`Fr` invoice columns,
      which become content-sized; verdict decides);
    - `shadcn/examples/docs/showcase/data.rs` (virtual, `:273`);
    - `shadcn/examples/docs/pages/typography.rs`, `docs/docs/{theming,prose,fidelity}.rs`;
    - `shadcn/tests/{flow_data,style_residuals,draw_batch_measure,hit_table_measure,data_measure}.rs`
      (`flow_data:112` is a virtual row on `Fr(1)`: a `Columns` of one `Fr(1)` column, through `table_row_on`);
    - `shadcn-blocks/src/datatable_drag_and_drop_04.rs`;
    - `chatcn/src/data/{data_table,ai_spreadsheet}.rs` (virtual: `table_virtual` and `table_row_on` on a
      `Columns`).
- **Generator.** See hook 8. The broken arm is the grid left out of the key, not a missed `invalidate`: nothing
  invalidates.
- **Measure.** A `<NAME>-MEASURE` for a table cell edit: setups, unmounts and bindings stay flat. The A3 counts per
  pass:
  - per cell: at most one `Intrinsic` pair run, one `Measure` per column width it is given, and one `Layout`;
  - per group and per row: one `Layout`.
  The same measure covers a table asked at two widths in one pass.
- **Verdict.** Run on DataTableDemo and the shadcn table demos (#330, #290).
- **#1176.** chatcn's pinned first column (sticky start when overflowing and the first cell is at most 40% of the
  client width). It needs layout readback of the scroll range.

## Phase B written (2026-12-16, engineer r1, D471: no compile, no tests, no review)

D471 (owner): Phase B is written on top of IMA-MEMBRANE's uncommitted edits, uncompiled, and committed together with
it. Builds, tests and reviews run once `/Volumes/Build` is back, and failures are fixed forward. Everything below was
checked only by reading: every signature, import, match arm and caller was grepped. Nothing was run.

**Wired (hooks 1–8).**
- `typed.rs`:
  - `Kind::{Table, TableRows, TableRow}` and `Kind::is_column()`, used where typed tested `== Column`.
  - `Typed::{table, table_rows, table_row}()`.
  - `pub(super) mod table` and `pub(crate) use table::Grid`.
  - The `Table`/`TableRow` arms in `run`, before the known-size shortcut: a table is never narrower than GRIDMIN.
- `mod.rs`: `Node::table` (`None` in `Node::new`). `set_grid_unkeyed` is exported under testing.
- `cache.rs`, the grid in the key (D468 A1):
  - `Identity` gains `grid: u32` (never masked). Every NodeCache key goes through `NodeCache::id`.
  - `NodeCache::set_grid` gives equal grids, by value, one id. It keeps at most `GRIDS = 4`, and an id is never
    reused short of a 2^32 wrap, so a dropped grid's answers miss for good.
  - `write_grid` calls `set_grid` on every write.
  - The broken variant is `set_grid_unkeyed`.
  - The unit tests are `a_row_keeps_an_answer_per_grid` and `unkeyed_grid_hits_the_other_grids_answer`.
- `domain.rs`: `Site::Grid`. `Grid::admitted` admits every offset and width; the table's and a row's own widths are
  admitted at `Site::Sum`.
- `intrinsic.rs`:
  - `IntrinsicCx::over` and `parts`.
  - The typed arm sends `Table` to `typed::table::intrinsic` and `TableRow` to `row_intrinsic`; `TableRows` goes on
    as a column.
  - Both return content widths: the frame adds padding and border.
- `style.rs` and `boxstyle.rs`: `Style::table` / `BoxStyle::table` (`pub(crate)`, set only by
  `layout::table::table()`), and `BlockItemStyle::is_table` reads it.
- `layout/mod.rs`: `pub mod table`. `docs/api/gui.txt`: the three `gui::layout::table` fns.
- The engine is `layout::engine::retained` behind the `api.rs` facade, so `typed/table*` names its private modules
  relatively (`super::super::domain`, …). `Kind` is not in the non-testing facade, so `layout/table.rs` uses the
  `Typed` constructors.

**Callers moved (A5, same merge).**
- To `table_row(sel)` (non-virtual):
  - `shadcn/tests/{flow_data,style_residuals}.rs`;
  - `shadcn/examples/docs/docs/{theming,fidelity,prose}.rs`, where fixed `Px` tracks became `width` on that
    column's cells;
  - `shadcn/examples/docs/pages/table.rs`: `w-[100px]` on the Invoice head, `table_empty(4, …)`, and DataTableDemo
    without tracks;
  - `shadcn/examples/stress/scenes.rs` (`data_table` and the dashboard customers);
  - `shadcn-blocks/src/datatable_drag_and_drop_04.rs`: `FIXED` widths on its heads, and the 730 px minimum moved
    to the table as 732.
- To `table_virtual()` + `table_row_on(&Columns, …)`:
  - `shadcn/tests/{data,hit_table,draw_batch}_measure.rs` and `flow_data`'s virtual row, each with
    `Columns::new([Width::Fr(1.0)])` made in its component's setup;
  - `shadcn/examples/docs/showcase/data.rs`;
  - `stress/scenes.rs` `big_table`.

**The two chatcn virtual tables (go-ahead after ORIGIN-SYNC pushed #1175).** `chatcn/src/data/data_table.rs` and
`chatcn/src/data/ai_spreadsheet.rs` now sit under `table_virtual()` with `table_row(sel)` rows, not
`table_row_on` on a `Columns`. The reason: `list::Columns` is fixed at creation (no width setter, no column count
change), while these tables have live columns. DataTable resizes a column by dragging (`widths` model) and toggles
the select and number columns (`selectable`, `numbered`) and its column set comes from props; AiSpreadsheet's
column set is a `Computed`. A `Columns` would freeze all of that, and remaking it would remount the rows. So
every head and every cell sets its column's live width (`.width(move || px(...))`; the select column is 40 px, the
number column 54, the spreadsheet index 44). A row with no shared grid lays out on max-content columns
(`typed::table::alone`), which for fixed-width cells are exactly those widths, so the header and every windowed
row line up, and a resize or toggle re-lays only the cells whose width read changed. To move them onto
`table_row_on` later, `gui::list::Columns` needs `set_widths` and a column count change (list area, not claimed
here). The workspace grep finds no other caller of `table_row(&[…])`, `table_empty(&[…])`, `table_row_grid` or
`grid_columns` on a table row: docs, examples, benches and gui-pbt are clean; `docs/api/shadcn.txt` is updated.

**Open, for the first build.**
- `typography.rs`'s TypographyTable is a plain `Fr` grid, not the Track API. It is left as is. The table container
  would match Chrome's widths there; verdict decides.
- `Site::Grid` is not in `membrane.rs`'s R-b site list: its hostile trees have no table, so listing it would report
  it as unneeded. Add a table to `hostile_trees()` first.
- The deterministic counts: `data_measure`, `hit_table_measure` and `draw_batch_measure` now make a `Columns`,
  which is one signal more. Their `bindings` may move, so check `score.py --measure` and file any rise.
- `mod.rs:1590` (`intrinsic_block` for typed rows) still names only `Kind::Row`; a `TableRow` stretches its cells
  too. That is fine while a table asks cells with no block size; revisit if a cell's percentage height misbehaves.
- Pixel changes: shadcn's tables and the docs tables now size columns by content. Verdict on TableDemo,
  DataTableDemo, the docs prose and theming tables, and the drag-and-drop block.

**Merge set (IMA-MEMBRANE + TABLE-LAYOUT, one commit; excludes `crates/gui/src/list`, `sum_tree.rs` and
`crates/chatcn/src` other than the three files listed).**
- IMA-MEMBRANE:
  - `Cargo.toml`, `crates/gui/examples/layout_bench.rs`;
  - `crates/gui/src/layout/{boxstyle.rs,layers.rs,patch.rs}`, `crates/gui/src/style.rs`;
  - `crates/gui/src/layout/engine/` (all files, including the new `domain.rs`);
  - `crates/gui/tests/{chrome_layout.rs,typed_layout.rs}`, `crates/gui/tests/typed_layout/{depth.rs,membrane.rs}`,
    `crates/gui/tests/chrome_layout/extent_*`;
  - `docs/adr/0055-…md`, `docs/api/gui.txt`, `docs/failure-classes.md`;
  - `docs/research-2026-12-13-{ima-extent,layout-extent-root}.md`;
  - `docs/m10/ima-*` (handoffs, scripts, the `ima-extent-1149/` notes) and `docs/m10/review-ima-extent-r1-*.md`.
- TABLE-LAYOUT:
  - `crates/gui/src/layout/{table.rs,mod.rs}`, `crates/gui/src/layout/engine/typed/table.rs`,
    `crates/gui/src/layout/engine/typed/table/`;
  - `crates/gui/tests/{table_layout.rs,table_grid_key.rs}`, `crates/gui/tests/table_layout/`;
  - `crates/shadcn/src/{table.rs,lib.rs}`, `crates/shadcn/tests/{flow_data,style_residuals,data_measure,hit_table_measure,draw_batch_measure}.rs`;
  - `crates/shadcn/examples/docs/{docs/theming.rs,docs/fidelity.rs,docs/prose.rs,pages/table.rs,showcase/data.rs}`,
    `crates/shadcn/examples/stress/scenes.rs`, `crates/shadcn/verdict/layout.mjs`;
  - `crates/shadcn-blocks/src/datatable_drag_and_drop_04.rs`;
  - `crates/chatcn/src/content/table.rs`, `crates/chatcn/src/data/{data_table.rs,ai_spreadsheet.rs}`,
    `crates/chatcn/tests/it/{main.rs,table_layout.rs}`;
  - `docs/api/shadcn.txt`;
  - `docs/adr/0027-…md`, `docs/research-2026-12-16-table-layout.md`, `docs/m10/table-layout-handoff.md`.
- Not ours (other tasks or the EM): `.gitignore`, `AGENTS.md`, `docs/decisions.tsv`, `docs/issues.tsv`,
  `docs/process-loop-breaking.md`, `docs/m10/issue-burn-2026-12-11.md` and the other untracked `docs/m10` notes,
  `tools/`.

**Contract tests (not run, D471).**
- `cargo test -p gui --lib typed::table` (`columns::tests::*`, `table::tests::*`).
- `cargo test -p gui --lib cache::tests::a_row_keeps_an_answer_per_grid cache::tests::unkeyed_grid_hits_the_other_grids_answer`.
- `cargo test -p gui --test table_layout` (seven Chrome fixtures, `cove_1174_*`).
- `cargo test -p gui --test table_grid_key` (seeded edits against a cold rebuild, and the unkeyed-grid broken arm).
- Each of the above also with `GUI_COLD_CHECK=1`.
- `cargo test -p chatcn --features gallery --test it table_layout::`, plus the chatcn data-table and
  ai-spreadsheet scenarios (column resize, select and number toggles keep header and rows aligned).
- `cargo test -p shadcn --test flow_data --test style_residuals`, and `score.py --measure` for the three measure
  harnesses.

## Tests

- A red failure-class test first: the cove table above. Assert that column 1 is at least the identifier's
  min-content width on every row, that header and body columns align, that no cell paints into a neighbour, and
  that the table scrolls sideways.
- Chrome fixtures for table auto layout, as `chrome_layout` goldens.
- The seeded layout generator gets table edits judged against a cold rebuild, plus a referee that is independent of
  the engine's distribution.
- Run verdict on the DataTableDemo and the shadcn table demos (#330, #290).
