# FIELD-WIRE r1 — Codex review (gpt-6.2-astra, high): FAIL

Five IMPORTANT findings, all reproduced (`cargo test -p gui --lib profile::repro_codex`, 5 failed).

1. **Architectural — one window can consume another window's writes.** The write accumulator belongs to the
   thread, the emitted record to a window. `profile/wire.rs:181` shared field, `wire.rs:297` counts the write,
   `app.rs:1511` selects the drawing window, `wire.rs:646` / `wire.rs:680` copy and clear. Repro
   `window_records_its_own_writes`: `(B, A) = (1, 0)` instead of `(0, 1)`.
2. **Systemic — a notification that resolves clean keeps its cause into the next frame.** `a` 0→2 leaves a
   computed parity unchanged, the effect correctly skips; when `b` later wakes it, the op is charged to `a`.
   `reactive/runtime.rs:1730` marks, `:2826`/`:2831` clear pending without the cause, `:1787` keeps the old
   cause on the next mark, `:2449` consumes it. Repro `skipped_effect_forgets_old_mark`: `a` instead of `b`.
3. **Systemic — timer and mail delivery lose their typed frame cause.** Timer enters user code at
   `clock.rs:61`, mailbox at `mailbox.rs:615`, with no cause; `wire.rs:303` sets the Signal bit, copied at
   `wire.rs:643`. Repro `delivered_work_sets_its_frame_cause`: `(2, 2)` instead of `(128, 64)`.
4. **Systemic — a panic in a `Feed::drain` reader permanently removes a pool block.** `pool.rs:291` takes the
   block, `:292` decrements pending, `:293` calls the reader; an unwind skips the return at `:296`; the next 64
   frames hit an empty free queue at `:111`. Repro `reader_unwind_preserves_capacity`: `(63, 1)` not `(64, 0)`.
5. **Systemic — FIELD-OBS-MEASURE cannot see a second wake after the first is latched.**
   `tests/field_obs_measure.rs:249` snapshots wakes, `:254` drains, but only `Feed::wait` (`pool.rs:326`)
   acknowledges; `pool.rs:61` coalesces later wakes while latched, so the idle delta at `:291` can read 0 when
   a consumer following the wait protocol would wake. Repro `measure_observes_a_second_due_wake`: 1 vs 2.

Also: the seeded generator's increment-and-sum workload misses the equal-computed transition of finding 2.

## Repro file (crates/gui/src/profile/repro_codex.rs, deleted after the run)

```rust
use super::{Frame, Op, pool, site::Name, wire};
use crate::reactive::{Computed, Effect, Signal};
use std::panic::{AssertUnwindSafe, catch_unwind};

fn finish() -> Frame {
    let mut frame = Frame::default();
    wire::end_frame(&wire::FrameEnd::default(), &mut frame);
    frame
}

#[test]
fn skipped_effect_forgets_old_mark() {
    let a = Signal::labeled("a", 0);
    let b = Signal::labeled("b", 0);
    let parity = Computed::new(move || a.get() % 2);
    let _e = Effect::new(move || { parity.get(); b.get(); });
    finish();
    a.set(2);
    assert!(!finish().entries.iter().any(|e| e.key.op == Op::Effect));
    b.set(1);
    let frame = finish();
    let op = frame.entries.iter().find(|e| e.key.op == Op::Effect).unwrap();
    assert_eq!(wire::name_of(op.key.why), Some(Name::Label("b")));
}

#[test]
fn reader_unwind_preserves_capacity() {
    let (sink, mut feed) = pool();
    sink.attach();
    finish();
    assert!(catch_unwind(AssertUnwindSafe(|| feed.drain(|_| panic!("reader")))).is_err());
    for _ in 0..64 { finish(); }
    assert_eq!((feed.pending(), feed.dropped()), (64, 0));
}

#[test]
fn measure_observes_a_second_due_wake() {
    let count = |ack| {
        let (sink, mut feed) = pool();
        sink.attach();
        let mut frame = Frame::default();
        for grant_ns in [1, u64::MAX] {
            wire::caused(super::CauseKind::Resize);
            wire::end_frame(&wire::FrameEnd { grant_ns, ..Default::default() }, &mut frame);
            if ack && feed.pending() == 1 && grant_ns == 1 { assert!(feed.wait()); }
            feed.drain(|_| {});
        }
        feed.wakes()
    };
    assert_eq!(count(false), count(true));
}

#[test]
fn window_records_its_own_writes() {
    use crate::prelude::*;
    let window = || crate::Scenario::measuring(|| crate::div().into_element(), 100, 100, 1.).unwrap();
    let mut a = window();
    let mut b = window();
    a.settle().unwrap();
    b.settle().unwrap();
    let v = Signal::labeled("A only", 0);
    a.act("write in A", || v.set(1));
    let other = b.frame("B first").unwrap().record.writes();
    let owner = a.frame("A next").unwrap().record.writes();
    assert_eq!((other, owner), (0, 1));
}

#[test]
fn delivered_work_sets_its_frame_cause() {
    use crate::prelude::*;
    use std::time::Duration;
    let mut s = crate::Scenario::measuring(|| crate::div().into_element(), 100, 100, 1.).unwrap();
    s.settle().unwrap();
    let v = Signal::labeled("timer value", 0);
    let _e = Effect::new(move || { v.get(); });
    let tx = s.read(|| crate::mailbox(move |(): ()| v.set(2)));
    s.act("schedule", || { crate::clock::after(Duration::ZERO, move || v.set(1)); });
    s.at(Duration::from_millis(1));
    let frame = s.frame("after timer").unwrap();
    assert_eq!(v.get_untracked(), 1);
    tx.send(()).unwrap();
    let mail = s.frame("after mail").unwrap();
    assert_eq!(v.get_untracked(), 2);
    assert_eq!((frame.record.cause_bits(), mail.record.cause_bits()),
               (super::CauseKind::Timer.bit(), super::CauseKind::Mail.bit()));
}
```
