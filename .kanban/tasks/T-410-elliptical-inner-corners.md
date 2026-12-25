# T-410: ELLIPTICAL-INNER-CORNERS
> Inner corners under unequal borders are elliptical, as CSS draws them (D350).

- **priority**: medium
- **effort**: L

## Criteria
- [ ] Inner corners under unequal borders are elliptical, as CSS draws them (D350).

## Notes

- lane: normal
- status: parked
- round: 0
- note: Designed, not built. The ignored test is in crates/gui/tests/decoration.rs:581.

### Open issues

- #74 (open, architectural) · 2026-11-29 · engineering-manager · from S9A · owner ELLIPTICAL-INNER-CORNERS: Elliptical inner corners: gui Corners (style.rs:122) holds one radius per corner, so border_inner shrinks both axes by max(adjoining borders); with radius 24, border_top 20 and border_left 2, CSS needs inner radii (22,4) and we paint (4,4). Affects the border band stroke (pre-existing) and the padding-box background clip. Needs an architect decision on the shape representation (per-axis radii in Corners and in the RoundedRect/Band/Superellipse/Gradient shaders). Repro test: decoration.rs unequal_borders_inset_each_corner_axis_on_its_own (#[ignore]). | 2026-12-26 triage: re-homed S9->ELLIPTICAL-INNER-CORNERS; read in the code at a96aefa3, still there
