# PLOT-HOVER-SCALE r1: merged review (2026-12-11)

Brief: docs/m10/review-plot-hover-scale-r1.md. Verdict: **FAIL**. Issue 945 stays open. 920 is resolved (already on HEAD), 931 is closed (not a bug; both reviewers agree; the stale doc is issue 953), and 954 (a review repro's clippy) is closed.

## Codex (28e35f44): FAIL, full report docs/m10/review-plot-hover-scale-r1-codex.md

- **C1, IMPORTANT, class 26.** A 45° rotation inside a 2× horizontal stretch puts a dot 14.14 window px from the pointer. The series walk reverses the screen-y displacement and computes 28.28 px, so it rejects the dot at radius 20. `series.rs:653`.
- **C2, IMPORTANT, class 26.** The pointer x is rounded to a data sample, so an 18 px separation reads as 0, and the dot is accepted at radius 12. `plot.rs:906` and `plot.rs:965`: the exact distance is computed but never used to reject.
- The seeded referee uses only a whole-number pointer x and always rotates *after* stretching, so it misses both.

## Claude (reviewer): FAIL (its report, which it could not write itself)

- **I1, IMPORTANT. Same cause as C2, confirmed independently with a public-API repro.**
  - Code path:
    - `to_x` rounds `(px - b.x) / kx` (`plot.rs:905-909`).
    - `nearest_seen` measures `dx` from that rounded x and filters with `dist <= reach` (`series.rs:652-656`).
    - The exact window distance is used only for ranking (`plot.rs:963-964`).
  - The error is up to half a data unit times the scale. A sparse plot fails even with no scale.
  - Repro (failed 3/3, controls pass):

```rust
use gui::chunk::plot::{plot, scatter, series};
use gui::prelude::*;
use gui::reactive::Signal;
use gui::{Scenario, div};

fn hovered(span: i64, dot_x: i64, sx: f32, sy: f32, (dx, dy): (f32, f32)) -> bool {
    let dots = series();
    dots.append(&[dot_x], &[0.0]);
    let hit: Signal<bool> = Signal::new(false);
    let mut sc = Scenario::measuring(
        move || {
            div().size(400.0).origin(Origin::At([Calc::px(0.0); 2])).scale_x(sx).scale_y(sy)
                .child(plot().x(0, span).y(-1.0, 1.0).mark(scatter(dots).radius(2.0))
                    .hover_radius(24.0).on_hover(move |h| hit.set(h.is_some()))
                    .build().width(400.0).height(200.0))
                .into_element()
        },
        900, 500, 1.0,
    ).expect("mounts");
    sc.settle().expect("settles");
    #[expect(clippy::cast_precision_loss, reason = "test")]
    let local_x = 400.0 * dot_x as f32 / span as f32;
    sc.hover(local_x * sx + dx, 100.0 * sy + dy);
    sc.settle().expect("settles");
    hit.get_untracked()
}
// inside reach, missed:   hovered(100, 50, 2.0, 0.5, (21.0, 6.0))  -> false (21.84 <= 24)
// outside reach, caught:  hovered(100, 50, 2.0, 0.5, (26.0, 0.0))  -> true  (26 > 24)
// sparse, no scale:       hovered(10, 5, 1.0, 1.0, (21.0, 0.0))    -> false (21 <= 24)
// controls (pass):        (15,6) and (15,0) found; (40,0) not found
```

  - **Proposed new failure class:** "A query point quantised to the data grid before a distance test."
- **NIT:**
  - **N1, long-term.** The walk bounds are the widest preimage radius on both axes, not the per-axis extent, so a near-singular map (e.g. `scale_y(1e-3)`) walks O(n). This is no worse than before.
  - **N2, class 5.** The `Reach` cache key uses float `PartialEq`. A NaN never equals itself, so every rehover re-queries. It is harmless (O(log n), result None), but the old key compared bits.
  - **N3.** The 931 wheel test's broken variant was argued, not run.
- **Checks that hold:**
  - A 90° turn inside `scale_x(2)` passes.
  - Scale 0 clears the hover.
  - The cache has no false hits.
  - Every 931 drag and wheel path goes through `to_node`.
  - No new closure-generic function.

## Fix decisions (r2)

- **D1: one exact window-metric judgement.**
  - The pointer stays exact: the walk measures `dx` and `dy` from the exact local pointer (f64), not from a snapped data x. Snapping may pick where the walk starts, never what it measures.
  - The final accept/reject in `PlotPicture::hit` is the exact window distance `<= reach.window`. Ranking and acceptance use the same number.
- **D2: one map function.** The series walk and plot.rs map a local delta to a window length with the same function, with the same sign and orientation convention as `plot_reach`. That fixes C1, where the y displacement was reversed in the walk.
- **D3: the referee judges `PlotPicture::hit` end to end** against a plain scan of every point in window metric. Its inputs must include:
  - a fractional pointer x;
  - both composition orders (stretch then rotate, and rotate then stretch);
  - flips;
  - sparse plots (few px per unit).

  The broken variants (the rounded pointer, and the reversed y) must be caught. Add C1, C2 and I1 as permanent tests, red before the fix.
- **D4:** add failure class 44, "a query point quantised to the data grid before a distance test", to docs/failure-classes.md, with I1 as the example.
- **N2:** key the cache on bit patterns (`to_bits`), as before.
- **N3:** run the wheel broken variant once and record it.
- **N1:** file it as a long-term issue owned by performance-dx-lead. No change now.
