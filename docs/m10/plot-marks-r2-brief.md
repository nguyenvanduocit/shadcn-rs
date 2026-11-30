# PLOT-MARKS round 2: fix brief (orchestrator, 2026-11-30, engine lane, cap 3)

Both reviews FAIL. Read:
- `docs/m10/plot-marks-r1-codex.md`: 4 IMPORTANT findings;
- `docs/m10/plot-marks-r1-claude.md`: 1 IMPORTANT finding (the same as Codex 4) and 2 NITs.

All repros were run, plain and cold.

## One class, one root cause

Hover is a second implementation of the paint geometry, and it drifts from it. The four cases:

1. Hover rounds the data x before its nearest-row lookup, so it picks the wrong row in an adjacent bar. See `plot.rs:865`, `:897`.
2. A stack floor that is shorter than its data series: paint uses the plot base (`m4.rs:322`), while hover uses the partial floor (`plot.rs:907`).
3. On a rounded bar, the shader cuts the corner (`bars.wgsl:45`), but hover ranks the full rectangle (`plot.rs:912`).
4. On an area, the fill-or-edge colour routing reads the fixed `p.width` field, which stays 0 when the width is bound (`plot.rs:406`, `:208`). So `width(|| 4.)` and `width(4.)` paint differently.

Do not patch these four one by one.

**Fix 1–3 by construction.** Hit testing must use the same resolved geometry that paint uses:
- the same floor rule;
- the same bar rectangle, from width and offset;
- the same corner radius rule;
- the pointer in continuous data coordinates, with no rounding.

Put that geometry in one function or table that the GPU parameter packing and the hit test both call. For the rounded-corner test, use the same signed-distance rule as the shader, stated once in Rust and mirrored in WGSL with a comment linking them.

**Fix 4 with a recorded intent.** Record which part the mark targets: a flag that says an edge was asked for. `stroke` and `width` set the flag, and `color` reads it. Never read a value that only paint resolves. Also document the setter-order rule on `Mark::color`.

## Referee (class 12)

The referee must be independent of `plot.rs`'s hit code:
- give each mark a unique colour;
- sample random pointer positions, including bar edges, corners and gaps, not only centres;
- assert that hover reports the mark whose colour is in the painted pixel at that point, or no mark if the pixel is background.

Extend the seeded generator to cover:
- line, area and bar marks;
- a bound or fixed width and colour, in random setter order;
- rounded bars;
- stacks with uneven floor lengths.

Show that each of the 4 old behaviours fails the new referee. Re-break them one at a time, and say so in the report.

## NITs

- Note the `PointerEvent` change in the report: no longer `Copy`, with a `pub(crate)` field. This is the final shape, but it must be stated.

## Rules

Same claims and rules as round 1. Run only narrow tests, each plain and with `GUI_COLD_CHECK=1`:
- `--test plot_marks`;
- `--lib chunk`;
- the 2 dispatch tests.

Also run `gui` clippy and fmt on your files. Add a "Round 2" section to `docs/m10/plot-marks-r1-report.md`. Update the chart.rs caller note if the API changes. Don't commit.
