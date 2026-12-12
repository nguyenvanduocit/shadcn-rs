# L2F-FIX r2: Claude verify (saved by the orchestrator)

**Verdict: PASS.**

## F1: FIXED

`repro_l2f_ratio_min_height_zero` now gives these heights:

| Placement | Ours | Chrome 145 |
|---|---|---|
| Root | 30 | 30 |
| Under a block | 30 | 30 |
| Auto-height flex column | 30 | 30 |

The fix is in `sizing.rs`: the content minimum is applied only when min is `auto` on the ratio's axis. The regression test is `l2f_ratio_min_height_zero_matches_chrome`, which checks the three placements against the new `min-height: 0` boxes in the golden.

## Neighbour cases

All 34 cases from r1 were rerun.

| Result | Cases | Count |
|---|---|---|
| Still match Chrome, unchanged | A, B1–B5, C1–C7, D1–D5, E1, E3, E5, E11, E12 | 29 |
| Now match Chrome | B6, E7, E8 (the `min-height: 0` cases) | 3 |
| Still differ, same numbers as r1 | E2 (#1102), E4 (#1103), E6/E9/E10 (#1104) | 5 |

The five cases that still differ are owned by RATIO (D426).

## NIT: addressed

`check_ratio_block` now also compares the parent box in nested placements.

## Tests

The three `typed_layout` `l2f_*` tests pass, plain and cold.
