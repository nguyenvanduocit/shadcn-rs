# Review brief: LIST-ANCHOR r1

Engine lane, round 1 of at most 3. This round hunts for findings; later rounds only verify fixes.

## Canonical design

- **681:** D254, in the "681 placement design" section of docs/m10/handoff-list-anchor.md.
- **676 and 680:** the rules for those issues in the same handoff.
- **Select contract:** D253.

The engineer's report is the "r1 engineering report" section of the handoff. It lists every changed file.

The Select hookup for item-aligned placement belongs to SELECT-WINDOW and is not part of this round. The new public
API is `ListState::scroll_to_row_centred(row: u64)`.

## Look hardest at

1. **676: anchor identity across splices.**
   - A splice above, inside and below the window, during a wheel or fling gesture.
   - Several splices in one frame.
   - Removing the anchor row itself.
   - Check that no visible row jumps and that the cold check agrees.
2. **680: waking a dormant list.**
   - Set size and rank count the full n, and are correct after the wake, after a splice, and after a filter.
   - No per-row rebind or remount when the list wakes.
3. **681 engine side (D254).**
   - `ScrollOwner` has a single writer, and a write from a non-owner faults with the writer named.
   - Owner hooks are deferred until after `place_layer`.
   - `room` and `align` are correct when heights are estimated rather than measured, at the list ends (k = 0, 1,
     n−2, n−1), at 1M rows and under reduced motion.
   - The broken variant (Over writes pixels directly, or aligns on every layout) must fail the cold referee.
4. **Cost.**
   - A splice or a wake costs no per-row work.
   - A steady frame does nothing.
   - Report the numbers at 10k and 1M.
5. **Failure classes.**
   - Disposal mid-layout.
   - Re-entry from an owner hook.
   - A late `align` after close.

## Rules

- Read-only.
- PoCs go in `crates/gui/tests/poc_la_<tag>.rs`. Delete the file when you are done.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-LA-<cx|cl>`.
- Run only filtered tests, both plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a PoC that you actually ran. Otherwise mark it PLAUSIBLE.
- Report PASS or FAIL. For each finding give severity, CONFIRMED or PLAUSIBLE, file:line, the scenario and the PoC
  output. Keep it short.
