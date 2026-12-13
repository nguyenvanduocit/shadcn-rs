# LIST-WINDOW-ROWS r3, Codex slot (fresh Claude per D456, ab53a1c11707f5594)

**Verdict: PASS.** No IMPORTANT findings.

## r1 and r2 findings, re-run

The repro (9 tests, plain and cold) shows every earlier finding still fixed:

- End shows the last row.
- An index reveal survives resting frames.
- With zero prefetch, the list has 1 row from creation, and going from prefetch 400 to 0 drops 257 rows to 1.
- A scale change goes 49 → 25 → 49 rows.
- The r2 NIT about seeks on ordinary lists is fixed.

## r3 items

1. **KEPT_ROWS removed.**
   - `cap` returns `MARGIN_ROWS`.
   - The prepared pins come from `prepared_window` (`virtual_list.rs:836`) and `pin_rows` (`:2245`).
   - KeptRows is caught by the margin-allowance check (`row_budget.rs:654`), and the other five variants are
     caught by their intended assertions.
2. **One edge rule.**
   - "fit V" is gone.
   - The referee builds its viewport rows the way the planner does: `shows = tall && top < end`.
   - `visible_rows:2184` uses the same rule.
   - The crossing test passes plain and cold at both prefetch settings.
3. **D458 probe.** It measures release builds on the real `compute_at` → `choose_at` path. The engineer's numbers
   reproduce:

   | Build | Scale | Instructions max | Instructions median | Tree entries max |
   |---|---|---|---|---|
   | Release | 2 | 84,323 | 71,331 | 793 |
   | Release | 1 | 81,081 | 70,550 | 756 |
   | Debug, cold | 2 | 990,442 | – | – |

   - The `max` field is a pure max, rebuilt through `recount` (`sum_tree.rs:146-157`) on every edit path:
     `update`, `insert`, `remove`, `splice`, `reset`, `reorder` and the D451 drop. So it cannot go stale.
   - D450 eviction would go through the same `SumTree` calls.
4. **Seek skip.** It always returns the same `Span` that `select`'s fast path would.
   - Proof: the planner's window covers `need_first..need_last`, both functions are monotone,
     `Visible::height ≤ vp` and `w.len ≤ min(V, 256)`.
   - An independent model checked 24, 3.2 and 3 px uniform rows over 20,000 rows through open, wheel, jump and
     End, with pixel readback. All pass, plain and cold.

The engineer's tests, `row_budget::` and `extent_tree::`: 30/30 plain, 30/30 cold.

## NITs

1. `d458_visible_walk_stays_in_budget` asserts `WALK`, which is 1 by construction. The real tree work ("tree
   entries", 793) is printed but not asserted. If `find_from` went back to a linear scan, only the release
   instruction check would catch it, and that check is skipped when the counter is unavailable. **Filed as an
   issue.**
2. A tall row that starts exactly on the bottom edge is not prefetched when the list is over budget. The Claude
   reviewer found the same. It follows D457(1). **Filed as an issue for the architect.**
3. The prepared pins last until the next request, not "when the opening settles". This lifetime is the same as at
   HEAD, so it is not new.

Failure classes probed: 64, 11, 13, 37.
