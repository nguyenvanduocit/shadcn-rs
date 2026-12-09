# FIELD-PRESENT r1: Codex review, FAIL (paseo agent 46b140ed-9f75-4bb8-9d85-82ce05c705da)

## X1 IMPORTANT, systemic: inputs handled during render recovery disappear from shown-by

Four button events were sent. After the window closed, `Feed::presents` held only `[1, 2]`, and
`presents_dropped()` was 0.

Root cause: the render thread owns input numbering, but recovery routes platform input straight to the UI. That
route supplies sequence 0 and never adds the input to the present ledger.

Code path:
- recovery diverts input at thread.rs:1214;
- the platform sends the diverted event with sequence 0 at window.rs:1312;
- the UI dispatches it at window.rs:919, bypassing the normal ledger insertion at thread.rs:1661;
- the recovery commit restores routing at thread.rs:1633, with no membership recorded for the diverted click.

## X2 IMPORTANT, systemic: one trackpad gesture becomes two observer actions

Sending Began, Ended, MomentumBegan, MomentumEnded over a stationary view gave `[2, 2]` where `[4]` was expected.
Over an actively scrolling container the same sequence gave `[4]`.

Root cause: render-thread idle after Ended is taken as proof that no momentum follows.

Code path:
- the idle render loop settles presents at thread.rs:1464;
- Ended is marked as closing at present.rs:527;
- the gesture is published and cleared at present.rs:361;
- MomentumBegan opens a new gesture at present.rs:293.

The existing test (present/tests.rs:265) skips the Ended → MomentumBegan transition.

## PLAUSIBLE: a resize fallback may seal GPU timing under the previous frame's tag

`blit_resize_fallback` stamps and seals a timing set without `tag_timing()`. Code path: thread.rs:2228,
gpu/mod.rs:2229, gpu/frame.rs:3411, chunk/timing.rs:237, thread.rs:2334. Not reproduced.

## Repro (crates/gui/tests/repro_cdx.rs, deleted after the run; exit 101: left [1, 2] vs [1, 2, 3, 4]; left [2, 2] vs [4])

```rust
use gui::app::RunOptions;
use gui::compositor::{WheelPhase, input_log::{Event, WheelDelta}};
use gui::observe::InputObserver;
use gui::prelude::*;
use std::{sync::mpsc, thread, time::{Duration, Instant}};

#[track_caller]
fn wait(mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(8);
    while !done() {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn diverted_click_is_shown_after_recovery() {
    let (sink, mut feed) = gui::profile::pool();
    let (tx, rx) = mpsc::channel();
    let release = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let gate = release.clone();
    let mut w = gui::offscreen(move || {
        let clicked = gui::Signal::new(0_u32);
        move || {
            let tx = tx.clone();
            let gate = gate.clone();
            gui::div().size(80.).child(gui::element::text_bound(move || clicked.get().to_string()))
                .on_click(move |_| {
                    clicked.update(|n| *n += 1);
                    tx.send(()).unwrap();
                    wait(|| gate.load(std::sync::atomic::Ordering::Acquire));
                }).into_element()
        }
    }, RunOptions::default().profile(Some(sink)), (80,80), 1., Duration::from_millis(8)).unwrap();
    wait(|| w.presented().commit > 0);
    let before = w.presented().commit;
    w.send(Event::Primary(true));
    w.send(Event::Primary(false));
    rx.recv_timeout(Duration::from_secs(2)).unwrap();
    w.panic_render();
    wait(|| !w.through());
    w.send(Event::Primary(true));
    w.send(Event::Primary(false));
    release.store(true, std::sync::atomic::Ordering::Release);
    rx.recv_timeout(Duration::from_secs(2)).unwrap();
    wait(|| w.through());
    wait(|| w.presented().commit > before);
    drop(w);
    wait(|| feed.is_closed());
    let mut ids = Vec::new();
    feed.presents(|_, members| ids.extend(members.iter().map(|m| m.input_seq)));
    assert_eq!(feed.presents_dropped(), 0);
    assert_eq!(ids, [1, 2, 3, 4]);
}

#[test]
fn momentum_after_idle_is_the_same_gesture() {
    use WheelPhase::*;
    let (tx, rx) = mpsc::channel();
    let observer = InputObserver::new(move |s| {
        if let Some(g) = s.gesture { tx.send(g.inputs).unwrap(); }
    });
    let mut w = gui::offscreen(|| || gui::div().size(80.).into_element(),
        RunOptions::default().on_input(Some(observer)), (80,80), 1., Duration::from_millis(8)).unwrap();
    wait(|| w.presented().commit > 0);
    for phase in [Began, Ended, MomentumBegan, MomentumEnded] {
        w.send(Event::Wheel { delta: WheelDelta::Pixels(0., -1.), phase });
        thread::sleep(Duration::from_millis(35));
    }
    drop(w);
    let reported: Vec<_> = rx.iter().collect();
    assert_eq!(reported, [4]);
}
```
