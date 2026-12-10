# TIMER-SPAN-REDRAW r1: merged review (2026-12-11)

Brief: docs/m10/review-timer-span-redraw-r1.md. Verdict: **FAIL**, one IMPORTANT finding, which both reviewers report.

## Codex (d3c64572): FAIL

IMPORTANT, class 26: when a compositor-run motion ends, the profile is not told that a frame is due.
- A composited opacity transition reaches its deadline. A 75 ms timer runs before the UI draws the settling frame.
- The profile charges 146 ms to commit 0 and 0 ms to commit 3. Rows `[(0,146),(3,0)]`, run red, exit 101.
- Code path:
  - `motion.rs:1486`: the transition only calls `wake_by(until)`.
  - `app.rs:1987`: `Pipeline::idle` drains timers first.
  - `app.rs:398`: `tell_frame_due` sees only `dirty || animating`.
  - `wire.rs:1407`: the timer record is published before `idle` asks for the frame.
- Repro `review_codex_compositor_settle` (in `profile::wire::turn_tests`, now removed):

```rust
#[test]
fn review_codex_compositor_settle() {
    use crate::compositor::{Headless, MainFrame};
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let fade = Signal::new(false);
    let mut p = crate::app::Pipeline::new(move || {
        div().size(40.).duration_ms(80.)
            .transition(crate::motion::Properties::OPACITY)
            .opacity(move || if fade.get() { 0.2 } else { 1.0 }).into_element()
    }, false);
    let mut h = Headless::new(crate::gpu::GpuRenderer::headless().unwrap(), crate::text::Glyphs::for_os(), false);
    let mut report = Default::default();
    let mut draw = |p: &mut crate::app::Pipeline| {
        p.draw_with(&mut h, MainFrame::at(crate::clock::current_nanos()), (64,64), 1., &mut report);
    };
    draw(&mut p);
    p.act("fade", || fade.set(true));
    draw(&mut p);
    assert!(!crate::clock::scripted());
    let end = crate::clock::instant_of(p.motion().wake_at().unwrap());
    std::thread::sleep(end.saturating_duration_since(std::time::Instant::now()));
    blocks(&mut feed);
    p.act("delivery at settle", || {
        crate::clock::after(Duration::ZERO, || std::thread::sleep(Duration::from_millis(75)));
        assert!(crate::clock::run_due_timers());
    });
    draw(&mut p);
    let rows: Vec<_> = blocks(&mut feed).iter().map(|b| (record(b).commit, timers_mail(b)/MS)).collect();
    assert!(rows.iter().any(|&(c, ms)| c != 0 && ms >= 75), "{rows:?}");
}
```

Other checks passed:
- Two-window ownership.
- Held scroll: `interact.rs:1775`, `app.rs:904`.
- No scheduling regression: live idle rehover and older-frame hover, plain and cold.
- The panic-during-convergence scenario.

## Claude (reviewer): FAIL, same finding confirmed from the code

- **The root cause is class 26: two paths to one judgement.** `idle`'s `Wake` decides whether to draw. `tell_frame_due` works the same answer out again from only part of what `idle` checks.
- **The engineer's reason for leaving this out (claim 4, "needs a clock read") does not hold.** `idle()` already reads `Instant::now()` at `app.rs:1994` whenever `motion.wake_at()` is set. Checking `settled` *before* `drain_timers` and setting `dirty |= ended` lets the one existing tell cover this with no new clock read.
- **NIT:**
  - The once-a-second HUD refresh (`app.rs:2565-2571`) is also decided after the timer turn. A debug-overlay hover move (`app.rs:2450`) is not told either. Both are dev tools only.
  - The comment on `dirty` (`app.rs:135-139`) says it is cleared only by a draw, but `idle` also clears it (`app.rs:1997`).
- **Out of scope:** issue 952 (class 13: a timer that wrote nothing still makes a frame due).
- **Claims 2 and 3, held scroll, two windows, panic and re-entry, referee independence:** all fine (file:line in the reviewer's reply). `timer_span_` 22/22 pass plain and cold.

## Fix decisions (r2)

- **D1: `idle` decides every reason to draw before it runs any turn.**
  - Fold the motion deadline check (and the HUD refresh, in the same place) into `dirty` before `drain_timers`. The single turn-end `tell_frame_due` then sees the same answer `Wake` will give.
  - Do not add a second tell site, and do not add a new clock read.
- **Red test:** the Codex repro above, made a permanent test, red before D1.
- **Generator:** add a step for "composited motion ends, then a timer turn runs" to the `Rehover` generator. The broken variant must be caught.
- **NIT:** fix the `dirty` comment. The debug-overlay hover may stay as it is, with a one-line note.
