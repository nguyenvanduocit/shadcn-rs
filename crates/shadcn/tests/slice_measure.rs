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
use primitives::Availability;
use primitives::listbox::{Options, options_fn};
use shadcn::{select, tabs};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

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
fn select_page(n: usize, open: Signal<bool>, aligned: Option<usize>) -> Element {
    let position = if aligned.is_some() {
        shadcn::SelectPosition::ItemAligned
    } else {
        shadcn::SelectPosition::Popper
    };
    let chosen = gui::Bind::default_value(aligned.map(|row| format!("o{row}")));
    div()
        .when(aligned.is_some(), |d| d.padding_top(120.0))
        .child(
            select(chosen, move |cx| {
                vec![
                    cx.value("Pick"),
                    cx.content_indexed(option_source(n), |_| Vec::new())
                        .position(position)
                        .finish(),
                ]
            })
            .open(open)
            .width(180.0),
        )
        .into_element()
}

fn option_source(n: usize) -> impl Fn() -> Rc<dyn Options<String>> {
    let source: Rc<dyn Options<String>> = Rc::new(options_fn(
        n,
        |_| Availability::Enabled,
        |i| format!("Option {i}").into(),
        |i| Some(format!("o{i}")),
    ));
    move || Rc::clone(&source)
}

fn select_open_close(n: usize, aligned: Option<usize>) -> (Sample, Sample, Sample) {
    let open = Signal::new(false);
    let mut s = Scenario::measuring(move || select_page(n, open, aligned), 800, 600, 1.0).expect("a scenario");
    s.settle().expect("settled");
    let first = measure(&mut s, || open.set(true));
    s.settle().expect("settled");
    for up in [false, true, false] {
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
    (first, summary(&opens), summary(&closes))
}

fn counted_select_open(n: usize, disabled_prefix: bool) -> (Sample, (usize, usize)) {
    let open = Signal::new(false);
    let last = n.saturating_sub(1);
    let reads = Rc::new(Cell::new((0_usize, 0_usize)));
    let availability_reads = Rc::clone(&reads);
    let value_reads = Rc::clone(&reads);
    let source: Rc<dyn Options<String>> = Rc::new(options_fn(
        n,
        move |i| {
            if !gui::engine::forking() {
                let (availability, values) = availability_reads.get();
                availability_reads.set((availability.saturating_add(1), values));
            }
            Availability::from_disabled(disabled_prefix && i < last)
        },
        |i| format!("Option {i}").into(),
        move |i| {
            if !gui::engine::forking() {
                let (availability, values) = value_reads.get();
                value_reads.set((availability, values.saturating_add(1)));
            }
            Some(format!("o{i}"))
        },
    ));
    let chosen = (!disabled_prefix).then(|| format!("o{last}"));
    let mut scene = Scenario::measuring(
        move || {
            let source = Rc::clone(&source);
            div()
                .child(
                    select(gui::Bind::default_value(chosen.clone()), move |cx| {
                        let source = Rc::clone(&source);
                        vec![
                            cx.value("Pick"),
                            cx.content_indexed(move || Rc::clone(&source), |_| Vec::new()).finish(),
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
    .expect("select");
    scene.settle().expect("closed");
    reads.set((0, 0));
    let sample = measure(&mut scene, || open.set(true));
    scene.settle().expect("opened");
    (sample, reads.get())
}

#[test]
fn select_open_reads_only_the_window() {
    let reads = [true, false].map(|disabled_prefix| {
        let (small, small_reads) = counted_select_open(1_000, disabled_prefix);
        let (large, large_reads) = counted_select_open(10_000, disabled_prefix);
        assert_eq!(small.bindings, large.bindings, "opening bindings at 1k and 10k");
        (small_reads, large_reads)
    });
    assert!(
        reads
            .iter()
            .all(|(small, large)| small == large && small.0 <= 512 && small.1 <= 512),
        "1k and 10k reads (availability, value), disabled prefix then far selection: {reads:?}"
    );
}

#[test]
fn select_first_open_keeps_its_binding_budget() {
    let bindings =
        [1000, 10000].map(|n| [true, false].map(|disabled_prefix| counted_select_open(n, disabled_prefix).0.bindings));
    assert_eq!(bindings, [[440, 441], [440, 441]]);
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn slice_select_open_reads() {
    for n in [1000, 10000] {
        for (case, disabled_prefix) in [("disabled prefix", true), ("far selection", false)] {
            let (sample, (availability, values)) = counted_select_open(n, disabled_prefix);
            println!(
                "SLICE-MEASURE select open {case} n={n}: availability_reads {availability} value_reads {values} bindings {}",
                sample.bindings
            );
        }
    }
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
                        let some = option_source(n);
                        let none = option_source(0);
                        vec![
                            cx.value("Pick"),
                            cx.content_indexed(move || if shown.get() { some() } else { none() }, |_| Vec::new())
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

fn command_filter(n: usize) -> Sample {
    let search = Signal::new(String::new());
    let sections = Arc::new(vec![shadcn::CommandSection::group(
        Some("Commands"),
        (0..n).map(|i| shadcn::CommandItem::new(format!("Command {i}"))),
    )]);
    let mut scene = Scenario::measuring(
        move || {
            shadcn::command()
                .search(search)
                .child(shadcn::command_input("Search"))
                .child(shadcn::command_list(Arc::clone(&sections), |item, row| {
                    row.child(text(item.value.clone()))
                }))
                .into_element()
        },
        800,
        600,
        1.0,
    )
    .expect("command");
    scene.settle().expect("settled");
    measure(&mut scene, || search.set("Command 1".to_owned()))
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
    for n in [10, 1000, 10000] {
        let (_, open, close) = select_open_close(n, None);
        print(&format!("select open n={n}"), open);
        print(&format!("select close n={n}"), close);
    }
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn slice_select_first_open_allocations() {
    let measured = [(1000, 2029), (10000, 2027)].map(|(n, limit)| {
        let open = Signal::new(false);
        let mut scene = Scenario::measuring(move || select_page(n, open, Some(0)), 800, 600, 1.0).expect("select");
        scene.settle().expect("closed");
        assert!(scene.open_layers().is_empty());
        let first = measure(&mut scene, || open.set(true));
        assert!(!scene.open_layers().is_empty());
        print(&format!("select first-open budget n={n}"), first);
        (first, limit)
    });
    for (first, limit) in measured {
        assert_eq!((first.setups, first.unmounts), (0, 0));
        assert!(first.bindings <= 9);
        if !cfg!(debug_assertions) {
            assert!(
                (1..=limit).contains(&first.frame_alloc),
                "{first:?}, allocation limit {limit}"
            );
        }
    }
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn slice_item_aligned_select_open_close() {
    let mut first_open_cost = None;
    for (n, deep) in [(1000, 900), (10000, 9000)] {
        for row in [0, deep] {
            let (first, open, close) = select_open_close(n, Some(row));
            print(&format!("select aligned first open n={n} row={row}"), first);
            print(&format!("select aligned open n={n} row={row}"), open);
            print(&format!("select aligned close n={n} row={row}"), close);
            let cost = (first.bindings, first.setups);
            assert_eq!(
                cost,
                *first_open_cost.get_or_insert(cost),
                "first open n={n}, row={row}"
            );
            assert_eq!((open.bindings, close.bindings), (3, 3), "n={n}, row={row}");
            assert_eq!((open.setups, open.unmounts), (0, 0), "n={n}, row={row}");
        }
    }
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn slice_options_mount() {
    for n in [10, 1000, 10000] {
        print(&format!("options mount n={n}"), options_mount(n));
    }
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn slice_command_filter() {
    for n in [1000, 10000] {
        print(&format!("command filter n={n}"), command_filter(n));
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
        .walk()
        .find(|node| node.name == Some("select-anchor"))
        .expect("pinned anchor is built");
    assert_eq!(text.bounds(gui::inspect::OUTSIDE).height, 48.0);
    assert!(
        list.is_measured(ANCHOR),
        "the built anchor is 48 px, but the extent uses {} px",
        list.offset_of(ANCHOR + 1) - list.offset_of(ANCHOR)
    );
}

#[test]
fn select_window_can_close_with_its_highlight_scrolled_out() {
    use gui::component::once;
    use gui::events::NamedKey;
    use gui::list::{ListState, virtual_each_in};
    use primitives::listbox::Bound;
    use primitives::select::{POPPER, Select};

    const LAST: u64 = 999;
    let open = Signal::new(true);
    let chosen = Signal::new(None::<u64>);
    let list = ListState::new(24.0);
    let mut scene = Scenario::measuring(
        move || {
            once::component(move || {
                let select = Select::new(Bound::new(chosen), Bound::new(open), Direction::Ltr);
                let options: Rc<dyn Options<u64>> = Rc::new(options_fn(
                    1_000,
                    |_| Availability::Enabled,
                    |index| format!("Option {index}").into(),
                    |index| u64::try_from(index).ok(),
                ));
                select.set_options(list, Rc::new(move || Rc::clone(&options)), false, 24.0);
                let window = virtual_each_in(
                    &list,
                    select,
                    std::convert::identity,
                    move |row| select.option(div().height(24.0), row, row.index_untracked()),
                    move |viewport| select.viewport(viewport),
                )
                .width(180.0)
                .height(160.0)
                .role(gui::Role::GenericContainer);
                select.trigger_bound(
                    div()
                        .width(180.0)
                        .height(24.0)
                        .child(select.content_bound(window, || POPPER.positioning())),
                )
            })
            .into_element()
        },
        400,
        300,
        1.0,
    )
    .expect("select window");
    scene.settle().expect("open");
    scene.press(NamedKey::End, Default::default());
    scene.settle().expect("last option revealed");
    assert!(list.window().contains(&LAST));

    scene.act("scroll away from the last option", || list.scroll_to_row(0));
    scene.settle().expect("highlight pinned");
    assert!(!list.window().contains(&LAST));
    assert_eq!(list.pinned(), [LAST]);

    scene.act("close", || open.set(false));
    scene.settle().expect("closed with a pinned highlight");
    assert!(scene.open_layers().is_empty());
    assert_eq!(chosen.get_untracked(), None);

    scene.act("reopen", || open.set(true));
    scene.settle().expect("reopened at the first option");
    assert!(list.window().contains(&0));
    assert!(list.pinned().is_empty());
    scene.press(NamedKey::Enter, Default::default());
    scene.settle().expect("picked the first option");
    assert_eq!(chosen.get_untracked(), Some(0));
}
