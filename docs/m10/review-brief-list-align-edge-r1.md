# Review brief: LIST-ALIGN-EDGE r1

This is an engine-lane task with a cap of 3 rounds. This round hunts for problems; later rounds only verify fixes.

## Canonical design

The design is D254–D257. See docs/m10/handoff-list-anchor.md and docs/m10/handoff-list-align.md, plus the per-issue
rules in docs/m10/handoff-list-align-edge.md. The issues are 700, 703, 708 and 709. The engineer's report is the
"r1 engineering report" section of the same handoff.

The Select wiring of the new `ListState::set_alignment_overlay_insets(top, bottom)` belongs to a later port task,
SELECT-INSET, so drive the engine API directly.

## Look hardest at

1. **708.** Any scroll after alignment, from a reader or from code (`scroll_to_fraction`, `scroll_by`,
   `scroll_to_row`, `scroll_to_row_bottom`, wheel, fling), supersedes the alignment. The list never reuses the old
   aligned offset. Hover auto-scroll moves on every tick.
2. **709.** `scroll_to_row_bottom` folds its offset into the anchor before it clears. Live and cold agree, including
   across a splice and a resize.
3. **703.** The first open unmounts 0 rows at row 0, 900 and 9000, at both 10k and 1M rows. Window work stays bounded
   at one viewport plus the margin per side. Rows that were held over do not leak.
4. **700.** Overlay insets apply only to the final edge clamp.
   - The room/branch decision and the chrome do not depend on the insets.
   - The layer bounds are unchanged.
   - The part is never under a visible overlay when there is scroll room.
   - Check insets larger than the viewport, NaN and negative insets, and insets changed while open.
5. **Regression of LIST-ALIGN.** Frame 0 stays within one device pixel. The per-owner budget holds. A steady frame
   does no work.

## Rules

- Read-only.
- PoCs go in `crates/gui/tests/poc_ae_<tag>.rs`. Delete it when you are done.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-AE-<cx|cl>`.
- Run only filtered tests, plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a PoC you actually ran. Otherwise mark it PLAUSIBLE.
- Report PASS or FAIL. For each finding give its severity, CONFIRMED or PLAUSIBLE, file:line, the scenario and the
  output. Keep it short.
