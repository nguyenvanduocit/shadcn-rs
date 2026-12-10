FAIL

**IMPORTANT · Class 11 (measurement independence).** The `list wheel compositor` row includes the UI’s hover hit after presentation. The measured closure calls `Scenario::wheel` at `crates/shadcn/tests/hit_table_measure.rs:163`. On a successful compositor scroll, `crates/gui/src/app.rs:3810` calls `pipeline.converge`, which runs `input_state.rehover` at `app.rs:897`, before the closing counter read. On the same second 4 px wheel of the same million-row fixture, the wrapper counted 34 candidates and two space placements. Compositor dispatch, composition and presentation alone counted zero of each. Both scrolled and both recorded zero table walks and builds. Bound the compositor row at presentation and count UI convergence separately. Assert that the wheel scrolled so a no-op cannot satisfy the zero-work check.

**Nit.** Counter increments saturate and their instrumentation is feature/test gated. “No allocation” applies after first touch. Engine-local initialization boxes the slot (`crates/gui/src/engine.rs:572`).

The release harness passed all three tests and reproduced the nine recorded rows, including the results filed in issues 956 and 957. The issue 936 fix preserves mixed finite/loose spaces via `always`, and the generator checks placement membership independently of `spaces_at`. The temporary repro was removed.

**Repro** · `crates/shadcn/tests/poc_htm_codex.rs`

```rust
use gui::compositor::{Dispatched, WheelInput, WheelPhase};
use gui::inspect::{HitWork, hit_work};
use gui::list::ListState;
use gui::prelude::*;
use gui::{Scenario, Track};
use shadcn::{table_body_virtual, table_cell, table_row};

fn wheel_work(wrapper: bool) -> HitWork {
    let list = ListState::new(32.0);
    let mut s = Scenario::measuring(move || gui::component::once::component(move || {
        table_body_virtual(&list, || 1_000_000, |i| i, |row| {
            table_row(&[Track::Fr(1.0)], false).height(32.0)
                .child(table_cell(format!("Row {}", row.key())).on_click(|_| {}))
        }).width(320.0).height(256.0)
    }), 320, 256, 1.0).unwrap();
    s.settle().unwrap();
    s.hover(100.0, 100.0);
    s.settle().unwrap();
    assert!(s.wheel(4.0)); // warm and latch the same first wheel in both runs
    let wheel = WheelInput { point: (100.0, 100.0), delta: (0.0, 4.0),
        time: gui::clock::current_nanos(), precise: false, phase: WheelPhase::None,
        seen: s.shown().seen() };
    let before = hit_work();
    if wrapper {
        assert!(s.wheel(4.0));
    } else {
        let c = s.compositor();
        assert!(matches!(c.dispatch_wheel(wheel), Dispatched::Scrolled));
        c.tick(wheel.time);
        c.compose(wheel.time);
        c.drew();
        c.did_present();
    }
    hit_work().since(before)
}

#[test]
fn compositor_measure_excludes_ui() {
    assert_eq!(wheel_work(true), wheel_work(false));
}
```

**Run** · `SHADCN_RS_AGENT=REVIEW-HTM-codex cargo test --release -p shadcn --test poc_htm_codex -- --nocapture`

```text
running 1 test

thread 'compositor_measure_excludes_ui' (2080710) panicked at crates/shadcn/tests/poc_htm_codex.rs:39:5:
assertion `left == right` failed
  left: HitWork { table_walks: 0, index_builds: 0, candidates: 34, placed: 2 }
 right: HitWork { table_walks: 0, index_builds: 0, candidates: 0, placed: 0 }
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
test compositor_measure_excludes_ui ... FAILED

failures:

failures:
    compositor_measure_excludes_ui

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s
```
