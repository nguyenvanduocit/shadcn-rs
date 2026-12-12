# FOLLOW-WITHIN r2 brief (engine lane, round 2 of 3)

## Why r2
r1 failed on both reviews:
- `docs/m10/review-follow-within-r1-codex.md`: 2 IMPORTANT findings.
- `docs/m10/review-follow-within-r1-claude.md`: 1 IMPORTANT finding (the same as Codex 2) and 4 NITs.

The architect then ruled **D436**, which amends ADR-0054's D435 section. It adds **failure class 61**, "A permission
toggle that acts". D436 and the amended section are canonical for this round.

## What D436 requires
1. **Enabling follow only arms it.**
   - Turning follow on never scrolls. It arms the hold only if the last settled position is within the tolerance.
     Otherwise the hold stays released until the reader comes back within the tolerance.
   - A jump to the end is the explicit `scroll_to_end` command.
   - This fixes Codex 2 and Claude 1: restarting a stream with the reader 100 px away must stay at 1504, both on the
     restart frame and after an append.
2. **Setters are judged against the last settled position.**
   - Follow on/off and tolerance changes use the offset and max from the last layout, never a range grown in the same
     update.
   - Growth after that is followed only if the hold was armed.
   - This fixes Codex 1: tolerance set to 4 and two rows appended in one action must give 240, not 196, from an initial
     tolerance of 5 and from an initial tolerance of 2.
3. **One tolerance per scroller, separate from follow.**
   - Use `set_end_tolerance(px)` on both `ScrollHandle` and `ListState`, default 0.5 px.
   - `at_end` and `is_at_end` use it whether follow is on or off.
   - `follow_end(bool)` and `Stick::End` never reset it.
   - Remove `Stick::End { within }` and `follow_end_within`. Update the callers: message-scroller declares 8 px,
     `follow_while` declares 2 px once at setup, and its toggles only arm.
   - This also covers Claude NITs 1 and 2.

## Tests and generator
- Turn every reviewer repro into a permanent test, red then green, plain and cold:
  - Codex `follow_within_keep_hold_and_append`, `follow_within_widen_and_append` and
    `follow_within_resume_stream_away`;
  - Claude `restart_stream_with_reader_away`.
- Add a class-61 test.
- Strengthen the generator (Claude NIT 3):
  - seeded edit order;
  - more seeds;
  - a long windowed list;
  - fractional DPR;
  - tolerance change while released;
  - end-space edits;
  - enable/disable with the reader away;
  - setter plus growth in one update.
- The generator must catch these broken variants:
  - enable that jumps;
  - a setter judged against the grown range;
  - follow that resets the tolerance.

## Keep
- 0 owner runs at rest.
- No measure REGRESS.
- Scoped check.sh passes.
- Do not touch IMA-INTRINSIC's layout-engine files.

## Handoff
Add an "r2" section to `docs/m10/follow-within-handoff.md`.
