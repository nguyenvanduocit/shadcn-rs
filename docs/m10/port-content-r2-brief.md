# PORT-content round 2: fix brief (orchestrator, 2026-12-01). This is the last round (cap 2).

The Codex review returned FAIL with 2 IMPORTANT findings (`docs/m10/port-content-r1-codex.md`). Both were reproduced plain and cold. Each fix needs a test that fails without it, run plain and with `GUI_COLD_CHECK=1`.

## 1. The chart tooltip goes stale on a resize under a stationary pointer

**The bug.** The tooltip reads a retained row index, and only the hover callback updates it (`chart.rs:244`, `:834`). The slot updates from measurement at `:186`. So a resize without a pointer move keeps the old category.

**Repro.** In a two-category bar chart with zero padding:
1. hover at (130, 50) at width 180;
2. widen to 420 without moving the pointer;
3. the tooltip still reads "Last", while hovering the same pixel fresh gives "First".

**Fix rule.** Keep the pointer, not the answer. Store the pointer position in the plot's local pixels (or "none"). Derive the hovered row and tooltip as a tracked computation of the pointer position and the current mounted geometry: the slot width, rows and marks, through the same hit path that PLOT-MARKS made shared with paint. Then a resize, append or recolour under a resting pointer recomputes the tooltip, and no pointer event is needed.

The engine already reports that boxes moving under a resting pointer change hover without being a pointer move (the `boxes_moving_under_a_resting_pointer...` test). Use what exists. If the chart truly needs a gui contract it lacks, stop and file it with `guard.py issue`, and do not patch gui.

**Test.**
- The repro: the stationary tooltip equals the fresh one, plain and cold.
- An append under a resting pointer that moves the category under it.

## 2. A code-block header overwrites the caller's body padding

**The bug.** `content_style` edits the body at `code_block.rs:110`. Adding the header then writes the default padding onto the same body at `:104`.

**Repro.** Set `.content_style(|c| c.padding_top(40.0))`, then add a header. The padding is 8, where it should be 40.

**Fix rule.** This is the class that repeated in PORT-data. A component default is a layer under the caller's writes, never a write after them. Apply the header's padding default before the caller's `content_style`, or as a default the caller's style overrides, whatever the order of the builder calls.

**Test.**
- The caller's 40 survives the header, plain and cold.
- With no caller style, the default 8 still applies.

## 3. The class check

Grep the content family's builders, meaning every `.header(`, `.footer(` and `.action` style setter and every mount path, for a default written after a caller's style. Fix each one found, with a test, or list it in the report with the reason it is fine.

## Rules

- Stay inside your claims.
- Run only the touched targets, plain and cold, then `python3 tools/score.py --measure --flows` and `tools/check.sh`.
- Run `run.sh` on the chart and code-block demos.
- Add a "Round 2" section to `docs/m10/port-content-r1-report.md` and reply. Don't commit.
