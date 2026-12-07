# K4d r1 — Codex review (097da751-0c3e-4eeb-b2db-d7cdded2335c) — FAIL

## Important

1. Resolving an unrelated root releases a removed branch's effect before its owner freezes it. Architectural, classes 2 and 7. The effect observed `open == false`.
   Root cause: one pending-structure flag and one parked queue in the runtime. Either root's resolve() clears the flag and flushes the whole queue; the owning control freezes the branch only when its own root resolves.
   Path: reactive/runtime.rs:1385 (notification) · runtime.rs:1069 (parking) · component.rs:1695 (Root resolve) · runtime.rs:2243 (queue release) · component/control.rs:516 (row freeze)

2. A source panic at an exit deadline strands the frozen row. Systemic, classes 1 and 3. One second after a 200 ms exit, cleanup count still 0.
   Root cause: the frame consumes the deadline before reading the source; when the read panics, commit_control restores the old order and returns before end_exits retires the row or schedules another deadline.
   Path: app.rs:968 · control.rs:1567 (deadline consumed) · control.rs:1339 (source panic return) · control.rs:608 (teardown skipped)

3. Reviving a cleared list does quadratically many key comparisons. Systemic, class 13. 128 keys: 8,258 PartialEq calls; 256: 32,906.
   Root cause: clearing inserts exits in reverse row order; restoring searches the remaining exit vector from the start for each key.
   Path: control.rs:693 · presence.rs:171 (exit append) · control.rs:751 (per-key revival) · presence.rs:178 (linear search)

## Plausible
- Referee can miss a leaving row placed on the wrong side of a present sibling (class 11): live and cold both call order_into; referee checks the leaving node exists, compares physical positions only for keys still in the source. No position fault was run. Path: control.rs:506, 813, 900, 967.

## Repros (public API)

```rust
use gui::{
    Animation, Signal, app::Scenario, component::{each, show},
    div, on_cleanup, prelude::*,
};
use std::{cell::Cell, rc::Rc, time::Duration};

#[test]
fn another_root_cannot_release_a_leaving_effect() {
    let open = Signal::new(true);
    let seen = Rc::new(Cell::new(false));
    let observed = seen.clone();
    let scope = gui::Scope::new();
    let root = scope.run(|| gui::Root::new(move || {
        let observed = observed.clone();
        div().child(show(move || open.get(), move || {
            let observed = observed.clone();
            gui::Effect::new(move || observed.set(!open.get()));
            div().duration_ms(200.0).exit_animation(Animation::exit().fade(0.0))
        })).into_element()
    }));
    let other = scope.run(|| gui::Root::new(|| div().into_element()));
    let _ = root.resolve();
    let _ = other.resolve();
    open.set(false);
    assert!(!seen.get());
    let _ = other.resolve();
    let _ = root.resolve();
    assert!(!seen.get(), "the removed branch observed open=false");
}

#[test]
fn deadline_survives_source_panic() {
    let open = Signal::new(true);
    let fault = Signal::new(false);
    let ends = Rc::new(Cell::new(0));
    let count = ends.clone();
    let mut s = Scenario::measuring(move || {
        let count = count.clone();
        div().child(show(move || {
            assert!(!fault.get(), "source fault");
            open.get()
        }, move || {
            let count = count.clone();
            on_cleanup(move || count.set(count.get() + 1));
            div().duration_ms(200.0).exit_animation(Animation::exit().fade(0.0))
        })).into_element()
    }, 200, 200, 1.0).unwrap();
    s.check_cold(false);
    s.play_motion();
    s.settle().unwrap();
    s.act("close", || open.set(false));
    s.settle().unwrap();
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        s.act("fault", || fault.set(true));
        s.settle().unwrap();
    }));
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        s.wait(Duration::from_secs(1));
        s.settle().unwrap();
    }));
    s.settle().unwrap();
    assert_eq!(ends.get(), 1);
}

thread_local! { static CMPS: Cell<usize> = const { Cell::new(0) }; }

#[derive(Clone, Debug, Eq, Hash)]
struct Key(u32);

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        CMPS.set(CMPS.get() + 1);
        self.0 == other.0
    }
}

fn revive_cost(n: u32) -> usize {
    let active = Signal::new(true);
    let mut s = Scenario::measuring(move || {
        div().child(each(
            move || (0..if active.get() { n } else { 0 }).collect(),
            |v| Key(*v),
            |_| div().duration_ms(1000.0).exit_animation(Animation::exit().fade(0.0)),
        )).into_element()
    }, 200, 200, 1.0).unwrap();
    s.check_cold(false);
    s.play_motion();
    s.settle().unwrap();
    s.act("clear", || active.set(false));
    s.settle().unwrap();
    CMPS.set(0);
    s.act("revive", || active.set(true));
    s.settle().unwrap();
    CMPS.get()
}

#[test]
fn revival_scales() {
    let (a, b) = (revive_cost(128), revive_cost(256));
    assert!(b < 3*a, "128 rows: {a}, 256 rows: {b}");
}
```

Observed output:
```text
another_root_cannot_release_a_leaving_effect panicked: the removed branch observed open=false
deadline_survives_source_panic: assertion `left == right` failed  left: 0 right: 1
revival_scales panicked: 128 rows: 8258, 256 rows: 32906
```
Existing component::/reactive::/presence filters passed plain and GUI_COLD_CHECK=1 (180 passed, 3 ignored); k4d_presence 8 + 1 ignored. Repro file deleted.
