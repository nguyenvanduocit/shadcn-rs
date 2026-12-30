# T-453: TABLE-CONTRIBUTION
> A changed cell resizes its table's columns exactly as a cold build does.

- **priority**: high
- **effort**: S

## Criteria
- [x] A text that changes in a cell, growing or shrinking, wrapping or not, gives the boxes of a cold build.
- [x] The same holds with a colspan, a full-width table, a table in a shrink-to-fit parent and a changed cell `min_width`.
- [x] The marks on the row and on the group are each needed: without either, the tests fail.
- [ ] Engine-lane review.

## Notes

- lane: normal
- status: active
- round: 0
- Cause: `constraints_of` (`typed/table.rs`) reads the cells' width pairs past their row and group. Neither cache
  knew, so `NodeCache::take_check` let a row be checked alone at its old columns. A row as tall as it was agreed,
  and the change stopped there. Wrapping text hid it by changing the row's height.
- Fix: the table marks each row and group it reads past with `NodeCache::lose`.
- Test: `crates/gui/tests/table_contribution.rs`. `table_grid_key.rs` `table_edits_match_a_cold_rebuild` failed on
  its first step before the fix and passes with it.
- The cost this leaves is #1276 on T-444.
