# PLOT-MARK-RADIUS handoff (issue 362; ADR-0018 GPU data chunks; D185 verdict against shadcn React)

## The finding (issue 362, architectural)
React chart-example bars round all four corners, while chart-demo has no radius. gui's `chunk/plot.rs`
`Mark::radius` (:554-559) rounds only the bars' far corners and takes a fixed f32, so a mounted `ChartXy` cannot
update all-corner radii on its GPU bar series. Extend the plot mark contract with tracked corner radii (per corner,
or near/far, as the React examples need), updatable on a mounted series without a remount, with no per-bar nodes.

## The work (engine lane, paint/chunks; cap 3)
- Read how the React examples set the radius (the shadcn chart examples under crates/shadcn/verdict/react: bar
  charts with `radius={...}` or `radius={[a,b,c,d]}`, recharts semantics: number = all corners; array = tl,tr,br,bl
  for vertical bars; stacked bars round only the outer ends). Cite them in the handoff.
- Contract: a tracked radius on the bar mark (a value the mark reads, so changing it repaints the chunk only, no
  setup, no remount, no per-bar work beyond the instance buffer), corners described so horizontal and stacked bars
  are right. Keep `Mark::radius` callers working by moving them (no backcompat shim: update callers in shadcn).
- Shader/instance data: check crates/gui/src/chunk/ and the GPU path that draws bar instances; rounding must clamp
  to half the bar's short side (a 1 px bar with radius 4 is not a blob).
- Red tests first: pixel test of all-corner bars vs far-corner bars; a tracked-radius change on a mounted chart
  repaints with setups/unmounts/bindings unchanged (a measure or scenario, plain and GUI_COLD_CHECK=1); a tiny bar
  clamps.
- shadcn: wire the chart examples that use all-corner radius; verdict on the chart pages touched (not worse).

Rules: AGENTS.md; one writer (D340); Edit/Write only; no git writes, no /tmp; filtered tests only; prefix cargo with
SHADCN_RS_AGENT=PLOT-MARK-RADIUS; do not touch crates/gui/src/profile*, crates/gui-telemetry, crates/gui/src/app.rs,
crates/gui/src/layout/ (FIELD-DELTA-MEASURE awaits merge there); `tools/check.sh <your paths>`; report merge paths
and a `contract-tests:` line.

## Results
(engineer appends here)

### r1 (engineer, 2026-12-11)

Research: [docs/research-2026-12-11-plot-mark-radius.md](../research-2026-12-11-plot-mark-radius.md). Recharts 3.8.0
`es6/shape/Rectangle.js:30-62`: a number rounds all four corners; an array is `[tl, tr, br, bl]`, each clamped on
its own to `min(|w|, |h|) / 2`, walked signed, so a bar below its base is the mirror of one above it. React
examples: `chart-example*.tsx` `radius={4}` (all four), `chart-demo.tsx:154` none, registry `chart-bar-stacked.tsx:67-75`
`[0,0,4,4]` / `[4,4,0,0]`. Peers gpui-component (`base/src/plot/shape/bar.rs:165-220`) and nsh
(`nsh-base/src/plot/bar.rs:22-60, 660-700`) use screen corners (a negative bar's base gets the tip radius) and
redo per-bar work on a change; the mirror rule and the radii in the mark's parameter words close both gaps.

Contract (gui, `chunk/plot.rs`):
- `Mark::corners<M>(impl IntoValue<Corners, M>)`: bars' radii, tracked, named on a bar standing on its base,
  mirrored top to bottom on a bar below it. `Mark::radius<M>(impl IntoValue<f32, M>)`: now tracked; bars: all
  four corners (Recharts' number; it was the far corners only), dots: their radius. The last of the two wins.
  Both generic setters forward to non-generic helpers.
- `BarParams.corners: Corners` (words 16..19, floor at 20); the 48-byte style uniform carries `radii: vec4` in
  place of `radius + 3 pads`; `bars.wgsl` caps each at half the height and mirrors (`r.wzyx`) when the value is
  below its floor; `BarParams::geometry` makes NaN/negative 0 and caps at half the width (`max` before `min`, as
  `f32::min` keeps the non-NaN side). `BarGeometry::contains` picks the same quadrant corner as `pick_corner`.
- ADR-0018 As built updated.

shadcn: `ChartXy::bar_radius: Corners` (const setter), default square (Recharts' default; `chart-demo`), read by
the bar marks through `geometry` as a tracked reader. `BAR_RADIUS` removed. Demos: `ChartBarDemo*` and the
"Bar Chart - Multiple" card set `Corners::all(4.0)`; the dashboard revenue chart too (shadcn grouped bars).

Failure classes → tests (`crates/gui/tests/plot_marks.rs` unless named):
| class | test |
|---|---|
| 1 panic part-way | `a_corner_reader_can_panic_and_recover_without_publishing_partial_marks` |
| 5 laws (NaN, negative, infinite radius) | `each_corner_clamps_to_half_the_bars_short_side` (second half) |
| 6 repeated and mixed setters | `seeded_edge_intent_pixels` extended: `radius`/`corners` as values and readers in both orders, last wins; on lines/areas no effect |
| 11 referee independent of the live path | `tracked_corners_repaint_a_mounted_plot_like_a_fresh_one`, `seeded_edge_intent_pixels` (fresh fixed plot, pixels and hits); shadcn `chart::tests::a_mounted_bar_chart_follows_its_bar_radius_in_place` |
| 13 per-row work / steady frame | tracked test: per step 0 setups, 0 unmounts, bindings and encoded equal to a colour change, uploads ≤ a colour change's, 1 repaint, 0 measures/placements, same node ids, steady frame records 0 |
| 26 second path to one judgement (hit vs shader) | `expect_pixels` hovers every asserted pixel in `a_radius_rounds_every_corner_of_a_bar`, `named_corners_round_the_value_end_above_and_below_the_base`, `a_stack_rounds_its_outer_ends_only`, `each_corner_clamps_to_half_the_bars_short_side` |
| Chrome golden | gui lib `chunk::tests::bars_rounded_at_every_corner_match_svg_in_chrome` (new `golden/bars_corners.svg/png`, Chrome `<rect rx=4>`: mean 0.03, 0 far; far-corner bars 0.53 / 0.47 % fail its bound) ; `chunk::kinds::tests::bar_params_keep_each_corner_and_the_floor` |
Skipped: 2, 3, 19 (no new callback; readers run where width/colour readers run), 4, 7-10, 12, 14-18, 20-25,
27-44 (no ordering, structure, verification-infrastructure, text, clock or telemetry change).

Red and referee proof (deliberately broken variants, each reverted):
- HEAD's semantics (shader rounds `radius.x` at the far corners only): `a_radius_rounds_every_corner_of_a_bar`,
  `a_stack_rounds_its_outer_ends_only`, `each_corner_clamps_to_half_the_bars_short_side` FAIL.
- Screen corners, no mirror (gpui-component's rule): `named_corners_round_the_value_end_above_and_below_the_base` FAIL.
- Reader ignored (`corners: p.corners` in `Mark::resolve`): `tracked_corners_repaint_a_mounted_plot_like_a_fresh_one`
  (0 repaints), `seeded_edge_intent_pixels` (pixel differs from the fresh plot), the panic test FAIL.
- Before the API existed the file did not compile (`corners` missing, `radius` took `f32`).

Runs: `plot_marks` 20/20 plain and cold; gui lib `chunk::tests::bars_`, `chunk::kinds::tests::bar_params`,
`chunk::plot::` 9/9 plain and cold; shadcn lib `chart::tests` 7/7 plain and cold; shadcn `content_measure`
chart/resting_pointer/bar_tick 9/9 plain and cold; CONTENT-MEASURE point: setups 0 unmounts 0 bindings 1
(unchanged). Verdict vega chart: ChartDemo 99.8 → 100, ChartBarDemo/Axis/Legend/Tooltip 99.9 → 100.
`tools/check.sh <paths>`: fmt, clippy (gui, shadcn all targets), edgescan, doctests, ratchets pass; the only
FAIL is the public API snapshot `docs/api/gui.txt`, held by FIELD-DELTA-MEASURE. The diff it needs (and nothing
else from this task):
```
+pub fn gui::chunk::plot::Mark::corners<M>(self, impl gui::value::IntoValue<gui::style::Corners, M>) -> Self
-pub fn gui::chunk::plot::Mark::radius(self, f32) -> Self
+pub fn gui::chunk::plot::Mark::radius<M>(self, impl gui::value::IntoValue<f32, M>) -> Self
```
(`corners` sorts after `Mark::color<M>`; `radius` replaces its line.) `docs/api/shadcn.txt` is updated.

### r1 follow-up (D390)

- gui side accepted as final by the architect (D390). The three lines above are now in `docs/api/gui.txt` (claim
  handed over; FIELD-DELTA-MEASURE's `ui_work_ns` line left as it was).
- shadcn: the radius moved into the bar variant, `ChartMark::Bar { group_padding, bar_padding, radius: Corners }`;
  `ChartXy::bar_radius` (field and setter) removed, so area and line charts carry nothing they ignore. The bar
  marks read it through `geometry` as before, so a mounted chart still follows a radius change in place
  (`chart::tests::a_mounted_bar_chart_follows_its_bar_radius_in_place`, now built with the variant's radius).
  Literals updated: chart.rs tests, `tests/content_measure.rs`, `tests/draw_batch_measure.rs` (square, as their
  scenarios do not judge corners), docs `pages/chart.rs` (`ChartBarDemo*` and the "Bar Chart - Multiple" card 4,
  `ChartDemo` 0), `showcase/dashboard.rs` (4).
- If horizontal bars are added later, `top_*` still names the value end (the corners stay named on a bar
  standing on its base, rotated with it), and a bar on the negative side mirrors them.
- Runs after the move: shadcn lib `chart::tests` 7/7 plain and cold; `content_measure` chart/resting_pointer/
  bar_tick 9/9 plain and cold; `draw_batch_measure::a_chart_counts_the_calls_its_replay_issues` plain and cold;
  CONTENT-MEASURE point 0/0/1; DRAW-BATCH-MEASURE chart chunks 1 draws 2 pipelines 2 binds 4.

### r2 (review r1: Codex FAIL, 2 IMPORTANT)

- **F2, gui (`chunk/kinds/m4.rs`, `chunk/kinds/mod.rs`).** `Bars::update` reran M4 (column upload + compute) on
  every change. Now `M4State::update_retained` keys the columns on view (bits), bounds, phase, source and floor
  slot, the resident pages of both, and the gang; when the key is equal, no data op (replace, append, drop) touched
  the source or floor, and columns exist, it keeps them: no upload, and `compute` skips (`dirty` false). A
  style-only change writes only the 48-byte style uniform. Lines still use plain `update` (unchanged).
- **F1, shadcn (`chart.rs`).** The series loader watched `rows` and the whole mark, so a `Bar.radius` change
  reloaded every row. It now watches `rows` only and reads the mark kind (`ChartXy::kind()`, band edges for bars);
  `load_series`/`row_marks` take a `MarkKind`. Doc NIT: the radius is "for every series' bars".
- Red on the r1 tree, then green:
  - gui lib `chunk::tests::a_bar_style_change_writes_only_its_style` (widths 100 and 800, corners and colour,
    upload minus the steady frame's equals 48, M4 not run): r1 1256 vs 256 (+1000); now +48.
  - `plot_marks::a_style_change_uploads_no_columns` (radius and colour at 100 and 800 px, equal uploads):
    r1 6880 vs 1280; now 328 B in every case.
  - shadcn lib `chart::tests::a_bar_radius_change_uploads_no_rows` (colour and radius at 8 and 4096 rows, equal
    uploads, one repaint): r1 watcher 2200 vs 328; now 328 everywhere (the absolute 48 B is pinned by the gui
    test).
  - `plot_marks::a_style_change_with_a_data_change_draws_the_new_data`: a radius change together with a replace,
    an append, a floor set, a view change or no edit, each in one act, matches a fresh plot pixel for pixel.
- Broken variant: a key of view and bounds only (ops and pages ignored) fails
  `a_style_change_with_a_data_change_draws_the_new_data` and
  `append_updates_hover_at_presentation_and_paints_its_sibling_next_frame`; reverted.
- Runs, plain and `GUI_COLD_CHECK=1`: `plot_marks` 22/22; gui lib `chunk::tests::bars_`, `a_bar_style`,
  `chunk::kinds::`, `chunk::plot::`, `m4_`, `a_stream` 17/17; shadcn lib `chart::tests` 8/8; `content_measure`
  chart/resting_pointer/bar_tick 9/9 (1 ignored); `shown_frames` `queued_plot_hover`;
  `presented_plot_picture_change_wakes_only_the_pointer_over_it`. CONTENT-MEASURE point 0/0/1 unchanged.
- `tools/check.sh <paths>`: PASS (`docs/m10/plot-mark-radius-check.log`). ADR-0018 As built names the kept
  columns.
