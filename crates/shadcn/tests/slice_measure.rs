//! SLICE (D056): the interaction measurements the slice is judged by, one
//! harness for "before" (the legacy path) and "after" (run-once): a tab
//! change with panels kept and not kept at 5 and 500 tabs, a select open
//! and close at 10 and 1 000 options, and mounting 1 000 and 10 000
//! options. Each prints one line per interaction; run in release:
//!
//! ```text
//! cargo test --release -p shadcn --test slice_measure -- --ignored --nocapture --test-threads=1
//! ```
//!
//! What is measured, per interaction (median over the repeats):
//! - `alloc`/`bytes`: what the UI thread allocated from the act's start to
//!   its frame's end (`gui::heap::thread`), the turn included;
//! - `frame_alloc`: what the frame alone allocated (`FrameReport::footprint.thread`);
//! - `bindings`: `FrameReport::bindings`;
//! - `instr`: retired instructions of act + frame (`gui::instructions`; the
//!   whole process on macOS);
//! - `setups`/`unmounts`: instances set up and torn down (`gui::component::stats`).

#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]
#![expect(clippy::print_stdout, reason = "a measurement prints what it measured")]

use gui::app::Scenario;
use gui::prelude::*;
use gui::{Element, Signal, div, text};
use shadcn::{select, tabs};

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

/// One interaction's numbers.
#[derive(Clone, Copy, Default, Debug)]
struct Sample {
    alloc: u64,
    bytes: u64,
    frame_alloc: u64,
    bindings: u64,
    instr: u64,
    setups: u64,
    unmounts: u64,
}

fn median(mut v: Vec<u64>) -> u64 {
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0)
}

fn summary(samples: &[Sample]) -> Sample {
    let m = |f: fn(&Sample) -> u64| median(samples.iter().map(f).collect());
    Sample {
        alloc: m(|s| s.alloc),
        bytes: m(|s| s.bytes),
        frame_alloc: m(|s| s.frame_alloc),
        bindings: m(|s| s.bindings),
        instr: m(|s| s.instr),
        setups: m(|s| s.setups),
        unmounts: m(|s| s.unmounts),
    }
}

/// Run `f` as one act and draw its frame.
fn measure(s: &mut Scenario, f: impl FnOnce()) -> Sample {
    let stats = gui::component::stats();
    let mut counter = gui::instructions::Instructions::start().ok();
    let before = gui::heap::thread().expect("the counting allocator is installed");
    s.act("measured", f);
    let r = s.frame("measured").expect("a frame");
    let after = gui::heap::thread().expect("the counting allocator is installed");
    let instr = counter
        .as_mut()
        .and_then(gui::instructions::Instructions::read)
        .unwrap_or(0);
    let took = after.since(before);
    let now = gui::component::stats();
    Sample {
        alloc: took.allocations,
        bytes: took.allocated,
        frame_alloc: r
            .footprint
            .thread
            .zip(r.footprint.committed)
            .map_or(0, |(t, c)| t.since(c).allocations),
        bindings: r.bindings,
        instr,
        setups: now.setups.saturating_sub(stats.setups),
        unmounts: now.unmounts.saturating_sub(stats.unmounts),
    }
}

fn print(what: &str, s: Sample) {
    println!(
        "SLICE-MEASURE {what}: alloc {} bytes {} frame_alloc {} bindings {} instr {} setups {} unmounts {}",
        s.alloc, s.bytes, s.frame_alloc, s.bindings, s.instr, s.setups, s.unmounts
    );
}

fn tab(i: usize) -> String {
    format!("t{i}")
}

/// Tabs of `n` triggers, panels kept or not, selecting `value`.
fn tabs_page(n: usize, keep: bool, value: Signal<String>) -> Element {
    tabs(value, move |cx| {
        std::iter::once(cx.list(|l| (0..n).map(move |i| l.trigger(tab(i), tab(i))).collect()))
            .chain((0..n).map(move |i| {
                cx.content(tab(i))
                    .child(div().child(text(format!("panel {i}"))))
                    .finish()
            }))
            .collect()
    })
    .keep_mounted(keep)
    .into_element()
}

fn tab_change(n: usize, keep: bool) -> Sample {
    let value = Signal::new(tab(1));
    let mut s = Scenario::measuring(move || tabs_page(n, keep, value), 800, 400, 1.0).expect("a scenario");
    s.settle().expect("settled");
    for i in [2, 1, 2, 1] {
        s.act("warm", || value.set(tab(i)));
        s.settle().expect("settled");
    }
    let samples: Vec<Sample> = (0..100)
        .map(|k| {
            let to = if k % 2 == 0 { 2 } else { 1 };
            let m = measure(&mut s, || value.set(tab(to)));
            s.settle().expect("settled");
            m
        })
        .collect();
    summary(&samples)
}

/// A select of `n` options, its open state kept by the caller.
fn select_page(n: usize, open: Signal<bool>) -> Element {
    div()
        .child(
            select(gui::Bind::<Option<String>>::default(), move |cx| {
                vec![
                    cx.value("Pick"),
                    cx.content(move |c| {
                        (0..n)
                            .map(move |i| c.item(format!("o{i}"), format!("Option {i}")).finish())
                            .collect()
                    })
                    .finish(),
                ]
            })
            .open(open)
            .width(180.0),
        )
        .into_element()
}

fn select_open_close(n: usize) -> (Sample, Sample) {
    let open = Signal::new(false);
    let mut s = Scenario::measuring(move || select_page(n, open), 800, 600, 1.0).expect("a scenario");
    s.settle().expect("settled");
    for up in [true, false, true, false] {
        s.act("warm", || open.set(up));
        s.settle().expect("settled");
    }
    let (mut opens, mut closes) = (Vec::new(), Vec::new());
    for _ in 0..30 {
        opens.push(measure(&mut s, || open.set(true)));
        s.settle().expect("settled");
        closes.push(measure(&mut s, || open.set(false)));
        s.settle().expect("settled");
    }
    (summary(&opens), summary(&closes))
}

/// Mounting `n` options into a closed select, in one act.
fn options_mount(n: usize) -> Sample {
    let shown = Signal::new(false);
    let open = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    select(gui::Bind::<Option<String>>::default(), move |cx| {
                        vec![
                            cx.value("Pick"),
                            cx.content_layout(move |_, r| {
                                r.show(
                                    move || shown.get(),
                                    move |c, r| {
                                        for i in 0..n {
                                            r.push(c.item(format!("o{i}"), format!("Option {i}")).finish());
                                        }
                                    },
                                );
                            })
                            .finish(),
                        ]
                    })
                    .open(open)
                    .width(180.0),
                )
                .into_element()
        },
        800,
        600,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("settled");
    let m = measure(&mut s, || shown.set(true));
    s.settle().expect("settled");
    m
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn slice_tab_change() {
    for n in [5, 500] {
        print(&format!("tab change kept n={n}"), tab_change(n, true));
        print(&format!("tab change not kept n={n}"), tab_change(n, false));
    }
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn slice_select_open_close() {
    for n in [10, 1000] {
        let (open, close) = select_open_close(n);
        print(&format!("select open n={n}"), open);
        print(&format!("select close n={n}"), close);
    }
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn slice_options_mount() {
    for n in [1000, 10000] {
        print(&format!("options mount n={n}"), options_mount(n));
    }
}

#[test]
fn select_window_measures_pinned_alignment_anchor() {
    use gui::component::once;
    use gui::list::{ListState, virtual_each_in};

    const ANCHOR: u64 = 9_000;
    let list = ListState::new(24.0);
    let mut scene = Scenario::measuring(
        move || {
            once::component(move || {
                list.active_from(|| Some(ANCHOR));
                virtual_each_in(
                    &list,
                    || 10_000,
                    std::convert::identity,
                    |row| {
                        if row.index_untracked() == ANCHOR {
                            div().named("select-anchor").height(48.0)
                        } else {
                            div().height(24.0)
                        }
                    },
                    |viewport| viewport,
                )
                .width(180.0)
                .height(240.0)
            })
            .into_element()
        },
        400,
        300,
        1.0,
    )
    .expect("select window");
    scene.settle().expect("settled");
    assert_eq!(list.pinned(), [ANCHOR]);
    let text = scene
        .last()
        .nodes
        .iter()
        .find(|node| node.name == Some("select-anchor"))
        .expect("pinned anchor is built");
    assert_eq!(text.bounds(gui::inspect::OUTSIDE).height, 48.0);
    assert!(
        list.is_measured(ANCHOR),
        "the built anchor is 48 px, but the extent uses {} px",
        list.offset_of(ANCHOR + 1) - list.offset_of(ANCHOR)
    );
}
