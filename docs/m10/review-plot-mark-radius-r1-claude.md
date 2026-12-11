# PLOT-MARK-RADIUS r1, Claude review (copied by the orchestrator)

PASS — no IMPORTANT in scope. One out-of-scope finding filed as #1024 (owner PLOT-MARKS, minor). Repro file
`crates/gui/tests/repro_plot_mark_radius_claude.rs` was run and deleted.

Checked:
- Corner hit test vs shader (class 26): kinds/mod.rs:430-449 quadrant pick equals `pick_corner` (common.wgsl:7-19);
  the below-base mirror `r.wzyx` (bars.wgsl:47-52) equals the hit test's `(dy<0)==(value<=floor)` mapping; caps
  equal on both sides. Seeded pixel repro: 48 cases, scales 1/1.25/1.5/2, widths 1/7/13.5/22.3/40, above/below base
  and on a floor series, radii NaN/-3/inf/0/random to 30: 22,940 boundary pixels (10,737 inked), 0 disagree, plain
  and cold.
- Tracked radius (class 13): tracked dot radius and bar radius at scale 2 through 6, 0.5, 14, NaN, -4, inf, 3:
  every step setups 0, unmounts 0, repainted 1, measures 0, placements 0, bindings 1; pixels equal a fresh fixed
  plot; steady frame records nothing. Cold fails at NaN: pre-existing #1024.
- Style uniform: WGSL `n, after, width, offset` (16 B), `radii` at 16, `color` at 32, 48 B; Rust writes the same 12
  words (kinds/mod.rs:783-794); params words 16..19 corners, 20 floor do not overlap view 0..9 or colour 10..13.
- NaN/negative/infinite radii (class 5): `BarParams::geometry` (kinds/mod.rs:306-316) maxes with 0 before the w/2
  min; `PlotPicture` compares bars by bits.
- Callers: no gui caller of bar `Mark::radius` outside chunk; demos match React (`radius={4}` → `Corners::all(4.0)`;
  chart-demo.tsx:154 no radius → 0).
- Rules: no panics, no unsafe, generic setters forward to `set_radius` / `set_corners`; docs/api matches D390.
- Task tests: 7 new plot_marks tests 7/7; shadcn `a_mounted_bar_chart_follows_its_bar_radius_in_place` 1/1.

Findings:
- OUT-OF-SCOPE #1024 (class 5): a NaN dot radius makes `PlotMark::Data { reach }` unequal to itself
  (plot.rs:698-709, :1119, :1151), so `GUI_COLD_CHECK=1` fails every frame. Pre-existing (a fixed NaN scatter radius
  fails at frame 1). Fix: clamp NaN/negative dot radius to 0, or compare reach by bits.
- NIT: the doc on `ChartMark::Bar::radius` could say a grouped chart rounds every series' bars.

Not run: `score.py --measure` (39 release harnesses); own counts for a radius change were 0 setups, 0 unmounts,
1 binding.
