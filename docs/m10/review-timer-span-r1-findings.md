# TIMER-SPAN r1 review findings

## Codex (gpt-6.2-astra high, paseo 4234fcaf) — FAIL, 5 IMPORTANT, all reproduced

1. systemic — A long UI turn can end without a record: a no-op timer then 75 ms of other work in the same turn gives 0
   records. The 50 ms threshold counts only time inside delivery guards (`Delivery::drop` wire.rs:1159; turn_end from
   engine/turn.rs:255; wire.rs:1212, :1218 compare the delivery subtotal; :1237 drops it).
2. systemic — A nested timer in another window loses its time: A's timer drains B's 75 ms timer; no record in either.
   Delivery nesting is thread-wide (wire.rs:1106) while span timing is window-local (span.rs:218 pauses A, :223
   excludes time away); B's guard returns at wire.rs:1148 before charging B.
3. systemic — A dirty window suppresses another window's long-turn record: A changes text while B runs a 75 ms no-op
   timer; B gets 0 records. component.rs:993 reads shared pending state; wire.rs:1184 evaluates once, :1202 applies the
   same answer to every parked window, :1215 keeps B's time for a future frame.
4. systemic — A timer drained by an input handler is charged twice: 352 ms input+timers in 177 ms elapsed.
   app.rs:793 opens input timing around routing; wire.rs:1019 charges the whole interval and :1159 also charges the
   nested timer; :1375 writes both; record.rs:93, :405 sum both into the budget detector's work.
5. architectural — Reusing the drawn frame number loses the stall in the investigator: wire.rs:1415 saves it, :1223
   reuses it for commit 0; tools/field_profile.py:829 indexes by (window, frame) with setdefault, so the commit-0
   record is dropped.

Repros (public API, `crates/gui/tests/repro_codex.rs`, all 4 failed as stated):

```rust
use gui::{Scenario, clock, profile, text};
use std::{thread::sleep, time::Duration};

fn window() -> Scenario {
    let mut s = Scenario::measuring(|| text("idle"), 200, 120, 1.0).unwrap();
    s.frame("mount").unwrap();
    s
}

#[test]
fn long_turn_short_delivery() {
    let (sink, mut feed) = profile::pool();
    sink.attach();
    let mut s = window();
    feed.drain(|_, _| {});
    s.act("long turn", || {
        clock::after(Duration::ZERO, || {});
        assert!(clock::run_due_timers());
        sleep(Duration::from_millis(75));
    });
    assert_eq!(feed.drain(|_, _| {}), 1, "long turn ends one record");
}

#[test]
fn nested_other_window() {
    let (sink, mut feed) = profile::pool();
    sink.attach();
    let mut a = window();
    let mut b = window();
    feed.drain(|_, _| {});
    a.act("arm", || { clock::after(Duration::ZERO, || { clock::run_due_timers(); }); });
    b.act("arm", || { clock::after(Duration::ZERO, || sleep(Duration::from_millis(75))); });
    a.act("deliver", || { clock::run_due_timers(); });
    assert_eq!(feed.drain(|_, _| {}), 1, "B's long timer ends one record");
}

#[test]
fn dirty_a_idle_b() {
    let (sink, mut feed) = profile::pool();
    sink.attach();
    let shown = gui::reactive::Signal::labeled("shown", false);
    let mut a = Scenario::measuring(
        move || gui::text_bound(move || shown.get().to_string()), 200, 120, 1.0,
    ).unwrap();
    a.frame("mount").unwrap();
    let mut b = window();
    feed.drain(|_, _| {});
    b.act("arm", || { clock::after(Duration::ZERO, || sleep(Duration::from_millis(75))); });
    a.act("dirty A", || { shown.set(true); assert!(clock::run_due_timers()); });
    assert_eq!(feed.drain(|_, _| {}), 1, "B is idle even when A needs a frame");
}

#[test]
fn timer_inside_input() {
    use gui::prelude::*;
    let (sink, mut feed) = profile::pool();
    sink.attach();
    let mut s = Scenario::measuring(
        || gui::div().size(px(100.0)).on_click(|_| {
            clock::after(Duration::ZERO, || sleep(Duration::from_millis(75)));
            assert!(clock::run_due_timers());
        }),
        200, 120, 1.0,
    ).unwrap();
    s.frame("mount").unwrap();
    feed.drain(|_, _| {});
    let start = std::time::Instant::now();
    s.click(10.0, 10.0);
    s.frame("after click").unwrap();
    let elapsed = start.elapsed().as_millis();
    let mut charged = 0;
    feed.drain(|r, _| {
        for at in [40, 44] {
            charged += u128::from(u32::from_le_bytes(r[at..at+4].try_into().unwrap()));
        }
    });
    let work = charged / 1_000_000;
    assert!(work <= elapsed + 2, "{work} ms input + timers in {elapsed} ms");
}
```

Finding 5 repro (`PYTHONPATH=tools python3 -B`):

```python
import field_profile as f
base = dict(window=1, frame=7, t0_ns=1, counts={}, ui={})
records = [dict(base, commit=7), dict(base, commit=0, t0_ns=2, ui={"timers_mail": 75000000})]
s = f.Session("repro")
s.frames_logs.append({"blob": f.blob_out(f.encode_frames(records))})
s.finish()
assert len(s.records) == 2   # fails: retained commits [7]
```

Codex also verified: the 9 supplied tests pass plain and cold; the no-delivery path exits at wire.rs:1181 before any
clock read; disposal of the owner mid-timer passes. The short-idle guard test would also pass with timer timing absent.

## Claude (opus, subagent) — FAIL, 4 IMPORTANT, all reproduced

- C1 systemic — `is_due` means "made due since the last take_due", not "a frame is pending": app.rs:934 (route_pointer),
  :1927, :1938, :1952 call take_due() inside/after turns; window.rs:770, :827 run a second timer turn before the frame
  grant; wire.rs:1184 sees false; :1215/:1223 finish(drawn=false) moves the whole pending record (inputs, causes,
  earlier timer time) into a commit-0 record; the frame that shows the click has cause_bits 0, inputs 0 → false
  steady-redraw (detect.rs:602) and a lost input-to-shown join. Observed: commit-0 (1,0,134,3,205ms) then frame
  (2,2,0,0,0,detectors=1). Repro: click, then a 60 ms no-op timer before the frame (`s.click`, `s.wait(10ms)`).
- C2 = Codex 3 (per-thread due applied to every window; B's idle time adds up into B's next frame: 643 ms).
- C3 = Codex 2 (nested delivery of another window charged nowhere: ~200 ms lost).
- C4 = Codex 5 (frame number reuse; collides with the mount record too; incidents.rs:238 resolves to the drawn frame).
- Plausible: a window closed inside its own timer loses the time (close_took 0). NIT: Field::clear resets last_frame to 0.
- Generator gaps: Scenario never calls take_due between turns; no input steps; one window; no cross-window nesting.

## Merge (orchestrator)

Both: Codex 2 = C3, Codex 3 = C2, Codex 5 = C4. Codex only: 1 (threshold counts delivery time, not the turn), 4
(timer inside input charged twice). Claude only: C1 (due state consumed). All have repros run by the reviewer; all
kept. One root cause: time is accounted per delivery and "frame pending" is a thread-global edge flag, while the
contract is per window per turn.

