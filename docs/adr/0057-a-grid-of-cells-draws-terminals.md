# ADR-0057: A grid of cells draws terminal-like content on the GPU

Status: accepted 2026-12-17 (agent, D483); built; the 8.3 ms budget measured met (§5). Asked for by cove (its terminal, Task 8 of
`cove/docs/superpowers/specs/2026-12-17-terminal-design.md`, "The grid widget").

## 1. Context

cove shows terminals. A terminal screen is a grid of cells: each a character (with combining marks), a foreground
and background colour, bold, italic, underline, strike, inverse, and whether it is two columns wide; plus a cursor
and a selection. A program redraws all of it at once (`htop`, `vim`, a `cat` of a large file), so a full redraw of a
200×50 grid with a different colour on every cell must fit one 120 Hz frame (8.3 ms) on the MacBook.

gui has no widget for this. A `text` node per row would lay its runs out by the font's advances, and a fallback
glyph (an emoji, a box-drawing character from another font, a CJK character) whose advance is not the cell's width
would push the rest of the row out of its columns. Every cell must stay in the column the model says.

How peers draw it:

- **paseo** (`docs/references/paseo/docs/terminal-rendering.md`, "xterm owns the grid"): each row is shaped once,
  one run per font face, so fallback, combining marks and conjuncts see their neighbours; each shaped cluster is drawn
  at its first cell's column, centred in the columns it owns; colour never splits a cluster. iOS repaints only the
  rows that changed; rows draw top to bottom, so a later row's backgrounds cover ink from the row above.
- **alacritty, kitty, wezterm** keep a glyph cache by character and style and draw every cell as an instanced quad
  over instanced background quads, with no shaping across cells (alacritty), or with shaping per run (wezterm).
- **xterm.js** (WebGL) keeps a texture atlas and a model of cells; its renderer rebuilds only the rows the buffer
  marks dirty.

## 2. Decision

`gui::grid`: a widget that knows nothing of terminals.

1. **Model.** `GridModel` holds `cols`, the rows as `Arc<[GridCell]>` each, a `Cursor` and a selection. The caller
   writes a row at a time (`set_row`); a row set to what it holds keeps its `Arc`. The model lives in a
   `Signal<GridModel>` the caller owns. `GridCell.text` is a `CellText`: one `char` and optional combining
   characters (`Box<str>`, none for nearly every cell).
2. **A node per row.** `grid(model)` is a typed column of one `drawing` node per row (`each` over the row indices),
   each a fixed cell height. A row's `Picture` (`grid::row::RowPicture`) is equal to the last one while its cells
   (`Arc::ptr_eq`, else by value), its part of the cursor and of the selection, and the font are, so an unchanged row
   records nothing again and its instances stay on the GPU (ADR-0016's retained chunks): only changed rows are
   re-recorded. Every row's closure runs on each model write; it only clones an `Arc` and compares.
3. **Shaping.** In `Picture::shape` a row's cells of one weight and slant are joined into one line and shaped as
   one run through the text system's own piece cache (`TextSystem::shape_cells`, `text/cells.rs`), so parley's
   fallback (box drawing, Nerd Font icons when such a font is installed, emoji) and combining marks see their
   neighbours. Colour never splits a run. Each glyph comes back with the byte its cluster starts at, which maps to
   the cell it came from; the cluster is drawn at that cell's column, centred in the one or two columns it owns. A
   wide cell's next cell draws no text.
4. **Drawing.** `Picture::draw` emits plain scene items, which the renderer already instances: backgrounds as one
   `Item::Rect` per run of one colour (edges on device pixels, so neighbouring runs meet without a seam), the
   selection as a translucent rect, a block cursor under the glyphs (the glyph under it in the cell's background
   colour), box-drawing lines (light, heavy, `═`, `║`, half lines; rounded corners drawn square) and block
   elements (eighths, halves, quadrants, shades) as rects filling their cell (`grid::boxes`, as kitty, wezterm and
   ghostty draw them: a font's `│` is as tall as its line, not the cell, so rows would not join), glyphs as `Item::Glyph` from the existing rasterizer and atlas (colour emoji through `color_glyph`),
   underlines (single, double, dotted, dashed as rects, curly as a stroked path) and strikes as rects per run, and a
   bar, underline or hollow cursor over the text.
5. **Cell size.** A cell is the font's `0` wide and its ascent plus descent high (rounded up to a whole pixel),
   measured once per family and size (`text::cells::cell_metrics`), so layout can size rows and report the fit
   before anything is painted.
6. **Input.** `on_size(cols, rows)` after layout (from `on_measured`, only when it changes); `on_key` (key down);
   `on_text` (an input method's commit); `on_mouse(GridMouse { point, button, kind, mods })` in cells, from the
   primary button's press, drag and release, moves with no button, and the secondary button's press; `on_scroll`
   in whole rows. The grid is focusable and named `grid` for devtools; each row is named `grid-row`.
7. **Blink.** A blinking cursor flips every `BLINK` (530 ms) through a timer owned by an effect; only the cursor's
   row is recorded again.

## 3. Alternatives

- **One drawing for the whole grid.** Simpler (no row nodes), but every change records and uploads every cell's
  instances. Rejected: rows are the unit a terminal changes in, and the engine already retains a node's chunk.
- **A glyph cache by character, no shaping (alacritty).** Faster to build a row, but combining marks, conjuncts and
  fallback that depends on neighbours break, which paseo fixed by shaping rows. Rejected.
- **A GPU data chunk kind (ADR-0018) with its own cell shader.** The least CPU per frame, but a second glyph path
  beside the atlas, and the scene's ordering, clips and damage would have to be rebuilt for it. Revisit if the frame
  budget is missed.
- **Box drawing from the font.** Tried first: Geist Mono's `│` and `█` stop short of the cell's height, and the
  screenshot showed a gap between every two rows. Rejected for the characters `grid::boxes` covers; the rest
  (dashed lines, double-line corners and crossings, diagonals) still come from the font.

## 4. Consequences

- The model is the source of every column; a font that disagrees with the model only moves ink within its cells.
- A cluster wider than its cells overflows them, centred (paseo scales it down; not done here).
- Ink that reaches past its row is not clipped; a later row's backgrounds cover what reaches into it (paseo's rule).
- No middle button: gui's node events carry the primary and secondary only. Drags and moves carry the press's
  modifiers or none, as gui's drag and pointer events carry none.
- An input method's composition (preedit) is not drawn; only its commit is told.

## 5. Verification

`crates/gui/tests/grid_cells.rs`, a devtools session (`gui::devtools::Session`) over a headless scenario:

- 200×50 cells, every cell a different background and foreground colour, a box-drawing frame, an emoji (two cells),
  bold, italic, underlines of each kind, a strike, inverse cells, a block cursor and a selection; `screenshot`
  written to `$CARGO_TARGET_TMPDIR/grid-cells.png` and looked at.
- Frame time: a key on the focused grid shifts every cell's colours and text, so all 50 rows are recorded again;
  the frame report's `time` line is read. Measured: see the numbers below.

Measured 2026-12-17 16:56 with `cargo test --release -p gui --test grid_cells -- --nocapture` (MacBook, scale 2, a
3140×1740 surface) on a quiet machine (load average 3.9 on 10 cores). A headless scenario's `paint` time includes the
synchronous GPU render of the frame, which a window does on its render thread, so these are upper bounds for the UI
thread.

| Frame (runs) | build + layout + paint: median | best | worst | rows recorded |
|---|---|---|---|---|
| new colours on all 10 000 cells (20) | 4.7 ms | 3.7 ms | 10.7 ms (first after focus) | 50 |
| new colours and letters on all cells (10) | 3.9 ms | 3.6 ms | 4.8 ms | 50 |
| the cursor moves one cell (1) | 0.6 ms | | | 1 |

The budget is met: a full redraw with a different colour on every cell takes about 4.7 ms, and 18 of 20 such frames
are under 8.3 ms. The two over it (9.0 and 10.7 ms) are the first two after the grid takes focus: warm-up, as new
glyphs are rasterized into the atlas and the instance buffers grow. Under a load average of 37 to 46 (other agents compiling) the same frames took 11 to 16 ms.

## 6. Revisit when

- The full-redraw frame misses 8.3 ms on the MacBook (then a data-chunk kind with a cell shader).
- An app draws double-line corners, dashed lines or rounded corners where the font's glyph shows a gap (then
  extend `grid::boxes`).
- A terminal needs the middle button or the preedit drawn.
