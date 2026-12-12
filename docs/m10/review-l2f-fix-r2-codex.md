# L2F-FIX round 2 verification

Two cases improved to match Chrome, four equalled HEAD and none regressed. The HEAD column uses the engineer's recorded run at `69f2ffd6`. I reran `ratio_neighbors` on the current tree. Each tuple gives item height, first-child height and second-child y in logical pixels.

| Case | HEAD | Measured r2 | Relative to HEAD |
| --- | --- | --- | --- |
| Auto-height column, 80 px item | (80, 40, 40) | (80, 40, 40) | Equal |
| 40 px column, 10 px flex basis | (75, 37.5, 37.5) | (60, 30, 30) | Better |
| 200 px row, flex-start items | (75, 0, 0) | (75, 0, 0) | Equal |
| 200 px wrapping row, flex-start lines | (75, 37.5, 37.5) | (75, 37.5, 37.5) | Equal |
| Auto-height row | (75, 37.5, 37.5) | (75, 15, 15) | Better |
| Auto-height row, 75 px item maximum | (75, 37.5, 37.5) | (75, 37.5, 37.5) | Equal |

Rows three, four and six still differ from Chrome. D426 assigns them to RATIO #1108.

**F1 verified.** At `crates/gui/src/layout/engine/sizing.rs:214`, the sole additional condition on the content minimum is `style.min_size().get_abs(axis).is_auto()`. The axis is vertical for a ratio-derived height and horizontal for a ratio-derived width. Checking the styled minimum preserves the distinction between auto, zero and an unresolved explicit length. Both block and flex callers supply the style used by the existing ratio calculation. F1 preserves the scroll-container guard, ratio arithmetic and min/max/floor clamps.

Both filtered tests passed with `SHADCN_RS_AGENT=L2F-FIX`. The six-case repro printed the r2 tuples above. The F1 test `l2f_ratio_min_height_zero_matches_chrome` verified 30 px at the root, under a block and under a column, including the enclosing rectangles in both nested cases.

PASS
