# T-432: CANVAS-NITS
> Canvas strokes, plots and their tests cover the cases left.

- **priority**: low
- **effort**: M

## Criteria
- [ ] Canvas strokes, plots and their tests cover the cases left.

## Notes

- lane: normal
- status: parked
- round: 0

### Open issues

- #947 (open, minor) · 2026-12-10 · orchestrator · from CANVAS-TOPMOST · owner CANVAS-NITS: gpu::tests::hard_paths (paths_are_covered_within_one_level_of_the_exact_area) has no cusp or hairpin stroke with a round join: with the CANVAS-TOPMOST shader fix reverted it still passed. Add a hairpin quad stroke (canvas test a_curve_turning_right_back_is_painted_and_hit_past_its_tip, zooms 0.75-0.875 showed holes) to its corpus; gpu/tests.rs is outside CANVAS-TOPMOST's claim. | 2026-12-26 triage: re-homed ORCH->CANVAS-NITS; read in the code at a96aefa3, still there
- #948 (open, minor) · 2026-12-10 · orchestrator · from CANVAS-TOPMOST · owner CANVAS-NITS: A dashed stroke cut about a point (WorldPath::near, used by plan::cut_about for objects over REANCHOR and by PathBody::takes past 2^18 hit px) restarts its dash phase at the cut, so dashes of a huge dashed stroke are placed differently from the uncut path. Carry the arc length to the cut start into the dash offset. | 2026-12-26 triage: re-homed ORCH->CANVAS-NITS; kept open, needs a run or a closer read to confirm
- #950 (open, minor) · 2026-12-10 · orchestrator · from CANVAS-TOPMOST · owner CANVAS-NITS: Canvas hit allocates per candidate taken: about 24 allocations each (27 for a warm topmost hit, 261 with 10 refusals, 1M stacked rects; measured by both r2 reviewers) because the shared outline (gpu/path/outline.rs) is rebuilt per candidate; r1 had 6-7. Not O(n), but it is pointer-move work. Decide budget: cache the outline per object (memory) or a reusable scratch buffer. | 2026-12-26 triage: re-homed performance-dx-lead->CANVAS-NITS; kept open, needs a run or a closer read to confirm
- #955 (open, long-term) · 2026-12-11 · orchestrator · from PLOT-HOVER-SCALE · owner CANVAS-NITS: Plot hover walk bounds use the widest preimage radius on both axes (plot.rs:953, series.rs:612), not the per-axis extent R*|row_k(L)|; under a near-singular map (scale_y(1e-3) during a collapse animation) hover visits every point in a wide x band, O(n) instead of O(log n + k). Not worse than before PLOT-HOVER-SCALE (the old code walked the same radius). Found by PLOT-HOVER-SCALE r1 Claude review N1. | 2026-12-26 triage: re-homed performance-dx-lead->CANVAS-NITS; kept open, needs a run or a closer read to confirm
- #1024 (open, minor) · 2026-12-12 · triage · from PLOT-MARK-RADIUS · owner CANVAS-NITS: A plot dot with a NaN radius is unequal to itself under the cold check. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
