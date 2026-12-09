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
use gui::{Computed, Effect, Element, Scenario, ScenarioError, Scope, Signal, div};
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

/// `write`: 10^6 writes to one signal no one reads, half `set` (each a
/// change), half `update` (GUI-MONO 2a moved `notify` and `notify_forced`
/// out of the per-`T` body; issue 738).
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn write() {
    const WRITES: u64 = 1_000_000;
    let scope = Scope::new();
    let value = scope.run(|| Signal::new(0_u64));
    measure("write", || {
        for n in 0..WRITES / 2 {
            value.set(n.wrapping_add(1));
            value.update(|v| *v = v.wrapping_add(1));
        }
        assert_eq!(value.get_untracked(), WRITES / 2 + 1, "every write landed");
        value.set(0);
        (0, 0)
    });
    scope.dispose();
}

/// How many rows the keyed cases hold (D265, 2b).
const ROWS: u32 = 10_000;

/// One keyed `each` of [`ROWS`] rows (D265, 2b: GUI-MONO-ROWS). Each round
/// sets the list back to `0..ROWS` and settles, unmeasured, then measures one
/// `edit` of it and its frame: one structure commit. `tick` makes the source
/// read again with the list unchanged. Each row's view gives nothing, so the
/// frame's cost is the commit's, not layout's. Besides the measure's counts the
/// line gives the commit's `mounts` and `store_calls` (the per-`(T, K)` store's
/// entries, D265: one per commit plus one per mounted row).
fn keyed(case: &str, edit: impl Fn(&mut Vec<(u32, u32)>, Signal<u64>)) -> Result<(), ScenarioError> {
    let base: Vec<(u32, u32)> = (0..ROWS).map(|k| (k, k)).collect();
    let (items, tick) = (Signal::new(base.clone()), Signal::new(0_u64));
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(gui::component::each(
                    move || {
                        tick.get();
                        items.get()
                    },
                    |row: &(u32, u32)| row.0,
                    |_| Element::Empty,
                ))
                .into_element()
        },
        100,
        100,
        1.0,
    )?;
    s.settle()?;
    s.take_reports();
    let mut best: Option<(Round, gui::component::StructureStats, u64)> = None;
    for at in 0..=ROUNDS {
        let back = base.clone();
        s.act("reset", move || items.set(back));
        s.settle()?;
        s.take_reports();
        let mut next = base.clone();
        let stats = gui::component::stats();
        let structure = gui::component::structure_stats();
        let store = store_calls();
        let heap = gui::heap::thread();
        let mut counter = gui::instructions::Instructions::start().ok();
        edit(&mut next, tick);
        s.act(case.to_owned(), move || items.set(next));
        s.settle()?;
        let (bindings, frame_alloc) = frame_counts(&s.take_reports());
        let instr = counter
            .as_mut()
            .and_then(gui::instructions::Instructions::read)
            .unwrap_or(0);
        let heap = gui::heap::thread().zip(heap).map(|(after, before)| after.since(before));
        let after = gui::component::stats();
        let did = gui::component::structure_stats().since(structure);
        let store = store_calls().saturating_sub(store);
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
            Some((b, _, _)) => (
                Round {
                    instr: b.instr.min(this.instr),
                    ..this
                },
                did,
                store,
            ),
            None => (this, did, store),
        });
    }
    let (r, did, store) = best.unwrap_or_default();
    assert_eq!(did.commits, 1, "{case}: one structure commit");
    println!(
        "MONO_COST-MEASURE {case}: setups {} unmounts {} bindings {} alloc {} frame_alloc {} bytes {} instr {} mounts {} store_calls {}",
        r.setups, r.unmounts, r.bindings, r.alloc, r.frame_alloc, r.bytes, r.instr, did.mounts, store,
    );
    assert_eq!(
        store,
        did.commits.saturating_add(did.mounts),
        "{case}: the store is entered once per commit and once per mounted row"
    );
    Ok(())
}

/// The keyed stores' entries so far (D265; the `testing` feature's count).
fn store_calls() -> u64 {
    gui::component::StructureStats::store_calls()
}

/// `rows_same`: the source read again, the list unchanged.
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn rows_same() -> Result<(), ScenarioError> {
    keyed("rows_same", |_, tick| tick.update(|n| *n = n.wrapping_add(1)))
}

/// `rows_append`: one row added at the end.
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn rows_append() -> Result<(), ScenarioError> {
    keyed("rows_append", |list, _| list.push((ROWS, ROWS)))
}

/// `rows_move`: one row moved from near the front to near the end.
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn rows_move() -> Result<(), ScenarioError> {
    keyed("rows_move", |list, _| {
        let row = list.remove(10);
        list.insert(list.len().saturating_sub(10), row);
    })
}

/// `rows_remove`: one row taken out of the middle.
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn rows_remove() -> Result<(), ScenarioError> {
    keyed("rows_remove", |list, _| {
        list.remove(list.len() / 2);
    })
}

/// `rows_reverse`: the list reversed.
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn rows_reverse() -> Result<(), ScenarioError> {
    keyed("rows_reverse", |list, _| list.reverse())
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
