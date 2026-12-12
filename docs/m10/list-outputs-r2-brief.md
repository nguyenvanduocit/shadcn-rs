# LIST-OUTPUTS r2 fix brief

**Round 1 result**
- Codex: FAIL, 3 IMPORTANT findings ([report](review-list-outputs-r1-codex.md)).
- Claude: PASS with MINOR findings ([report](review-list-outputs-r1-claude.md)).

Round 2 fixes the findings below. The kept reviewers then verify, and round 2 does not hunt for new findings. The canonical design is ADR-0054, D411–D413.

The three IMPORTANT findings share one cause: **end space is derived, not held.** `Stick::space` saturates at 0, and Free zeroes the spacer. As a result, the stick's state loses "exact fit" versus "overflow" and "the space this anchor needs". Fix this class at its owner with one rule; do not patch each symptom.

## IMPORTANT (Codex)
1. **Releasing a held row moves the reader.** Hold row 99 of 100 (20 px rows, 100 px viewport) at Start. Its top is at 1980 with 80 px end space. `set_stick(Free)` then jumps to 1900.
   - Rule: Free keeps the presented anchor (D413). The end space that supports the anchor stays until the reader or the data moves it.
   - Today: `set_stick` zeroes the spacer at virtual_list.rs:2362, and `resolve_space` Free only runs while the spacer is above 0.
2. **An exactly fitting reply releases its hold.** Eight 20 px rows, 100 px viewport. Hold row 6 with `WhileGrowing` and `then_end`. Grow row 7 to 80 (exact fit), then shrink it to 40. Today the list switches to End and the top moves up 40.
   - Rule: switch to End only when the reply outgrows the room (strictly greater), never at exact fit.
   - Today: the saturation in outputs.rs `Stick::space` and the switch in `resolve_space` at virtual_list.rs:1347.
3. **The pass-limit diagnostic names the wrong effect.** `Runtime::wrote_cause` (reactive/runtime.rs:2201) saves the first writing effect, even when its write has no subscribers.
   - Rule: name the effect whose write actually invalidated layout, meaning it has a subscriber reached by the next pass, or name every writer in the cycle.

## MINOR, folded in
- **Claude M1.**
  - Problem: a one-shot programmatic `set_stick(Row{then_end:false})` turns follow off, but `jump_to` and `scroll_to_row_centred` keep it.
  - Rule: one rule for all programmatic one-shots. Recommended: they keep follow permission, and only reader input or `follow_tail(false)` clears it. Write the rule into ADR-0054 §2.2 (claim docs/adr/0054-*.md).
- **Claude P1, a behaviour change.**
  - Problem: with `follow_tail(true)` plus a manual `set_end_space(40)`, the list no longer re-arms on return, because it requires `end_space == 0` (virtual_list.rs:3151). Message-scroller uses this pair (message_scroller.rs:534, :606-627).
  - Rule: re-arm on return to the end, whatever the manual end space is.
  - Also run, filtered, plain and cold:
    - the message_scroller tests;
    - shadcn/tests/flow_content.rs;
    - primitives/tests/structure.rs:1072-1084;
    - gui/tests/cold_focus_within.rs:217;
    - `a_followed_tail_stays_in_view_as_rows_arrive`.

    Add them to the `contract-tests:` line.
- **Codex MINOR.** The seeded rows check takes row membership from the frame. Assert, from the test's own model, that the requested active row is present.
- **Claude M2, generator holes, which become generator edits (AGENTS.md).** Add to the seeded generator:
  - targets near the end, so end space is above 0;
  - row heights that differ from the estimate;
  - `then_end = true` with a growing row;
  - a reader wheel during a Row hold;
  - exact fit followed by a shrink.

  Each of the 3 IMPORTANT repros must be caught by the generator, and also exist as a named test. Show a broken variant in the engine path, for example saturating `space` again, being caught by the seeded referee.
- **N2.** Document in the `ScrollHandle::reset()` doc comment that it clears `follow_end`.

## Rules
- Write failing tests first and show them red.
- Use minimal tests (D238), plain and cold.
- Run scoped `tools/check.sh`.
- Update the handoff with merge paths and the `contract-tests:` line.
