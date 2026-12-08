//! MONO_COST measures (GUI-MONO, D265/D269): what cutting gui's closure
//! monomorphization costs at run time. Per-access paths keep their generic,
//! inlined hot path with cold and debug-only steps out of line (D269); `dyn`
//! is allowed only once per user-code call (the handler gate) and per bound
//! setter's eval. Each case drives one of those paths hard and counts the
//! instructions it retires beside its deterministic counts. Each prints one
//! `MONO_COST-MEASURE` line per case for `tools/score.py --measure`; run in
//! release:
//! `cargo test -q --release --locked -p gui --test mono_cost -- --ignored --nocapture --test-threads=1`.
//!
//! `instr` is the least of five rounds after one warm-up round, all in this
//! process; the counts are the last round's (every round does the same work).

use gui::prelude::*;
use gui::{Computed, Effect, Scenario, ScenarioError, Scope, Signal, div};
use std::cell::Cell;
use std::rc::Rc;

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

const ROUNDS: usize = 5;

/// What one round did.
#[derive(Clone, Copy, Default)]
struct Round {
    setups: u64,
    unmounts: u64,
    bindings: u64,
    alloc: u64,
    frame_alloc: u64,
    bytes: u64,
    instr: u64,
}

/// `round` once to warm, then [`ROUNDS`] times: the least instructions and
/// the last round's counts. `round` returns the bindings and frame
/// allocations of the frames it ran.
fn measure(case: &str, mut round: impl FnMut() -> (u64, u64)) {
    let mut best: Option<Round> = None;
    for at in 0..=ROUNDS {
        let stats = gui::component::stats();
        let heap = gui::heap::thread();
        let mut counter = gui::instructions::Instructions::start().ok();
        let (bindings, frame_alloc) = round();
        let instr = counter
            .as_mut()
            .and_then(gui::instructions::Instructions::read)
            .unwrap_or(0);
        let heap = gui::heap::thread().zip(heap).map(|(after, before)| after.since(before));
        let after = gui::component::stats();
        if at == 0 {
            continue;
        }
        let this = Round {
            setups: after.setups.saturating_sub(stats.setups),
            unmounts: after.unmounts.saturating_sub(stats.unmounts),
            bindings,
            alloc: heap.map_or(0, |h| h.allocations),
            frame_alloc,
            bytes: heap.map_or(0, |h| h.allocated),
            instr,
        };
        best = Some(match best {
            Some(b) => Round {
                instr: b.instr.min(this.instr),
                ..this
            },
            None => this,
        });
    }
    let r = best.unwrap_or_default();
    println!(
        "MONO_COST-MEASURE {case}: setups {} unmounts {} bindings {} alloc {} frame_alloc {} bytes {} instr {}",
        r.setups, r.unmounts, r.bindings, r.alloc, r.frame_alloc, r.bytes, r.instr
    );
}

/// A frame's own allocations and bindings.
fn frame_counts(reports: &[gui::inspect::FrameReport]) -> (u64, u64) {
    let alloc = reports
        .iter()
        .map(|r| r.footprint.thread.map_or(0, |h| h.allocations))
        .sum();
    (reports.iter().map(|r| r.bindings).sum(), alloc)
}

/// `read`: 10^6 `Signal::with` reads in one effect run.
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn read() {
    const READS: u64 = 1_000_000;
    let scope = Scope::new();
    let (run, value, sum) = (Signal::new(0_u64), Signal::new(3_u64), Rc::new(Cell::new(0_u64)));
    let total = Rc::clone(&sum);
    scope.run(|| {
        let _effect = Effect::new(move || {
            run.with(|_| ());
            let mut acc = 0_u64;
            for _ in 0..READS {
                acc = acc.wrapping_add(value.with(|v| *v));
            }
            total.set(acc);
        });
    });
    measure("read", || {
        sum.set(0);
        run.update(|n| *n = n.wrapping_add(1));
        assert_eq!(sum.get(), READS * 3, "the effect ran once over every read");
        (0, 0)
    });
    scope.dispose();
}

/// `recompute`: 10^5 recomputes of `Computed`s, a chain of 10 pulled 10^4 times.
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn recompute() {
    const PULLS: u64 = 10_000;
    let scope = Scope::new();
    let source = Signal::new(0_u64);
    let last = scope.run(|| {
        let mut at = Computed::new(move || source.get().wrapping_add(1));
        for _ in 1..10 {
            let prev = at;
            at = Computed::new(move || prev.get().wrapping_add(1));
        }
        at
    });
    measure("recompute", || {
        for _ in 0..PULLS {
            source.update(|n| *n = n.wrapping_add(1));
            let v = last.get();
            assert_eq!(v, source.get_untracked().wrapping_add(10), "the chain recomputed");
        }
        (0, 0)
    });
    scope.dispose();
}

/// `dispatch`: 10^4 clicks, each reaching three handlers. A click goes to
/// the nearest node that has one, so the three sit on the innermost of
/// three nested nodes (each gated on its own) and the outer two have one
/// each that the click never reaches.
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn dispatch() -> Result<(), ScenarioError> {
    const CLICKS: u64 = 10_000;
    let heard = Rc::new(Cell::new(0_u64));
    let h = Rc::clone(&heard);
    let mut s = Scenario::measuring(
        move || {
            let (a, b, c) = (Rc::clone(&h), Rc::clone(&h), Rc::clone(&h));
            div()
                .width(60.0)
                .height(60.0)
                .on_click(|_| ())
                .child(
                    div().width(40.0).height(40.0).on_click(|_| ()).child(
                        div()
                            .width(20.0)
                            .height(20.0)
                            .on_click(move |_| a.set(a.get().wrapping_add(1)))
                            .on_click(move |_| b.set(b.get().wrapping_add(1)))
                            .on_click(move |_| c.set(c.get().wrapping_add(1))),
                    ),
                )
                .into_element()
        },
        100,
        100,
        1.0,
    )?;
    s.settle()?;
    s.take_reports();
    measure("dispatch", || {
        heard.set(0);
        for _ in 0..CLICKS {
            s.click(5.0, 5.0);
        }
        assert_eq!(heard.get(), CLICKS * 3, "each click reached three handlers");
        frame_counts(&s.take_reports())
    });
    Ok(())
}

/// `rebuild`: 1,000 nodes with 5 bound setters each, mounted again.
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn rebuild() -> Result<(), ScenarioError> {
    const NODES: usize = 1_000;
    let (shown, size, shade) = (Signal::new(true), Signal::new(2.0_f32), Signal::new(0.5_f32));
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(gui::component::show(
                    move || shown.get(),
                    move || {
                        div().children((0..NODES).map(move |_| {
                            div()
                                .width(move || size.get())
                                .height(move || size.get())
                                .min_width(move || size.get())
                                .opacity(move || shade.get())
                                .background(move || Some(gui::Color::BLACK))
                        }))
                    },
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )?;
    s.settle()?;
    s.take_reports();
    measure("rebuild", || {
        s.act("hide", || shown.set(false));
        s.settle().expect("a frame");
        s.take_reports();
        s.act("show", || shown.set(true));
        s.settle().expect("a frame");
        frame_counts(&s.take_reports())
    });
    Ok(())
}
