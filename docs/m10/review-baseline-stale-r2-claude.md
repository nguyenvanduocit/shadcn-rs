# BASELINE-STALE r2, Claude verify (copied by the orchestrator)

PASS. The r1 NIT (issue 1037) is FIXED. Live equals a cold rebuild in every shape run, and no new hole was found in
the narrowing.

## The r1 shapes again
Format: (calls, misses, live == cold), on all four schedules.

| Shape | r2 | Old rule (before 1033) |
|---|---|---|
| A baseline row over a list of 4; row 0's baseline moves | (50, 11, true) | (19, 5, false) |
| A baseline row over a list of 300; row 0's baseline moves | (346, 11, true) | (19, 5, false) |
| A plain list of 100; row 50's baseline moves | (19, 5, true) | (19, 5, true) |
| A plain list of 1000; row 500's baseline moves | (19, 5, true) | (19, 5, true) |
| An edit that moves no baseline, after nothing, a resize, or a sibling growing | (3, 2) each | (3, 2) each |

The middle-row cost is back to the old rule's at both sizes (r1 was 123 and 1023 calls).

## Probing the narrowing (all four schedules, all live == cold)
Only the item whose baseline the parent takes goes up; the others stay at the old rule's cost.

| Case | Goes up | Others |
|---|---|---|
| Flex wrap-reverse, 4 rows on two lines | item 2, the first of the last line: (45, 10) | (19, 5) |
| Column-reverse | item 2, the last: (49, 11) | (19, 5) |
| Row-reverse (the `row.rs` path) | item 0: (49, 11) | (19, 5) |
| A 2×2 grid with fixed tracks | item 0: (49, 11) | (26, 9) |

**A typed column of three boundary children under a baseline row:**
- Child 0's baseline moves: it goes up (25, 6). The old rule is live != cold here.
- Child 1 or 2 moves: (6, 2), which is correct because they are not read.
- Child 0 gains or loses its baseline: it goes up.
- After child 0 loses its baseline, child 1 becomes the one read and goes up; child 2 still does not.
- Different orders of hide, move and gain all give live == cold.

**Why it holds by construction:**
- Each algorithm narrows the set from the same item it takes its baseline value from: `first_item` in flex.rs,
  `items.first()` in row.rs, `first.child` on the grid fast path, and the `first` loop in typed.rs.
- `one(0)` in the stack is safe, because the stack takes only columns whose items are its children one to one.
- Block, inline and the fallback grid keep every child.
- A child aligned on its baseline is never a boundary.

The engineer's 3 tests pass. The repro was run plain and cold, then deleted.
