# LIST-WINDOW-ROWS r3 brief (last round, cap 3)

Both r2 verifications passed:
- `docs/m10/review-list-window-rows-r2-claude.md`
- `docs/m10/review-list-window-rows-r2-codex-sub.md`

All r1 findings are fixed. Two decisions came in after the r2 code and must land in r3: D457, the architect's ruling
on the three r2 deviations, and D458, the performance-dx-lead budget for the visible walk. ADR-0014 "Bounded heights"
has been amended to match.

This is the last round. Keep the changes narrow. Only the kept reviewers verify.

## 1. D457 (2): delete KEPT_ROWS and its 512-row hysteresis

Each side holds at most 256 rows, whether or not they are already built. Keeping more because they were built before
makes the result depend on history that a cold rebuild does not have (class 37).

The opening that lost 12 rows keeps them through its existing prepared-window pins (`prepared_window`, `pin_rows` in
`virtual_list.rs`). Those pins are released when the opening settles.

Add a broken variant that keeps already-built rows past 256, and show that the generator catches it. `KEPT_ROWS` is at
`virtual_list.rs:145`, and the `cap` closure that uses it is at `1905-1911`.

## 2. D457 (1): one edge rule

The fast path is accepted as a shortcut, but both paths share one definition: the planner's window cut by the
budgets.
- The slow path and the referee treat a zero-height row at the bottom edge of the viewport the same way the planner
  does.
- Delete the referee clause that accepts edge rows at prefetch 0 "only where all fit V".
- Add a test at the budget crossing, where a list goes from under the budget to over it, with a zero row at the
  bottom edge. It must give the same rows on both paths and in the cold run.

## 3. D458: budget for the visible walk

While a row budget is binding, each window computation visits at most 16,384 runs and at most 1,000,000 instructions
in release.

Probe:
- 100,000 rows alternating 1/64 px and 2/64 px tall;
- viewports of 2,160 device px at scale 2, and 1,080 at scale 1;
- default prefetch;
- settle, then 50 wheel steps of 100 px, then a jump to row 60,000 and back;
- report the max and the median;
- counts plain and with `GUI_COLD_CHECK=1`.

If the probe misses, add a max-row-height field to the `ExtentTree` summary so the walk skips subtrees that have no
tall row. performance-dx-lead estimates about 92k runs (about 3M instructions) without it, so expect to need it. Show
the probe before and after.

## 4. Codex-slot NIT: avoid the seek for ordinary lists

`Visible::at` (`virtual_list.rs:1855-1880`) runs two O(log n) seeks on every `compute_at` exit, for every list. Check
`w.last - w.first <= min(V, MARGIN_ROWS)` first, and skip the seeks when the planner's window already fits. Show it
with a cost probe or a count.

## Gates

Same as r2:
- all `row_budget::` tests and the generator, plain and cold;
- D453 counts;
- `score.py --measure` with no REGRESS, through the in-memory sink;
- steady list work 0;
- scoped `tools/check.sh`.

Append an "r3" section to the handoff with merge paths and a contract-tests line.
