# Review brief: GUI-FX-STROKE r1

This is an engine-lane task with a cap of 3 rounds. Round 1 hunts for findings. Later rounds only verify fixes.

## Canonical design

The canonical design is D244 in docs/decisions.tsv and **§3d** of docs/m10/design-2026-12-07-gui-gaps.md. Judge the
work against these two documents.

## Where to look

- **Engineer's report:** the "r1 engineering report" section of docs/m10/handoff-gui-fx-stroke.md, which lists every
  changed file.
- **Peer note:** docs/research-2026-12-07-gui-fx-stroke.md.
- **Issues:** 412, 481, 524 and 336, plus the decoration half of 561. Issue 682 is the CHATCN consumer follow-up.

## What the engineer claims

- **Decorations.** Each decoration has a style (`Solid`, `Dotted`, `Dashed` or `Wavy`) and a colour, set on a box or a
  span.
  - An unset colour resolves to the declaring box's text colour.
  - A solid decoration keeps the rect fast path.
  - The wave is phase-locked to the start of the line or span across ink cuts.
- **Patterned borders.** A border can be `Dashed` or `Dotted`.
  - It is recorded in the retained display list.
  - Gaps are fitted between the endpoint marks on each side.
  - A uniform rounded border is one closed contour, with its seam placed in a gap.
  - Changing the pattern does not change the layout key.
- **Invalid and extreme input.**
  - A negative or non-finite width becomes 0.
  - Each path is capped at 8,192 gaps, and each fragment at 8,192 wave tiles.
- **Changes outside paint.** The engineer also changed `layout/frame.rs`, `mod.rs`, `patch.rs` and `place.rs`, plus
  `lib.rs` and `value.rs`.

## Look hardest at

1. **Pixel geometry against Blink.**
   - Dash length is 3w, and every side ends on a dash.
   - Dots have diameter w.
   - Rounded corners follow the perimeter.
   - Check at scale 1, 1.5 and 2, and at sub-pixel widths.
   - Check that a wave does not crawl when text before it is edited, and when a span is split across lines.
2. **Decoration colour resolution.** Check inheritance through spans and `provide_content`, and what happens when the
   declaring box's colour changes after mount.
3. **Invalidation.** A style or colour change must redraw only that chunk, with no relayout and no reshape. A steady
   frame must do no work. Explain why the layout files changed, and whether any of those changes adds per-frame or
   per-node cost.
4. **Cost of solid-only pages.** A page with only solid lines and borders must pay nothing new.
5. **Failure classes.** Check non-finite input, huge boxes, and a box resized while its border is patterned.

## Rules

- This review is read-only. Do not edit source.
- Put all PoCs in one file, `crates/gui/tests/poc_st_<tag>.rs`, and delete it at the end.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-ST-<cx|cl>`.
- Run only filtered tests, both plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a PoC you ran. Otherwise mark it PLAUSIBLE.
- Report a PASS or FAIL verdict. For each finding give its severity, CONFIRMED or PLAUSIBLE, file:line, the scenario,
  and the PoC command with its output. Keep the report short.
