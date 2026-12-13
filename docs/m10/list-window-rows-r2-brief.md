# LIST-WINDOW-ROWS r2 brief (fix round)

## r1 results

- Codex FAIL: `docs/m10/review-list-window-rows-r1-codex.md`.
- Claude FAIL: `docs/m10/review-list-window-rows-r1-claude.md`.

Cap 3. Round 2 fixes; only the kept reviewers verify.

**Canonical decision: D455, which supersedes D452.** The text is in ADR-0014 "Bounded heights", where the D452
sub-bullet was rewritten.

**Root cause.** `bound_window` cut the window to a single contiguous block ending at the anchor row. That is a second
bound computed from a different input than the pixel layout.

## D455 rules

### 1. Rows that are always built

The engine chooses rows from geometry only, never from the anchor or preferred row:

- **Visible rows.** Every row at least 1 device px tall that intersects the viewport. These always fit within V.
- **Sub-pixel rows.** Then rows under 1 device px, in index order from the top, until V is used up.
- **Prefetch.** Each side takes the rows in its margin band, nearest first, at most 256 (P_ROWS). A margin of 0 builds
  no prefetch rows.

### 2. Window shape

- The window is the pixel span plus a sorted list of unbuilt gaps.
  - The gap list lives in reused scratch and is empty for ordinary lists.
- Each built segment is placed at `offset_of(first) - top`, the same way pins are placed.
  - Keys, placement, the anchor and the cold plan all read the same segments.
- The scroll position clamps to the extent, never to the built rows.
- The anchor is the first built row of at least 1 device px that is in view.
- These rows are always built: pins, the pending request target, and the `Stick::Row` row. This covers follow-end and
  `scroll_to(index)`.
- An edited row that is not built falls back to the height estimate.

### 3. Scale

Read the device scale where the window is computed, in `compute_at`. Never cache it in `laid_out`.

This fixes Codex's finding that switching from 2× to 1× left 49 rows when the cap was 25.

### 4. Debug fault

- Fire the fault only when a row was actually left unbuilt.
- Fire it once per list, and name `RowSource.site`.

This fixes Claude IMPORTANT 2, where the fault fired on ordinary 3 px and 24 px lists and the latch then hid the
real misuse.

### 5. New failure class: "A second bound that disagrees with the first's geometry"

- **Number.** Use **64**. D449 already reserves class 63 for IMA-EXTENT ("A length outside the layout domain").
- **Where to write it.** `docs/failure-classes.md` is claimed by IMA-EDGE, which is in r2.
  - Write the class text in your handoff.
  - Add it to `failure-classes.md` only once IMA-EDGE has merged. At that point, claim the file through guard first.
  - If IMA-EDGE has not merged by your handoff, say so. The merge will then go after IMA-EDGE's.

## Referee (D455 4)

- **Independent model.** The model computes the expected built keys from its own height sums using rule 1. It never
  goes through `ExtentTree`, `compute_at` or `bound_window`.
- **Pixel check.** Every visible row of at least 1 device px is painted.
- **Fixed fixture.** `row_budget_frame` agreed with the bug and must be corrected.

## Generator

Run every shape plain and with `GUI_COLD_CHECK=1`, at scales 1×, 1.5× and 2×, and across switches between those
scales.

**Shapes**
- Zero runs longer than V, with positive rows on both sides.
- Head and tail runs: a 401 px row, then 1,024 zero rows, then a 500 px row.
- Sub-pixel runs.
- Prefetch 0, and the default prefetch.

**Operations, run across those shapes**
- Jumps and `scroll_to_row`.
- Index-only `scroll_into_view` at the exact edge.
- Wheel steps.
- End.
- Follow-end with the tail growing from 0 to 24 px.
- Inserts and edits inside a gap.
- `Stick::Row`.
- Focus pins.

Assert every step against the independent model, the pixel check and the cold structure.

## Red tests first

Turn every reviewer repro into a regression test.

**Claude's repros**
- Wrong landing: row 30 must end up at y=0.
- Frozen wheel: every wheel step must move 24 px.
- Blank viewport at top 960.
- Cold mismatch at the jump.
- Head fixture: 8 px, then 120 zero rows, then 500 px, in a 25 px viewport.
- Fault cases: no fault for the 3 px / 1,000 px list or the 24 px / 7,000 px list; a fault once the list collapses.

**Codex's repros**
- `end_command_shows_the_positive_tail_after_zero_run`.
- `index_reveal_survives_a_resting_frame`.
- `zero_prefetch_1154_starts_with_only_the_visible_row`.
- `scale_change_recomputes_the_visible_slice`.

## Broken variants (each must be caught)

- The r1 contiguous cut.
- Selecting rows from the anchor row.
- A margin path that still builds rows at zero prefetch.
- A cached scale.
- The top clamped to the built rows.

## Cost (D453)

- The fast path keeps at most 2 integer compares per side and does no tree seek. This addresses Claude NIT 2: r1 ran
  O(log n) seeks on every `compute_at`.
- Only a list that actually hits the budget walks runs: at most 2V+1 visible rows and 256 per side.
- `score.py --measure` shows no REGRESS. Use the in-memory sink from r1; do not touch `measures.tsv`.
- Steady list work stays at 0.

## Rules

- Claimed paths: `crates/gui/src/list` and the handoff.
- No probes left behind.
- Append an "r2" section to the handoff with the merge paths and a contract-tests line.
