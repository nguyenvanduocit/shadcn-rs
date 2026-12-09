//! FIELD-OBS-MEASURE (ADR-0051 §9, D300): what the field profile adds to
//! the UI thread, per interaction, written by FIELD-WIRE.
//!
//! Each case runs twice on this thread, profiling off then on (a warm-up
//! run first, so caches the first run fills are filled for both), with the
//! same interactions; what differs is the profile's. Per case it prints
//! `field_alloc` (allocations on minus off, input and frame), `idle_wakeups`
//! (consumer wakes over steady frames after the interactions),
//! `dropped_blocks` (record blocks the pool had no room for, the consumer
//! draining as it is woken), `timed_ops` and `tally_touches` (the last
//! measured frame's, D300's added-time counts) and the case's shape. The
//! three first are asserted zero (D300: a breach fails the command).
//!
//! D308 prices standalone spans, shared sibling boundaries and counted-only
//! tally touches separately. D317 also charges the conversion to nanoseconds
//! once per published entry. Each cost is the minimum of 5 runs of 20,000.
//! Both span costs include their two tally touches. Per case `FIELD-OBS-COST`
//! reports the sum, the median input-to-commit time with profiling off
//! (`ui_ns_off`), and the added share (`added_pct`). A steady idle frame
//! times and touches nothing, asserted (D300).

use gui::prelude::*;
use gui::reactive::Effect;
use gui::{Color, Element, ListState, Scenario, ScenarioError, Signal, TextField, div, once, text, text_input};

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

/// Interactions run before the measured ones (caches, buffers, interners).
const WARM: u32 = 4;
/// Interactions measured.
const MEASURED: u32 = 4;
/// Steady frames after the interactions: the idle the consumer must sleep through.
const IDLE_FRAMES: u32 = 8;
/// App Data's rows: ~420 nodes, ~610 timed ops (D300's field shape).
const APP_ROWS: u32 = 38;

#[derive(Clone, Copy, Debug)]
enum Case {
    /// Nothing changes: frames drawn with no cause.
    SteadyIdle,
    /// A 10,000-row list scrolled by one row.
    ScrollOneRow,
    /// A character typed into a focused field.
    Keystroke,
    /// A 10,000-row list jumped by 400 rows: a new window of rows.
    Scroll10k,
    /// A data view of 38 rows refreshed by a click (D300's App Data shape).
    AppData,
}

impl Case {
    fn name(self) -> &'static str {
        match self {
            Self::SteadyIdle => "steady_idle",
            Self::ScrollOneRow => "scroll_one_row",
            Self::Keystroke => "keystroke",
            Self::Scroll10k => "scroll_10k",
            Self::AppData => "app_data",
        }
    }
}

type Step = Box<dyn FnMut(&mut Scenario, u32)>;

fn list_case(rows_per_step: u64) -> Result<(Scenario, Step), ScenarioError> {
    let state = ListState::new(24.0);
    let st = state;
    let s = Scenario::measuring(
        move || -> Element {
            div()
                .width(300.0)
                .child(
                    gui::virtual_each(
                        &st,
                        || 10_000,
                        |i| i,
                        |row| {
                            div()
                                .height(24.0)
                                .child(text(format!("row {}", row.key())))
                                .into_element()
                        },
                    )
                    .height(400.0),
                )
                .into_element()
        },
        300,
        420,
        1.0,
    )?;
    let step: Step = Box::new(move |s, i| {
        let to = u64::from(i).saturating_add(1).saturating_mul(rows_per_step);
        s.act("scroll", || state.scroll_to_row(to));
    });
    Ok((s, step))
}

fn keystroke_case() -> Result<(Scenario, Step), ScenarioError> {
    let field = TextField::new("");
    let mut s = Scenario::measuring(
        move || div().width(300.0).child(text_input(&field).width(280.0)).into_element(),
        300,
        80,
        1.0,
    )?;
    s.settle()?;
    let focus = field.focus;
    s.act("focus", || focus.focus());
    let step: Step = Box::new(|s, _| s.type_text("a"));
    Ok((s, step))
}

fn idle_case() -> Result<(Scenario, Step), ScenarioError> {
    let s = Scenario::measuring(
        || {
            div()
                .width(300.0)
                .children((0..20).map(|i| text(format!("line {i}"))))
                .into_element()
        },
        300,
        420,
        1.0,
    )?;
    let step: Step = Box::new(|_, _| {});
    Ok((s, step))
}

/// One row: a label, a value that changes, three texts that read the tick
/// and give the same string, five cells with two bound styles each, a row
/// background and an effect on its value: 11 nodes, 15 bindings and an
/// effect per refresh.
fn app_row(i: u32, value: Signal<u32>, tick: Signal<u32>) -> Element {
    once::component(move || {
        Effect::new(move || {
            value.get();
        });
        let shade = move || {
            if tick.get() & 1 == 0 {
                Color::WHITE
            } else {
                Color::hex(0x00f4_f4f5)
            }
        };
        div()
            .height(20.0)
            .background(shade)
            .child(text(format!("r{i}")))
            .child(gui::text_bound(move || format!("{}", value.get())))
            .children((0..3).map(move |c| {
                gui::text_bound(move || {
                    tick.get();
                    format!("c{c}")
                })
            }))
            .children((0..5).map(move |_| {
                div()
                    .width(12.0)
                    .height(12.0)
                    .background(shade)
                    .opacity(move || if tick.get().checked_rem(3) == Some(0) { 1.0 } else { 0.9 })
            }))
    })
    .named("Row")
    .key(u64::from(i))
    .into_element()
}

fn app_case() -> Result<(Scenario, Step), ScenarioError> {
    let mut s = Scenario::measuring(
        || {
            once::component(|| {
                let tick = Signal::labeled("tick", 0_u32);
                let values: Vec<Signal<u32>> = (0..APP_ROWS).map(|_| Signal::labeled("row value", 0)).collect();
                let rows = values.clone();
                div()
                    .width(600.0)
                    .child(
                        div()
                            .width(80.0)
                            .height(24.0)
                            .child(text("refresh"))
                            .on_click(move |_| {
                                for v in &rows {
                                    v.update(|n| *n = n.saturating_add(1));
                                }
                                tick.update(|t| *t = t.saturating_add(1));
                            }),
                    )
                    .children(
                        values
                            .iter()
                            .enumerate()
                            .map(move |(i, v)| app_row(u32::try_from(i).unwrap_or(0), *v, tick)),
                    )
            })
            .named("AppData")
            .into_element()
        },
        600,
        900,
        1.0,
    )?;
    s.settle()?;
    let (x, y) = s.locate("refresh")?;
    let step: Step = Box::new(move |s, _| {
        s.click(x, y);
    });
    Ok((s, step))
}

fn case(c: Case) -> Result<(Scenario, Step), ScenarioError> {
    match c {
        Case::SteadyIdle => idle_case(),
        Case::ScrollOneRow => list_case(1),
        Case::Keystroke => keystroke_case(),
        Case::Scroll10k => list_case(400),
        Case::AppData => app_case(),
    }
}

/// What one run of a case measured.
#[derive(Debug, Default)]
struct Run {
    /// Allocations over the measured interactions: input and frame.
    alloc: u64,
    idle_wakeups: u64,
    dropped: u64,
    timed: u64,
    shared: u64,
    touches: u64,
    entries: u64,
    ops: u64,
    nodes: usize,
    layout_runs: u64,
    shapes: u64,
    records: usize,
    bindings: u64,
    /// Each measured interaction's UI time, input to commit, ns.
    ui_ns: Vec<u64>,
}

/// The median of `ns` (0 when empty).
fn median(ns: &[u64]) -> u64 {
    let mut sorted = ns.to_vec();
    sorted.sort_unstable();
    sorted
        .get(sorted.len().checked_div(2).unwrap_or(0))
        .copied()
        .unwrap_or(0)
}

fn allocations<R>(f: impl FnOnce() -> R) -> (R, u64) {
    let (r, heap) = gui::heap::measure(f);
    (r, heap.map_or(u64::MAX, |h| h.allocations))
}

fn run(c: Case, on: bool) -> Result<Run, ScenarioError> {
    gui::profile::enable(on);
    // A new pool per run: attaching it closes the last one.
    let (sink, mut feed) = gui::profile::pool();
    sink.attach();
    let (mut s, mut step) = case(c)?;
    s.settle()?;
    let mut woken = feed.wakes();
    // The consumer drains when it is woken, as its thread would.
    let mut consume = |feed: &mut gui::profile::Feed| {
        if feed.wakes() != woken {
            woken = feed.wakes();
            feed.drain(|_, _| {});
            feed.names(|_| {});
        }
    };
    let mut out = Run::default();
    for i in 0..WARM.saturating_add(MEASURED) {
        let began = std::time::Instant::now();
        let ((), input) = allocations(|| step(&mut s, i));
        let report = s.frame("step")?;
        let took = u64::try_from(began.elapsed().as_nanos()).unwrap_or(u64::MAX);
        consume(&mut feed);
        if i < WARM {
            continue;
        }
        out.ui_ns.push(took);
        let frame = report.footprint.thread.map_or(u64::MAX, |t| t.allocations);
        out.alloc = out.alloc.saturating_add(input).saturating_add(frame);
        out.timed = report.record.timed_ops();
        out.shared = report.record.shared_boundaries();
        out.touches = report.record.tally_touches();
        out.entries = u64::try_from(report.record.entries()).unwrap_or(u64::MAX);
        out.ops = report.record.ops();
        out.nodes = report.diff.nodes;
        out.layout_runs = report.layout.misses;
        out.shapes = report.shaped;
        out.records = report.paint.recorded;
        out.bindings = report.bindings;
    }
    // The idle after: steady frames, the consumer asleep.
    feed.drain(|_, _| {});
    let before = feed.wakes();
    for _ in 0..IDLE_FRAMES {
        let report = s.frame("idle")?;
        if on {
            assert_eq!(
                (report.record.timed_ops(), report.record.tally_touches()),
                (0, 0),
                "{}: a steady idle frame times and touches nothing (D300)",
                c.name()
            );
        }
    }
    out.idle_wakeups = feed.wakes().saturating_sub(before);
    out.dropped = feed.dropped();
    drop(s);
    gui::profile::enable(true);
    Ok(out)
}

/// The headless docs workloads use the same frame-end bits the worker reads.
#[test]
fn field_detect_class20_docs_workloads() -> Result<(), ScenarioError> {
    for c in [
        Case::SteadyIdle,
        Case::ScrollOneRow,
        Case::Keystroke,
        Case::Scroll10k,
        Case::AppData,
    ] {
        let (mut s, mut step) = case(c)?;
        s.settle()?;
        for i in 0..8 {
            step(&mut s, i);
            let report = s.frame("ordinary interaction")?;
            let bytes = report.record.encode();
            assert_eq!(&bytes[256..260], &[0; 4], "{} step {i}", c.name());
        }
    }
    Ok(())
}

#[test]
#[ignore = "deterministic FIELD-OBS counts (D300)"]
#[expect(clippy::print_stdout, reason = "the harness prints its counts for score.py")]
fn field_obs_measure() -> Result<(), ScenarioError> {
    assert!(gui::heap::thread().is_some(), "the counting allocator is installed");
    // D308 (b): the minimum of 5 runs of 20,000.
    let (mut span_ns, mut sibling_ns, mut touch_ns) = (u64::MAX, u64::MAX, u64::MAX);
    let mut conversion_ns = u64::MAX;
    for _ in 0..5 {
        let (spans, touches) = gui::profile::span_cost(20_000);
        span_ns = span_ns.min(spans.checked_div(20_000).unwrap_or(0));
        sibling_ns = sibling_ns.min(gui::profile::sibling_span_cost(20_000).checked_div(20_000).unwrap_or(0));
        touch_ns = touch_ns.min(touches.checked_div(20_000).unwrap_or(0));
        conversion_ns = conversion_ns.min(
            gui::profile::entry_conversion_cost(20_000)
                .checked_div(20_000)
                .unwrap_or(0),
        );
    }
    println!(
        "FIELD-OBS-COST span_cost: span_ns {span_ns} touch_ns {touch_ns} sibling_ns {sibling_ns} conversion_ns {conversion_ns}"
    );
    for c in [
        Case::SteadyIdle,
        Case::ScrollOneRow,
        Case::Keystroke,
        Case::Scroll10k,
        Case::AppData,
    ] {
        // Warm-up: what a first run on this thread fills, for both.
        run(c, true)?;
        let off = run(c, false)?;
        let on = run(c, true)?;
        let field_alloc = on.alloc.saturating_sub(off.alloc);
        println!(
            "FIELD-OBS-MEASURE {}: field_alloc {field_alloc} idle_wakeups {} dropped_blocks {} timed_ops {} \
             tally_touches {} ops {} nodes {} layout_runs {} shapes {} records {} bindings {}",
            c.name(),
            on.idle_wakeups,
            on.dropped,
            on.timed,
            on.touches,
            on.ops,
            on.nodes,
            on.layout_runs,
            on.shapes,
            on.records,
            on.bindings,
        );
        // D308 (a): a span pair's cost holds its own two touches.
        assert!(on.shared <= on.timed, "a shared boundary starts a timed op");
        let standalone = on.timed.saturating_sub(on.shared);
        let added = standalone
            .saturating_mul(span_ns)
            .saturating_add(on.shared.saturating_mul(sibling_ns))
            .saturating_add(on.entries.saturating_mul(conversion_ns))
            .saturating_add(
                on.touches
                    .saturating_sub(on.timed.saturating_mul(2))
                    .saturating_mul(touch_ns),
            );
        // D308 (c): the share of the UI time with the profile off, in
        // hundredths of a percent.
        let ui_ns_off = median(&off.ui_ns);
        let bp = added.saturating_mul(10_000).checked_div(ui_ns_off).unwrap_or(0);
        println!(
            "FIELD-OBS-COST {}: added_ns {added} ui_ns_off {ui_ns_off} added_pct {}.{:02} alloc_off {} alloc_on {} shared_boundaries {} entries {}",
            c.name(),
            bp.checked_div(100).unwrap_or(0),
            bp.checked_rem(100).unwrap_or(0),
            off.alloc,
            on.alloc,
            on.shared,
            on.entries
        );
        if matches!(c, Case::SteadyIdle) {
            // D308 (d): D300's steady idle frame.
            assert_eq!(
                (on.timed, on.touches),
                (0, 0),
                "steady_idle times and touches nothing (D300)"
            );
        }
        // On allocates no more than off. Not equality: the app's own text
        // shaping varies by a glyph or two between runs (shapes 7 or 8 on
        // App Data), in either run.
        assert_eq!(
            field_alloc,
            0,
            "{}: the profile allocates nothing per frame (D300): on {} off {}",
            c.name(),
            on.alloc,
            off.alloc
        );
        assert_eq!(on.idle_wakeups, 0, "{}: no wakeup while idle (D300)", c.name());
        assert_eq!(on.dropped, 0, "{}: no record block dropped (D300)", c.name());
        assert_eq!(off.timed, 0, "{}: off times nothing", c.name());
    }
    Ok(())
}

/// Issue 846 (FIELD-SEND-A): from outside the crate, as gui-telemetry
/// attaches it, a pool takes one block per live frame, under
/// `GUI_COLD_CHECK=1` too (a check's own profile is thrown away, never the
/// live frame's).
#[test]
fn live_frames_reach_an_attached_pool() -> Result<(), ScenarioError> {
    let (sink, mut feed) = gui::profile::pool();
    sink.attach();
    let mut s = Scenario::measuring(|| div().width(100.0).child(text("hi")).into_element(), 100, 100, 1.0)?;
    feed.drain(|_, _| {});
    for _ in 0..5 {
        s.frame("frame")?;
    }
    assert!(!feed.is_closed());
    assert_eq!(feed.drain(|_, _| {}), 5, "one block per live frame");
    Ok(())
}

/// Issue 846, the pool attached after the scenario is made.
#[test]
fn live_frames_reach_a_pool_attached_late() -> Result<(), ScenarioError> {
    let mut s = Scenario::measuring(|| div().width(100.0).child(text("hi")).into_element(), 100, 100, 1.0)?;
    s.frame("first")?;
    let (sink, mut feed) = gui::profile::pool();
    sink.attach();
    for _ in 0..5 {
        s.frame("frame")?;
    }
    assert!(!feed.is_closed());
    assert_eq!(feed.drain(|_, _| {}), 5, "one block per live frame");
    Ok(())
}
