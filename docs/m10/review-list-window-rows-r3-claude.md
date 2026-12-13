# LIST-WINDOW-ROWS r3: Claude reviewer (kept, a5c2b6abd8705471d)

**Verdict: PASS.** No IMPORTANT findings.

## r1 and r2 findings: still FIXED

The rebuilt repros were run again on the r3 tree and pass 4 of 4, plain and cold:

- **Landing:** `scroll_to_row(30)` settles at top 720, with the anchor row at offset 0.
- **Wheel:** each step moves the view exactly 24 px.
- **Head fixture:** the pixels match and the top stays 0.
- **Fault:** it stays quiet on ordinary lists and fires once at the declaring site.

## The r3 items

- **KEPT_ROWS.** It is gone and `cap` is 256 (`virtual_list.rs:2012-2019`). The opening rows come from
  `prepared_window`/`pin_rows`, built from the opening's own state, so there is no history dependence (class 37).
  The `KeptRows` broken variant is caught.
- **One edge rule.**
  - The slow path (`visible_rows` 2184-2222) treats a row that starts on the bottom edge as showing 0, so it is
    not tall.
  - The referee (`row_budget.rs:247-261`) derives the same rule from prefix sums.
  - The "only where all fit V" clause is deleted. Prefetch 0 asserts that below is empty.
  - The crossing test passes.
- **D458 field.** `Sum.max` holds the tallest measured row, with unmeasured rows counted as 0.
  - The skip in `find_from` is sound because the `hit` test is monotone.
  - The `SumTree` rebuilds a node's totals from its children (`sum_tree.rs:93-107`), so `max` stays correct
    under `set_height`, splice, reset and reorder.
  - An oracle of 40 seeds × 200 random edits passes.
  - D450 eviction will write through the same path.
- **Seek skip.** It returns exactly what `select`'s fast path returns.
  - The planner's window holds the viewport rows `[b, c)`, `c - b ≤ V`, there are at most 256 rows per side, and
    the forced rows are built.
  - So the anchor cannot differ.

## #1160 and #1159

- **#1160** (seed 185, about 4.19M px, aligned window, so the skip does not apply): it is likely older than this
  task, but that is not proven. Read-only access meant the reviewer could not switch the changes off.
- **#1159:** as in r2, `pass_aligned` returns before placement, and nothing changed there in r3.

## NIT (the architect's call)

When V binds, a full-height row that starts exactly on the bottom edge is cut by the budget. It then sits in a
gap, and the prefetch margin starts after it, so a 1 px scroll would reveal that row unbuilt.

The crossing test asserts this on purpose, and it follows D457's one edge rule. It happens only on a misuse
path.

## Notes

- The reviewer built with `SHADCN_RS_AGENT=LIST-WINDOW-ROWS`.
- The repro file was deleted.
- Part way through the review, the tree stopped compiling because of IMA-EXTENT's in-progress `layout/engine`
  work (`domain.rs:250`).

Failure classes probed: 11, 20, 37, 34, 64.
