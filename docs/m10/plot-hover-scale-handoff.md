# PLOT-HOVER-SCALE handoff (r1, stopped by D340 on 2026-12-11)

Issues held: 920, 931, 945 (docs/issues.tsv). gui compiles with the edits below (`cargo check -p gui --lib --tests`
is clean, 2026-12-11).

## 945: plot hover under a non-uniform scale (fixed, tests green)

The fix was in the tree from the previous engineer. I checked and finished it:
- `crates/gui/src/chunk/plot.rs`: `Reach { window, local, map }`. `PlotPicture::hit` walks dots within `local`
  (the preimage's widest extent) and ranks candidates and marks by window length through `map`.
- `crates/gui/src/chunk/series.rs`: `SeriesSnapshot::nearest_seen` keeps the pyramid walk with radius `radius` and
  ranks by `|m * (dx, dy)| <= reach`. `nearest_within` forwards with the identity map. I changed it from `pub` to
  `pub(crate)` so `docs/api/gui.txt` does not change.
- `crates/gui/src/interact.rs`: `plot_reach` replaces `reach_factors`. The inverse of the local-per-window Jacobian
  is the window map. The two-query fallback is gone. The drawing-hover cache keys on `Reach` (PartialEq).

Red and green:
- `interact::tests::a_dot_inside_the_window_reach_is_not_hidden_by_a_nearer_one_outside` is un-ignored. Its dots
  are in ascending x, which a series needs. RED: I put the pre-fix logic back in `plot_hover` for one run (widest
  local query, and the narrowest one when the result lay outside the window reach, both with identity maps), and
  the test failed. GREEN: with that edit reverted, it passes plain and with GUI_COLD_CHECK=1.
- New seeded referee `chunk::series::tests::the_nearest_point_seen_through_a_map_is_the_scans`: seed 945, 200
  random scale, flip and turn maps over 20k points. It compares `nearest_seen` with a plain scan of every point
  by window length. It also asserts that the local-nearest variant (`nearest_within` on the same walk) differs
  from the scan at least once, so the referee can catch the old bug. Plain and cold: green.
- Still green: `a_dots_reach_is_window_pixels_under_a_non_uniform_scale`, `steady_plot_hover_skips_the_query_and_paint`,
  `chunk::tests::plots::hovering_finds_the_point_in_the_frame_the_pointer_moved`,
  `the_nearest_point_within_reach_is_found_through_the_pyramid`.

## 920: hover reach under a uniform scale (already fixed at HEAD)

The previous engineer had un-ignored `chunk::plot::tests::a_dots_hover_reach_under_a_scaled_ancestor`. It is green
plain and cold, and it was also green under the 945 broken variant. The window-reach mapping (reach_factors, from
POINTER-SCOPE) was already at HEAD, and CANVAS-TOPMOST had shown the test red before that. Ready to resolve.

## 931: canvas_with drag/wheel under a scaled or turned ancestor (does not reproduce, so no code change)

`DragEvent.x/y` and `WheelEvent.x/y` are built from `Shown::to_node` (interact.rs: Start ~2573, Move ~2229,
End ~2624, Cancel ~3363, wheel ~3071). `bounds` is the box from `Shown::box_of`, the laid origin with the shown size.
So `e.x - e.bounds.x` is already the canvas's own point with every scale and turn above it undone.
`crates/gui/src/canvas/mod.rs` is the same as HEAD.

Repros added to `crates/gui/src/canvas/tests.rs` (helper `editor_under(Above::Half | Above::Quarter)`):
- `a_drag_on_a_canvas_under_a_scaled_ancestor_moves_what_it_pressed` (scale 0.5 about the top left)
- `a_drag_on_a_canvas_under_a_turned_ancestor_moves_along_its_own_axes` (rotate 90 about the centre)
- `a_wheel_on_a_canvas_under_a_scaled_ancestor_zooms_about_the_pointer`

All three are green plain and cold on the current code. Broken variant: I changed `canvas_with` to map
`e.window_position` (the mapping the issue described) at Start and Move, and both drag tests went RED. I then
reverted it. The wheel test has no window-pixel variant, because `WheelEvent` carries no window position.

Stale doc found, not mine: `crates/gui/src/events.rs` `WheelEvent::x/y` say "in window pixels", but they are
mapped by `to_node`. This is probably what made 931 look plausible. File it as a guard issue (minor) for the events.rs owner.

Peers (pointer to local under transform):
- Chromium `references/chromium/ui/events/event.cc:377-388` `LocatedEvent::UpdateForRootTransform`: the location
  is mapped through the inverted local transform before the target sees it.
- Android `references/android-frameworks-base/core/java/android/view/ViewGroup.java:3092-3099`
  `transformPointToViewLocal`: subtract the scroll and the child's offset, then apply the child's inverse matrix.
- Flutter `references/flutter/packages/flutter/lib/src/gestures/events.dart:596-616`
  `transformDeltaViaPositions`: the local delta is the difference of the two transformed positions, not the
  transformed delta. Our pan uses `e.x - last.x` on mapped points, which is the same rule.
Rule adopted: the engine maps once (`Shown::to_node`), and handlers read the mapped point. canvas_with already does this.

## Left to do (exact next steps)

1. fmt: `crates/gui/src/canvas/tests.rs` has three `assert_eq!`/`assert!` lines over the width limit, at about
   1832, 1846 and 1861. Wrap them as rustfmt shows in `tools/check.sh` (the last check.sh run printed the exact
   diff). series.rs fmt is already fixed.
2. Rerun the filtered tests plain and cold with `SHADCN_RS_AGENT=PLOT-HOVER-SCALE`:
   `the_nearest_point_seen_through_a_map_is_the_scans the_nearest_point_within_reach_is_found a_dot_inside_the_window_reach_is_not_hidden a_dots_reach_is_window_pixels a_dots_hover_reach_under_a_scaled steady_plot_hover_skips_the_query hovering_finds_the_point_in_the_frame canvas::tests::a_drag_on_a_canvas_under canvas::tests::a_wheel_on_a_canvas_under`
   (10 tests). Pass them as literal args: zsh does not word-split `$F`.
3. `tools/check.sh crates/gui/src/canvas/tests.rs crates/gui/src/chunk/plot.rs crates/gui/src/chunk/series.rs crates/gui/src/interact.rs`.
   Failures in the last run that are not this task's: a public API diff for `gui::scene::Drawn::{batch_*, bind_sets,
   draws, pipeline_sets}` (DRAW-BATCH-COUNT), transient E0425 `decides_late` and E0308 errors plus a dead-code
   `decide_late` in another agent's in-flight file (gone by the next `cargo check`), and edgescan LOWER rows for
   app.rs, holder.rs and window.rs.
4. Review (Codex and Claude). Then resolve 945 (fixed), 920 (fixed at HEAD, test un-ignored) and 931 (not a bug,
   covered by the 3 canvas tests), and file the events.rs doc issue. Then request
   `guard.py merge PLOT-HOVER-SCALE --msg ... crates/gui/src/canvas/tests.rs crates/gui/src/chunk/plot.rs crates/gui/src/chunk/series.rs crates/gui/src/interact.rs`.

Claims for the reviewer to check: `Reach` equality as the hover cache key (a turn now changes the key, which is
correct). The walk radius `local = window * widest` covers the preimage ellipse in both x (`r / kx`) and y
(`reach_y`). `plot_reach` returns None for a singular map (scale 0).

## r2 state (2026-12-11, stopped by owner HOLD)

The canonical decisions are in docs/m10/review-plot-hover-scale-r1-findings.md. gui compiles
(`cargo check -p gui --lib --tests` is clean). Clippy on gui (all targets) is clean. Only rustfmt is left (see
the next steps).

Done:
- **D1 + D2.** `crates/gui/src/chunk/series.rs` adds `Probe { x, dx, y, k, map, reach, radius }` and
  `seen_length(map, d)`.
  - The walk starts at the snapped sample `x`, but `Probe::offset` measures from the exact pointer `x + dx`.
  - `k.1` is signed as the plot draws: `plot.rs` passes `(kx, -ky)`, because y grows down. This fixes C1.
  - `nearest_seen(lo, hi, &Probe) -> Option<(u32, f64)>` accepts `<= reach` and ranks by that same length. It
    returns the length, and `PlotPicture::hit` ranks across marks by it.
  - Line marks (`snap.nearest(x)`) keep their crosshair rule, with no reach. They are ranked by the same
    `seen_length` from the exact pointer.
  - The scatter walk's x range now comes from the exact pointer: `floor(dx - r/kx) ..= ceil(dx + r/kx)`.
  - The public `nearest_within` keeps its signature and forwards with `dx 0` and the identity map, so the API
    snapshot does not change.
- **D3.** `chunk::plot::tests::a_plots_hover_is_the_plain_scans_in_window_pixels`, seed `0x945_0044`, 400 cases.
  - Inputs: sparse plots (1 to 12 x units) and dense ones (200 to 20k), random bounds, stretch then turn and turn
    then stretch, x and y flips, reach 4 to 40, and a fractional pointer within 1.5 reaches of a dot.
  - It judges `PlotPicture::hit` against a plain scan that places every dot from the view alone and carries
    both the dot and the pointer to the window by the matrix. The tolerance is 1e-3 px, only at a tie or at
    the reach.
  - Broken variant 1, rounded pointer (`dx` forced to 0): FAILED at case 14, a sparse plot, `hit Some(0)` at
    24.77 px with reach 22.75, `scan None`.
  - Broken variant 2, reversed y (`k: (kx, ky)`): FAILED at case 22, `hit None`, `scan Some((5.504, 5))` with
    reach 5.535.
  - Both variants were reverted.
  - The series-level referee `the_nearest_point_seen_through_a_map_is_the_scans` was also redone. It now has
    both composition orders, fractional `dx`, a signed `k`, and window positions computed independently. It
    still asserts that the local-nearest variant differs at least once.
- **Permanent repros**, all in `chunk::plot::tests`. All three were RED on the r1 tree, before the D1/D2 edit,
  and are GREEN now:
  - C1: `a_dot_turned_inside_a_stretch_is_measured_along_the_y_it_is_drawn_at` (red: "the dot 14.14 window px
    away, reach 20").
  - C2: `a_pointer_between_samples_is_measured_where_it_is_not_at_the_nearest_sample` (red: "18 window px away,
    reach 12").
  - I1: `a_dots_reach_is_judged_from_the_exact_pointer_on_a_stretched_or_sparse_plot` (red: "21.84 px is inside
    24"). It also checks the sparse no-scale case and three controls.
- **D4.** Class 44 was added to docs/failure-classes.md, with I1, C2 and C1 as the example.
- **N2.** `Reach` no longer derives `PartialEq`. `Reach::key()` returns `[u32; 6]` (`to_bits`), and
  `HoveredDrawing.reach` stores that key.
  - The test is `interact::tests::a_nan_hover_radius_reuses_the_judgement_of_a_steady_pointer`.
  - RED before the fix: `left: Some(2) right: Some(1)`. GREEN after.
- **N3.** Broken variant: wheel dispatch (interact.rs, about line 3071) passed the window `at` instead of the
  `to_node` point. Result: `a_wheel_on_a_canvas_under_a_scaled_ancestor_zooms_about_the_pointer` FAILED with
  "kept under the pointer: (-10.0, -25.0)". The variant was reverted.
- **N1** was filed by the orchestrator as a long-term issue for performance-dx-lead. Nothing was changed for it.

Tests: 15 filtered tests, all GREEN plain and with GUI_COLD_CHECK=1. That was the last run before the referee's
`as` cast became an `i128_f64` call. That edit only touches the test, and gui compiled after it.

Half-way: rustfmt only. `tools/check.sh` reports FAIL for two reasons.
- fmt diffs in my files. All are single-line if/else and assert expressions that rustfmt wants wrapped:
  - plot.rs about 1323 (the first assert in the C2 test);
  - plot.rs about 1347 (`let span = if sparse {...}`);
  - plot.rs about 1354 (`x += if sparse {...}`);
  - plot.rs about 1381 (`let m = if rng.chance(0.5) {...}`);
  - series.rs about 721 (`seen_length` body as a method chain);
  - series.rs about 1200 (`let m = if rng.below(2) == 0 {...}`).
- Not mine: the public API diff for `gui::scene::Drawn::{batch_*, bind_sets, draws}` (DRAW-BATCH-COUNT), and
  edgescan LOWER rows for app.rs, holder.rs and window.rs.

Next steps:
1. Apply the six rustfmt wraps above with Edit. `tools/check.sh` prints the exact diffs.
2. `SHADCN_RS_AGENT=PLOT-HOVER-SCALE tools/check.sh crates/gui/src/chunk crates/gui/src/interact.rs crates/gui/src/canvas docs/failure-classes.md`.
   Expect only the DRAW-BATCH-COUNT API diff and the edgescan LOWER rows.
3. Rerun the filtered tests, plain and with `GUI_COLD_CHECK=1` (literal args):
   `SHADCN_RS_AGENT=PLOT-HOVER-SCALE cargo test -p gui --lib -- a_plots_hover_is_the_plain_scans a_nan_hover_radius_reuses a_dot_turned_inside_a_stretch a_pointer_between_samples a_dots_reach_is_judged_from_the_exact the_nearest_point_seen_through_a_map the_nearest_point_within_reach a_dot_inside_the_window_reach a_dots_reach_is_window_pixels a_dots_hover_reach_under_a_scaled steady_plot_hover_skips_the_query hovering_finds_the_point_in_the_frame canvas::tests::a_drag_on_a_canvas_under canvas::tests::a_wheel_on_a_canvas_under`
   (15 tests).
4. r2 verify review: the kept reviewers rerun C1, C2 and I1. Then resolve 945 and request a merge of
   `crates/gui/src/canvas/tests.rs crates/gui/src/chunk/plot.rs crates/gui/src/chunk/series.rs crates/gui/src/interact.rs docs/failure-classes.md`.

Claims for the r2 verifier:
- One judgement: `seen_length` over `Probe::offset` is used by the walk (accept and rank) and by `hit`
  (cross-mark rank).
- Snapping only chooses the walk start and the x range.
- The orientation of `k` matches `screen()` in `hit`.
- `Reach::key` compares bits.
- The referee shares no code with the hit path. It reads only `snap.get`, and builds the `Reach` input from its
  own matrix.
