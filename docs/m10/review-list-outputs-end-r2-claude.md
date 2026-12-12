# LIST-OUTPUTS-END r2 — Claude verify (saved by the orchestrator)

**Verdict: PASS.** I1 is FIXED, the contract-tests line is complete, and class 59 is worded well.

## I1: FIXED

The round-1 repro, rerun unchanged, passes both plain and cold. With `auto_scroll(true)`, m21's top is:

| Reply height | m21 top |
|---|---|
| 100 | 136 |
| 300 | 136 |
| 700 | −100 |
| 900 | −300 |

So the reply's bottom meets the viewport bottom once the reply outgrows its room. With `auto_scroll` off, the turn stays held.

The fix: `hold_settle` compares the prior publication with the room that `place` just requested (`message_scroller.rs:478-482`, `:607-636`). The test `class59_a_growing_anchored_reply_hands_off_to_auto_scroll` adds one more growth step after the handoff.

## Contract tests: complete

The only production callers of `end_space()` are scroll_area and message_scroller. Their coverage:

- **scroll_area:** `structure::scroll_area_virtualizer_builds_the_rows_in_view_and_keeps_the_focused_ones`, which spans lines 998-1099 and so includes 1089.
- **message_scroller:** all 9 tests.
- **flow_content:** all 3 flows.
- **gui output tests:** listed as well.

## Class 59: worded well

The entry states:

- the question it asks;
- the safe pattern: compare the prior publication with the caller's own request, or observe the next publication;
- the test: the crossing plus one more update;
- the cancelled-request rule.
