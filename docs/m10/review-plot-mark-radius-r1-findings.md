# PLOT-MARK-RADIUS r1, merged findings (r2 brief)

Reviews: Codex FAIL (`review-plot-mark-radius-r1-codex.md`), Claude PASS (`review-plot-mark-radius-r1-claude.md`).
Canonical: D390 and `plot-mark-radius-handoff.md`. Round 2 of cap 3 for the engineer. r2 review verifies only.

## IMPORTANT (both reproduced by Codex; repro code is in the Codex report, use it as the red test)

**F1. A radius change on a shadcn chart reloads every row** (crates/shadcn/src/chart.rs:342).
The row watcher compares the whole `ChartMark`, so a `Bar.radius` change runs `load_series` (rebuilds samples,
`Series::set`, chart.rs:1108 → series.rs:973). Fixed 200 × 200 viewport: 2,200 B uploaded for 8 rows,
52,792 B for 4,096 rows.
Fix: series loading reads row data and the mark *kind* (and whatever really changes sample layout, e.g. paddings
only if they enter the samples) — not the corner radius. The radius goes to the bars mark through its tracked
`Mark::corners` reader only. Red test: `radius_upload_is_independent_of_rows` (8 vs 4,096 rows equal), plain and
cold, kept in the shadcn chart tests or content_measure.

**F2. `Bars::update` reruns M4 on a style-only change** (crates/gui/src/chunk/kinds/mod.rs:779, m4.rs:424, compute
at mod.rs:797). A radius (or colour) change rebuilds and uploads the column-boundary table and dispatches M4 again:
1,280 B at 100 px, 6,880 B at 800 px (8 B per column). The existing test at plot_marks.rs:1156 compares radius with
colour, which takes the same path, so it cannot catch it.
Fix: keep the M4 buffers and skip their upload and compute when source, floor and projection are unchanged; a
radius-only or colour-only update writes only the 48-byte bar style uniform. Red test:
`radius_upload_is_independent_of_columns` (100 px vs 800 px equal), and the same for a colour change; also assert
the absolute radius-change upload equals the style uniform size (48 B) so the test cannot pass by both widths
paying the same wrong cost. Plain and cold.

## Not in this round
- #1024 (NaN dot radius `reach` unequal to itself under cold check) — pre-existing, filed to PLOT-MARKS. Do not fix
  here unless it falls out of F2 for free.
- NIT: doc on `ChartMark::Bar::radius` may say a grouped chart rounds every series' bars. Optional.
