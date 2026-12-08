# Review brief: GUI-TEXT-RANGE r1

This is an engine-lane task with a cap of 3 rounds. Round 1 hunts for findings. Later rounds only verify fixes.

## Canonical design

The canonical design is **D258**, written up in docs/m10/design-2026-12-08-text-range.md. Treat that whole note as the
contract.

- **Issues:** 588 and 608 (the geometry half of 608).
- **Engineer's report:** the "r1 engineering report" section of docs/m10/handoff-gui-text-range.md, which lists every
  changed file.
- **Out of scope:** the chatcn callers, filed as issue 702.

## Look hardest at

1. **Validity.**
   - `TextRange` mapping through the 256-revision edit log: an edit before the range shifts it, an edit after it does
     not, and an edit that overlaps or touches the range makes it stale.
   - A stale range draws nothing.
   - A late async mark tagged with an old revision.
   - Edits beyond 256 revisions.
   - IME preedit.
   - Password fields.
2. **Geometry.**
   - `rects` returns one rect per visual line and per BiDi run, with grapheme and ligature snapping.
   - Check it against the independent AccessKit `bounding_boxes` referee, and check that the referee's broken variant
     is caught.
   - Run at scale 1, 1.5 and 2.
   - Include wrapping, scrolling inside the input, and clamped text.
3. **Engine-drawn marks.**
   - Squiggles and fills move with compositor scrolling, with no one-frame lag.
   - Changing a mark repaints only. It never re-lays out.
   - A mark that acts on hover takes no focus or click, so a press still places the caret.
4. **Invalidation and cost.**
   - Reading geometry invalidates only the reader's phase.
   - Scrolling does not invalidate.
   - A node reading its own geometry during build or layout is a named fault.
   - A steady frame and a caret blink do no range work. Check this with the TEXT-RANGE-MEASURE harness.
   - `rects` costs O(lines in range).
5. **AccessKit.** Run splits happen at mark edges, with the spelling, grammar, suggestion and search flags set.
6. **Failure classes.**
   - Disposal while a mark is pending.
   - Re-entry from a geometry read.
   - The temporary test-only exports from the engineer's interim step are gone.

## Rules

- This review is read-only.
- Put PoCs in `crates/gui/tests/poc_tr_<tag>.rs`, and delete the file when you are done.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-TR-<cx|cl>`.
- Run only filtered tests, both plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a PoC that you ran. Otherwise mark it PLAUSIBLE.
- Report PASS or FAIL. For each finding give its severity, CONFIRMED or PLAUSIBLE, file:line, the scenario and the
  output. Keep it short.
