# PLOT-MARKS round 2: verify only

This round checks fixes. Do not hunt for new problems.

## Read

- `docs/m10/plot-marks-r2-brief.md`
- `docs/m10/plot-marks-r1-report.md`, section "Round 2"
- `docs/m10/plot-marks-r1-codex.md` and `plot-marks-r1-claude.md`

## Check

1. **Rerun your own round-1 repros.** Report each as FIXED or NOT FIXED with the observed values:
   - Codex: adjacent_rows, mismatched_stack, rounded_corner, width_value_or_closure;
   - Claude: repro_pmk, the area width bound or fixed.
2. **One geometry.** Paint packing and hit testing call one resolved-geometry function or table. Check the floor rule, the rectangle, the corner radius and the continuous pointer x. The WGSL corner rule mirrors the Rust one.
3. **Colour routing.** On an area, `color` reads a recorded edge flag, not a value that is resolved only when paint runs. `Mark::color` documents the setter order.
4. **Referee.** The pixel-colour referee is independent of `plot.rs`'s hit code. It samples edges, corners and gaps. The generator covers:
   - line, area and bars;
   - a bound or fixed width and colour, in random setter order;
   - rounded bars;
   - uneven stack floors.

   The report says each of the 4 old behaviours fails it. Check that by reading the code; don't edit source to re-break it.
5. **No regression to round-1 passes.** Repaint 1, layout 0 and steady 0 still hold. Hover does no per-point work.

## Rules

- Read-only: edit no source.
- Codex names its repro `crates/gui/tests/poc_<tag>.rs`; Claude names it `repro_<tag>.rs`. Delete it before you reply.
- Run only narrow tests, each plain and with `GUI_COLD_CHECK=1`:
  - `cargo test --locked -p gui --test plot_marks`;
  - `cargo test --locked -p gui --lib chunk`;
  - the 2 dispatch tests.
- Verdict: PASS, or FAIL with the item that is NOT FIXED, its code path and the repro that was run.
- Raise a new IMPORTANT finding only if round 2 caused it, and only with a repro that was run.
