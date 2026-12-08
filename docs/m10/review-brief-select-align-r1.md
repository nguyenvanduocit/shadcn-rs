# Review brief: SELECT-ALIGN r1 (port lane)

This is a single Codex review, capped at 2 rounds. Report only IMPORTANT findings.

## Canonical design

The design is D254 through D257, covered in docs/m10/handoff-list-anchor.md and docs/m10/handoff-list-align.md. The
brief and the engineer's r1 report are in docs/m10/handoff-select-align.md.

Two engine gaps are already filed against LIST-ALIGN-EDGE and are not findings in this review:

- Issue 700: the edge clamp does not inset by the scroll overlay.
- Issue 703: the first open trims 32 to 34 prepared rows.

## The engineer claims

- Select calls `scroll_to_row_centred` at open.
- The `offset_of` second placement is removed.
- The scroll buttons are overlays over the viewport.
- 52 filtered tests pass, both plain and cold.
- The first open costs 9 bindings at a shallow row and at a deep row. A warm open costs 3 bindings and a close
  costs 3.
- All three Select demos score 100 in verdict.

## Check

1. Frame 0 is aligned. Test these cases:
   - k = 0, k = n-1 and a deep row;
   - mixed row heights;
   - a reopen at a different selection;
   - a reopen after a reader scrolled.
2. Keyboard navigation, typeahead, and the PageUp/PageDown and Home/End keys work with the overlay buttons. Hover
   auto-scroll on the buttons also works.
3. The popper position mode (not item-aligned) is unchanged.
4. Nothing regresses from SELECT-WINDOW's fixes:
   - the index-based open;
   - retained rows taking slot changes.

## Rules

- This review is read-only.
- Put PoCs in `crates/shadcn/tests/poc_sa_cx.rs`, and delete the file when you are done.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-SA-cx`.
- Run filtered tests only, plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a PoC that you ran.
- Report PASS or FAIL, with a short list of findings.
