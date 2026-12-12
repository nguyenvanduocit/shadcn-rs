# L2F-BASELINE r2 brief (engine lane, round 2 of 3)

r1 failed on both reviews: `docs/m10/review-l2f-baseline-r1-codex.md` (4 IMPORTANT and 1 NIT) and
`docs/m10/review-l2f-baseline-r1-claude.md` (1 IMPORTANT and 1 NIT). The canonical sources are unchanged:
ADR-0055 §2, D402, D418 and D430.

Root causes, grouped. Fix each group by its mechanism, not finding by finding:

A. **Deferral is incomplete (Codex 2, Claude 1). It is one mechanism, so it gets one rule.** `defer_to_parent`
   (`mod.rs:2236-2263`) runs only when the parent's cache is empty, and it drops what the children it pops owed.
   1. Keep every obligation of a popped child when deferring: `reposition`, `anchor_moves`, `overflow_deltas` and
      `place_slots`.
      - Repro: an absolute box keeps x=10 instead of 30 after a same-size text edit in a flex row.
   2. Defer placement wherever a pending sibling can change the proposal, not only when the cache is empty.
      - Repro: a fill is laid out twice when its hug sibling grows from 20 to 40 in the same pass.
   3. Add generator steps:
      - several pending edits in one frame;
      - a same-size text edit beside a positioned sibling whose inset changes.
B. **One proposal has one answer (Codex 1).** A layout hit that answers a later measure (`cache.rs:1431-1436`) must
   shape text at the same content width as a fresh measure would. Today `leaf.rs:246-274` passes the inset-adjusted
   width to layout and the known border-box width to measure.
   - Repro: padded "test test" at width 80 gives height 48 vs 24.
   - Cover both question orders.
C. **D430 for leaves (Codex 3, Claude NIT).** A leaf's baseline dependency must be declarable in `MeasureReads`.
   Text, Input and Image declare false. An undeclared custom measure that reads `available_height` is treated
   conservatively as true.
   - Repro: a leaf whose baseline is half its height gives 10 vs 20.
D. **The live gate counts by projected cell (Codex 4).** Count executions per projected cell on the live trace, and keep
   raw repetition for the cold referee (D430 item 4). A projected repeat B(=80x=20) that ran twice must fault.
   Extend the direct `Passes::record` test so it tells the two apart.
F. **#1116**, filed to you by SCROLL-OUTPUTS. The hoisted shrink budget in `crates/gui/tests/overflow_measure.rs:289`
   fails on the tree with your r1 change: 6 calls and 4 misses against a budget of 4 and 2. Group A's deferral is the
   likely cause. Fix the cause; do not raise the budget.
E. **NIT, ADR-0027.** Restore the historical count table at line 45. Put the rule in the three-column table near
   line 658, and remove the stale "structural exemption stays" sentence.

For each finding:
- Turn the reviewer's repro into a permanent test.
- Show it red, then green, plain and cold.
- Name the broken variant that the generator now catches.

Keep these unchanged:
- `layout_bench` 5000 at 170,007 misses and 60,000 leaf measures;
- the Chrome goldens;
- the scoped `tools/check.sh`.

In the handoff, add a section headed "r2" and update the merge paths and contract-tests.
