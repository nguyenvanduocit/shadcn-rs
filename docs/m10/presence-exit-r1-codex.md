# PRESENCE-EXIT round 1 · Codex

**FAIL. Two IMPORTANT findings reproduced plain and cold.**

1. **Class 7 — a zero-duration `show` exit loses `Exited`.** With motion enabled, a row-local listener receives only `Exiting`, even after another frame. `component/presence.rs:56` excludes the zero-length exit from retention. Under `crates/gui/src/`, `motion.rs:1079` sends the released node with a declared exit to the leaving pass. That pass queues only `Exiting` at `motion.rs:1376`. The owner ends after this layout at `app.rs:1037`, before the next splice queues `Exited` at `motion.rs:1439`. This breaks a run-once control through its public API.
2. **Class 4 — a stage listener reverses sibling cleanup order.** Removing rows 1 and 2 together must clean up 2 first (ADR-0026). Adding a no-op listener only to row 2 delays its scope at `crates/gui/src/component/control.rs:1388`. The partition at `crates/gui/src/component.rs:2257` disposes row 1 before layout, moving its cleanup ahead of row 2. The check observes both callbacks in the wrong order.

The independent checks probed classes 4 and 7. I also inspected the supplied scenarios and generator for classes 1, 3, 11, 13, 15 and 19. The implementation report records the measurement run. I did not repeat it.

## Full check file

```rust
#![expect(clippy::expect_used, reason = "scenario failure fails the check")]
use gui::{Animation, Signal, Stage, div};
use gui::app::Scenario;
use gui::component::{each, show};
use gui::prelude::*;
use std::{cell::RefCell, rc::Rc, time::Duration};

#[test]
fn mixed_row_cleanup_order() {
    let rows = Signal::new(vec![1, 2]);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let mut s = Scenario::measuring(move || {
        let log = log.clone();
        div().child(each(move || rows.get(), |k| *k, move |row| {
            let k = row.key();
            let log = log.clone();
            gui::on_cleanup(move || log.borrow_mut().push(k));
            if k == 2 { div().size(8.).on_stage(|_| {}) } else { div().size(8.) }
        })).into_element()
    }, 80, 80, 1.).expect("scenario");
    s.settle().expect("scenario");
    rows.set(vec![]);
    s.settle().expect("scenario");
    assert_eq!(*seen.borrow(), [2, 1]);
}

#[test]
fn zero_duration_exit() {
    let open = Signal::new(true);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let mut s = Scenario::measuring(move || {
        let log = log.clone();
        div().child(show(move || open.get(), move || {
            let log = log.clone();
            div().size(8.).duration_ms(0.).exit_animation(Animation::exit().fade(0.))
                .on_stage(move |st| log.borrow_mut().push(st))
        })).into_element()
    }, 80, 80, 1.).expect("scenario");
    s.play_motion();
    s.settle().expect("scenario");
    seen.borrow_mut().clear();
    open.set(false);
    s.settle().expect("scenario");
    s.wait(Duration::from_millis(1));
    s.settle().expect("scenario");
    assert_eq!(*seen.borrow(), [Stage::Exiting, Stage::Exited]);
}
```

## Run output

`cargo test --locked -p gui --test qa_presence_codex`

```text
running 2 tests
test zero_duration_exit ... FAILED
test mixed_row_cleanup_order ... FAILED

failures:

---- zero_duration_exit stdout ----

thread 'zero_duration_exit' (15000273) panicked at crates/gui/tests/qa_presence_codex.rs:48:5:
assertion `left == right` failed
  left: [Exiting]
 right: [Exiting, Exited]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- mixed_row_cleanup_order stdout ----

thread 'mixed_row_cleanup_order' (15000271) panicked at crates/gui/tests/qa_presence_codex.rs:25:5:
assertion `left == right` failed
  left: [1, 2]
 right: [2, 1]


failures:
    mixed_row_cleanup_order
    zero_duration_exit

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.44s

error: test failed, to rerun pass `-p gui --test qa_presence_codex`
```

`GUI_COLD_CHECK=1 cargo test --locked -p gui --test qa_presence_codex`

```text
running 2 tests
test mixed_row_cleanup_order ... FAILED
test zero_duration_exit ... FAILED

failures:

---- mixed_row_cleanup_order stdout ----

thread 'mixed_row_cleanup_order' (15000270) panicked at crates/gui/tests/qa_presence_codex.rs:25:5:
assertion `left == right` failed
  left: [1, 2]
 right: [2, 1]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- zero_duration_exit stdout ----

thread 'zero_duration_exit' (15000272) panicked at crates/gui/tests/qa_presence_codex.rs:48:5:
assertion `left == right` failed
  left: [Exiting]
 right: [Exiting, Exited]


failures:
    mixed_row_cleanup_order
    zero_duration_exit

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.46s

error: test failed, to rerun pass `-p gui --test qa_presence_codex`
```

Deleted `crates/gui/tests/qa_presence_codex.rs` after both runs.

## r2 verify

**PASS. Both round-one findings are FIXED.**

- **FIXED (class 7).** With motion enabled, the zero-duration `show` exit delivered exactly `[Exiting, Exited]` on the close frame. The following frame delivered no duplicate.
- **FIXED (class 4).** Clearing rows 1 and 2 ran cleanup in order `[2, 1]` both with no listener and with a no-op listener on row 2.

Plain and `GUI_COLD_CHECK=1` runs each passed all 36 tests (2 independent reproducers, 20 `presence_exit`, 9 `k4d_gate`, 5 `dispatch_kinds`). Deleted the temporary `qa_presence_codex.rs` after both runs.
