# FAIL — PLOT-HOVER-SCALE r1

## Important

1. **Class 26, issue 945. A turn inside a non-uniform scale can hide a dot inside reach.** At `chunk/plot.rs:915` increasing data y moves a dot up. At `chunk/series.rs:653` the walk instead passes positive data-y displacement as positive local screen-y displacement to the map at line 654. In the mounted repro, a 45° turn followed by a 2× horizontal stretch takes the real local offset (10, 10) to (0, 14.14). The walk tests (10, −10), whose window length is 28.28, and rejects the only dot at radius 20. The widest singular-value radius covers the dot. The leaf's distance test loses it.
2. **Class 26, issue 945. Rounding pointer x admits an out-of-reach dot.** `chunk/plot.rs:906` rounds the pointer to a data sample before `chunk/plot.rs:956` asks the walk to rank and filter. With 40 window pixels per x unit, a pointer 18 pixels right of a dot rounds to the dot's x. The walk accepts distance zero. The final comparison at `chunk/plot.rs:965` computes 18 but accepts the candidate with a 12-pixel reach. Keep the fractional pointer displacement when ranking candidates inside the walk. A final rejection alone could discard another valid candidate from the same series.

### Full repro for both findings

```rust
use gui::chunk::plot::{plot, scatter, series};
use gui::prelude::*;
use gui::reactive::Signal;
use gui::{div, Scenario};

fn probe(turn: f32, span: i64, dot: (i64, f64), pointer: (f32, f32), radius: f32) -> bool {
    let data = series();
    data.push(dot.0, dot.1);
    let hit = Signal::new(false);
    let mut sc = Scenario::measuring(move || {
        div().size(200.0).origin(Origin::At([Calc::px(0.0); 2])).scale_x(2.0)
            .child(div().size(200.0).origin(Origin::At([Calc::px(100.0); 2])).rotate(turn).child(
                plot().x(0, span).y(0.0, 200.0).mark(scatter(data).radius(2.0))
                    .hover_radius(radius).on_hover(move |h| hit.set(h.is_some()))
                    .build().size(200.0)
            )).into_element()
    }, 500, 300, 1.0).unwrap();
    sc.settle().unwrap();
    sc.hover(pointer.0, pointer.1);
    sc.settle().unwrap();
    hit.get_untracked()
}

#[test]
fn turned_then_stretched() {
    assert!(probe(45.0, 200, (110, 90.0), (200.0, 114.14), 20.0));
    assert!(probe(45.0, 200, (110, 90.0), (200.0, 100.0), 20.0));
}

#[test]
fn fractional_pointer_x() {
    assert!(probe(0.0, 10, (5, 100.0), (200.0, 100.0), 12.0));
    assert!(!probe(0.0, 10, (5, 100.0), (218.0, 100.0), 12.0));
}
```

`SHADCN_RS_AGENT=REVIEW-PHS-codex GUI_COLD_CHECK=1 cargo test -p gui --test poc_phs_codex` exited 101. The plain run failed the same two assertions. Both controls directly over the dot passed.

```text
running 2 tests
test fractional_pointer_x ... FAILED
test turned_then_stretched ... FAILED

failures:

---- fractional_pointer_x stdout ----

thread 'fractional_pointer_x' (1548617) panicked at crates/gui/tests/poc_phs_codex.rs:33:5:
assertion failed: !probe(0.0, 10, (5, 100.0), (218.0, 100.0), 12.0)
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- turned_then_stretched stdout ----

thread 'turned_then_stretched' (1548618) panicked at crates/gui/tests/poc_phs_codex.rs:27:5:
assertion failed: probe(45.0, 200, (110, 90.0), (200.0, 100.0), 20.0)

failures:
    fractional_pointer_x
    turned_then_stretched

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.12s
```

## Plausible

- **Class 13, NaN defeats cache reuse on repeated judgements.** `chunk/plot.rs:779` accepts NaN, `interact.rs:1015` includes the radius in `Reach`, and `interact.rs:2172` compares it by float equality. A NaN radius always misses this cache. The outer convergence gate still controls whether a judgement runs. Query counts for this input were not measured.
- **Million-point cost.** In exact arithmetic the widest local extent conservatively bounds both axes under any invertible linear map, including flips. The broad-phase square at `chunk/plot.rs:953` and `chunk/series.rs:622` can nevertheless contain all points while the thin reach ellipse contains none. The traversal can visit every leaf, so an output-sensitive O(log n + k) bound with k equal to in-reach dots does not follow. The previous implementation already used the widest search. No timing regression was measured.

## Other checks

- **Class 11.** The referee scans independently of the pyramid, but its oracle at `chunk/series.rs:1160` repeats the leaf's positive data-y convention and starts at integral x. Its generated matrices at line 1151 rotate *after* stretching, which preserves length under a y-sign reversal. Generate both composition orders and fractional pointers, and compare independently projected window positions.
- **Degenerate map.** When mapping returns `None`, `commit_hover` at `interact.rs:2304` queues a leave for the still-mounted owner with a previous hit and clears the stored drawing. Finite near-singular maps can still be judged. A numerical failure in recovering the map takes the same leave path.
- **Issue 931.** Live mouse and touch drag paths and wheel dispatch use the shown-frame mapping, which incorporates ancestor scroll and scale. Cancel for a removed node falls back to window coordinates at `interact.rs:3365`. The canvas cancel branch clears the gesture before any drag update. The existing off-centre wheel test *can* distinguish raw dispatch coordinates: feeding (60, 50) from the dispatcher in place of local (120, 100) changes the world point held under the pointer. Nested scroll plus scale was assessed by code inspection.
- **Out of scope.** The existing wheel coordinate documentation describes window pixels despite mapped delivery.

All ten filtered handoff tests passed plain and cold. Temporary repro removed. All code paths above are relative to `crates/gui/src/`.
