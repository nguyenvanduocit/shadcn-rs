use std::cell::Cell;
use std::rc::Rc;

use accesskit_consumer::{NodeRef as AccessNode, Tree as AccessTree, TreeChangeHandler};

use crate::app::{Scenario, ScenarioError};
use crate::component::{each, show};
use crate::element::{Positioning, deferred, deferred_at, div};
use crate::list::{ListState, virtual_each};
use crate::reactive::Signal;
use crate::styled::Styled;
use crate::{Color, column, stack};

const SIZE: (u32, u32) = (200, 200);
const SIBLINGS: [u32; 4] = [4, 64, 1024, 4096];

#[derive(Debug)]
struct Sample {
    placed: u64,
    alloc: u64,
    publication_alloc: u64,
    setups: u64,
    unmounts: u64,
    bindings: u64,
    hit_visits: u64,
    walk_visits: u64,
    offset_writes: u64,
    rebases: u64,
    access_sent: usize,
}

fn measure(s: &mut Scenario, edit: impl FnOnce(&mut Scenario)) -> Result<Sample, ScenarioError> {
    s.settle()?;
    let walk_before = super::super::super::frame::walk_visits();
    let component_before = crate::component::stats();
    let offsets_before = crate::scroll::offset_writes();
    let rebases_before = crate::list::virtual_list::REBASES.get();
    edit(s);
    let ((report, publication_alloc), alloc) =
        crate::heap::allocations(|| super::super::super::write::publication_allocations(|| s.frame("edited")));
    let report = report?;
    let component_after = crate::component::stats();
    let walk_visits = super::super::super::frame::walk_visits().saturating_sub(walk_before);
    let before = crate::clip::candidates();
    s.hover(8.0, 8.0);
    let hit_visits = crate::clip::candidates().saturating_sub(before);
    Ok(Sample {
        placed: report.visits.placed,
        alloc,
        publication_alloc,
        setups: component_after.setups.saturating_sub(component_before.setups),
        unmounts: component_after.unmounts.saturating_sub(component_before.unmounts),
        bindings: report.bindings,
        hit_visits,
        walk_visits,
        offset_writes: crate::scroll::offset_writes().saturating_sub(offsets_before),
        rebases: crate::list::virtual_list::REBASES.get().saturating_sub(rebases_before),
        access_sent: 0,
    })
}

#[derive(Default)]
struct Removed(usize);

impl TreeChangeHandler for Removed {
    fn node_added(&mut self, _: &AccessNode<'_>) {}
    fn node_updated(&mut self, _: &AccessNode<'_>, _: &AccessNode<'_>) {}
    fn focus_moved(&mut self, _: Option<&AccessNode<'_>>, _: Option<&AccessNode<'_>>) {}
    fn node_removed(&mut self, _: &AccessNode<'_>) {
        self.0 = self.0.saturating_add(1);
    }
}

fn measure_list(s: &mut Scenario, edit: impl FnOnce(&mut Scenario)) -> Result<Sample, ScenarioError> {
    s.settle()?;
    let mut access = AccessTree::new(s.pipeline_mut().access_update(1.0, "list measure"), true);
    let mut sample = measure(s, edit)?;
    let delta = s.pipeline_mut().access_update(1.0, "list measure");
    let sent = delta.nodes.len();
    let mut removed = Removed::default();
    access.update_and_process_changes(delta, &mut removed);
    sample.access_sent = sent.saturating_add(removed.0);
    Ok(sample)
}

fn preceding_edit(n: u32, relocate: bool) -> Result<Sample, ScenarioError> {
    let changed = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            stack(|c| {
                if relocate {
                    c.matching(deferred_at(
                        move || {
                            if changed.get() {
                                Positioning::Fill
                            } else {
                                Positioning::InFlow
                            }
                        },
                        div().size(2.0),
                    ));
                } else {
                    c.matching(show(move || changed.get(), || div().size(2.0)));
                }
                for _ in 0..n {
                    c.matching(div().size(16.0));
                }
            })
            .size(64.0)
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    measure(&mut s, |s| s.act("change first child", || changed.set(true)))
}

fn append(n: u32) -> Result<Sample, ScenarioError> {
    let len = Signal::new(n);
    let mut s = Scenario::measuring(
        move || {
            div().child(each(
                move || (0..len.get()).collect::<Vec<_>>(),
                |i| *i,
                |_| div().height(1.0),
            ))
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    measure(&mut s, |s| s.act("append one row", || len.set(n.saturating_add(1))))
}

struct WindowShift {
    sample: Sample,
    page_placements: u64,
    layer_placements: u64,
}

fn window_shift(probe_placements: bool) -> Result<WindowShift, ScenarioError> {
    list_shift(5, true, probe_placements)
}

fn list_shift(rows: u32, down: bool, probe_placements: bool) -> Result<WindowShift, ScenarioError> {
    let list = ListState::new(24.0);
    let height = rows.saturating_sub(2).saturating_mul(24);
    let page_placements = Rc::new(Cell::new(0_u64));
    let layer_placements = Rc::new(Cell::new(0_u64));
    let page_count = Rc::clone(&page_placements);
    let layer_count = Rc::clone(&layer_placements);
    let mut s = Scenario::measuring(
        move || {
            let watch = |node: crate::Div, counter: &Rc<Cell<u64>>| {
                if !probe_placements {
                    return node;
                }
                let counter = Rc::clone(counter);
                node.on_measured(move |_| counter.set(counter.get().saturating_add(1)))
            };
            let h = crate::convert::u32_to_f32(height);
            let rows = virtual_each(
                &list,
                || 1_000_000,
                |i| i,
                |_| div().height(24.0).named("window row").aria_hidden(true),
            );
            if !probe_placements {
                return rows.height(h);
            }
            column(|c| {
                c.fixed(h, rows);
                c.hug(watch(div().height(24.0).named("page after list"), &page_count));
                c.hug(deferred(
                    Positioning::At { x: 160.0, y: 160.0 },
                    watch(div().size(16.0).named("layer after list"), &layer_count),
                ));
            })
        },
        SIZE.0,
        if probe_placements {
            SIZE.1.max(height.saturating_add(64))
        } else {
            height
        },
        1.0,
    )?;
    s.settle()?;
    s.act("warm an interior window", || {
        // Prefetch keeps the old window while its inner margin covers the
        // viewport. Disable the margin to exercise a single boundary row.
        list.set_prefetch(0.0);
        list.hide_scrollbar(true);
        list.scroll_to_row(513);
    });
    s.settle()?;
    s.act("warm the old reach", || {
        list.scroll()
            .expect("list handle")
            .set_reach((0.0, if down { -24.0 } else { 24.0 }));
        list.set_prefetch(0.001);
    });
    s.settle()?;
    let before = s.read(|| list.window());
    let row_boxes = |s: &Scenario| {
        s.last()
            .walk()
            .filter(|node| node.name == Some("window row"))
            .map(|node| {
                let outside = crate::inspect::OUTSIDE;
                (node.id, (node.bounds(outside), node.space(outside)))
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    let old = row_boxes(&s);
    let sample = measure_list(&mut s, |s| {
        page_placements.set(0);
        layer_placements.set(0);
        // Keep V at row 513 while the compositor's requested reach
        // shifts the window by one row.
        s.act("request the opposite reach", || {
            list.scroll()
                .expect("list handle")
                .set_reach((0.0, if down { 24.0 } else { -24.0 }));
            list.set_prefetch(0.0);
        });
    })?;
    let after = s.read(|| list.window());
    let shifted = |i: u64| if down { i.saturating_add(1) } else { i.saturating_sub(1) };
    assert_eq!(
        before.end.saturating_sub(before.start),
        u64::from(rows),
        "wanted {rows} rows in {before:?} -> {after:?}, viewport {}",
        s.read(|| list.viewport_height())
    );
    assert_eq!(
        after,
        shifted(before.start)..shifted(before.end),
        "one row crossed either edge"
    );
    let new = row_boxes(&s);
    if !probe_placements {
        let frame = s.last();
        let mut entering = new.keys().filter(|id| !old.contains_key(*id));
        let id = entering.next().expect("one entering row");
        assert!(entering.next().is_none());
        let wrapper = frame
            .up(frame.index_of(*id).expect("entering user's root"))
            .expect("keyed row wrapper");
        let entering_nodes = u64::try_from(frame.subtree(wrapper).count()).expect("entering subtree size");
        assert_eq!(
            sample.placed,
            entering_nodes.saturating_add(2),
            "entering subtree and two containers"
        );
    }
    let kept = new.iter().filter_map(|(id, b)| old.get(id).map(|a| (a, b)));
    let different_bounds = kept.clone().filter(|(a, b)| a.0 != b.0).count();
    let different_space = kept.clone().filter(|(a, b)| a.1 != b.1).count();
    assert_eq!((different_bounds, different_space), (0, 0), "retained rows moved");
    eprintln!(
        "window shift {before:?} -> {after:?}: {} retained rows, {different_bounds} new window boxes, {different_space} new paint-space boxes",
        kept.count(),
    );
    Ok(WindowShift {
        sample,
        page_placements: page_placements.get(),
        layer_placements: layer_placements.get(),
    })
}

fn wheel_in_window(delta: f32) -> Result<Sample, ScenarioError> {
    let list = ListState::new(24.0);
    let mut s = Scenario::measuring(
        move || virtual_each(&list, || 1_000_000, |i| i, |_| div().height(24.0)).size(96.0),
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    s.settle()?;
    s.act("warm interior", || {
        list.hide_scrollbar(true);
        list.scroll_to_row(513);
    });
    s.settle()?;
    s.hover(8.0, 8.0);
    let before = s.read(|| list.window());
    let sample = measure_list(&mut s, |s| assert!(s.wheel(delta)))?;
    assert_eq!(s.read(|| list.window()), before);
    Ok(sample)
}

fn rebase_frame(rows: u32) -> Result<Sample, ScenarioError> {
    let list = ListState::new(24.0);
    let height = rows.saturating_sub(1).saturating_mul(24);
    let mut s = Scenario::measuring(
        move || {
            virtual_each(&list, || 1_000_000, |i| i, |_| div().height(24.0).aria_hidden(true))
                .height(crate::convert::u32_to_f32(height))
        },
        SIZE.0,
        height,
        1.0,
    )?;
    s.settle()?;
    s.act("warm an interior window", || {
        list.hide_scrollbar(true);
        list.set_prefetch(0.0);
        list.scroll_to_row(513);
    });
    s.settle()?;
    let measured = measure_list(&mut s, |s| {
        s.act("jump to a new coordinate band", || list.scroll_to_row(500_000));
    })?;
    let window = s.read(|| list.window());
    assert_eq!(window.start, 500_000);
    assert_eq!(window.end.saturating_sub(window.start), u64::from(rows));
    assert_eq!(measured.rebases, 1);
    Ok(measured)
}

#[test]
fn frame_slot_before() -> Result<(), ScenarioError> {
    for n in SIBLINGS {
        for (case, sample) in [
            ("insert", preceding_edit(n, false)?),
            ("lift", preceding_edit(n, true)?),
            ("append", append(n)?),
        ] {
            eprintln!(
                "{case} n={n}: placed {} alloc {} publication_alloc {} hit_visits {}",
                sample.placed, sample.alloc, sample.publication_alloc, sample.hit_visits,
            );
        }
    }
    let window = window_shift(false)?.sample;
    eprintln!(
        "window shift: placed {} alloc {} publication_alloc {} hit_visits {}",
        window.placed, window.alloc, window.publication_alloc, window.hit_visits,
    );
    Ok(())
}

#[test]
fn frame_slot_measure() -> Result<(), ScenarioError> {
    fn report(case: &str, sample: &Sample, insert: bool) {
        let insert_visits = if insert {
            format!(" insert_walk_visits {}", sample.walk_visits)
        } else {
            String::new()
        };
        println!(
            "FRAME-MEASURE {case}: setups {} unmounts {} bindings {} placed {} hit_visits {} walk_visits {} alloc {} frame_alloc {} offset_writes {} access_sent {} rebases {}{insert_visits}",
            sample.setups,
            sample.unmounts,
            sample.bindings,
            sample.placed,
            sample.hit_visits,
            sample.walk_visits,
            sample.publication_alloc,
            sample.alloc,
            sample.offset_writes,
            sample.access_sent,
            sample.rebases,
        );
    }

    let cold = crate::app::cold_check_asked();
    let mut inserts = Vec::new();
    for (n, plain_alloc, cold_alloc, before_hit) in [
        (64, 97, 1_060, 74),
        (1024, 102, 9_918, 1_099),
        (4096, 104, 37_653, 4_377),
    ] {
        let sample = preceding_edit(n, false)?;
        report(&format!("insert {n}"), &sample, true);
        assert_eq!(
            sample.walk_visits,
            u64::from(n) + 2,
            "one publication walk for {n} siblings"
        );
        let before_alloc = if cold { cold_alloc } else { plain_alloc };
        inserts.push((sample, before_alloc, before_hit));
    }
    let window = window_shift(false)?;
    report("interior-window-shift", &window.sample, false);
    report("shift_down", &window.sample, false);
    let wheel = wheel_in_window(0.25)?;
    report("wheel_in_window", &wheel, false);
    let visible_wheel = wheel_in_window(4.0)?;
    eprintln!("wheel_in_window_visible: {visible_wheel:?}");
    for (case, rows, down) in [
        ("shift_up", 5, false),
        ("shift_w5", 5, true),
        ("shift_w50", 50, true),
        ("shift_w500", 500, true),
        ("shift_up_w50", 50, false),
        ("shift_up_w500", 500, false),
    ] {
        let shift = list_shift(rows, down, false)?.sample;
        report(case, &shift, false);
        assert_eq!(shift.placed, window.sample.placed);
        assert_eq!((shift.offset_writes, shift.access_sent, shift.rebases), (0, 3, 0));
    }
    for rows in [5, 50, 500] {
        eprintln!("list rebase of {rows} rows: {:?}", rebase_frame(rows)?);
    }
    let locality = window_shift(true)?;
    let mut steady = Scenario::measuring(|| div().size(16.0), SIZE.0, SIZE.1, 1.0)?;
    let steady_sample = measure(&mut steady, |_| {})?;
    report("steady", &steady_sample, false);

    assert_eq!(steady_sample.placed, 0);
    assert_eq!(steady_sample.publication_alloc, 0);
    assert_eq!(steady_sample.walk_visits, 0);
    assert_eq!(
        (
            window.sample.offset_writes,
            window.sample.access_sent,
            window.sample.rebases
        ),
        (0, 3, 0)
    );
    assert_eq!(
        (wheel.placed, wheel.offset_writes, wheel.access_sent, wheel.rebases),
        (1, 1, 0, 0)
    );
    assert!(window.sample.hit_visits <= 21);
    assert!(window.sample.alloc <= if cold { 1_012 } else { 191 });
    assert_eq!((locality.page_placements, locality.layer_placements), (0, 0));
    let mut publications = inserts
        .iter()
        .map(|(sample, _, _)| (sample.placed, sample.publication_alloc));
    let first = publications.next();
    assert!(publications.all(|observed| Some(observed) == first));
    for (sample, before_alloc, before_hit) in inserts {
        assert!(sample.placed <= 2);
        assert!(sample.alloc <= before_alloc);
        assert!(sample.hit_visits <= before_hit);
    }
    Ok(())
}

#[test]
fn frame_slot_insert_places_only_the_insert_and_its_parent() -> Result<(), ScenarioError> {
    let small = preceding_edit(4, false)?.placed;
    for n in [64, 1024, 4096] {
        assert_eq!(preceding_edit(n, false)?.placed, small, "insert before {n} siblings");
    }
    assert!(small <= 2, "one inserted leaf and its parent: {small}");
    Ok(())
}

#[test]
fn frame_slot_window_shift_does_not_add_placements() -> Result<(), ScenarioError> {
    window_shift(false)?;
    Ok(())
}

#[test]
fn list_coords_fractional_rows_advance_in_extent_units() -> Result<(), ScenarioError> {
    let list = ListState::new(20.3);
    let mut s = Scenario::measuring(
        move || {
            virtual_each(
                &list,
                || 1_000_000,
                |i| i,
                |_| div().height(20.3).named("fractional row"),
            )
            .size(100.0)
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    s.settle()?;
    s.act("jump into the list", || list.scroll_to_row(500_000));
    s.settle()?;
    let tops: Vec<_> = s
        .last()
        .walk()
        .filter(|n| n.name == Some("fractional row"))
        .map(|n| n.space(crate::inspect::OUTSIDE).y)
        .collect();
    assert!(tops.len() >= 2);
    for pair in tops.windows(2) {
        let [a, b] = pair else { unreachable!() };
        assert_eq!(b - a, 1299.0 / 64.0);
    }
    Ok(())
}

#[test]
fn list_coords_growth_above_the_anchor_keeps_the_anchor_box_and_offset() -> Result<(), ScenarioError> {
    let grown = Signal::new(false);
    let list = ListState::new(24.0);
    let mut s = Scenario::measuring(
        move || {
            virtual_each(
                &list,
                || 1_000_000,
                |i| i,
                move |row| {
                    let key = row.key();
                    div().key(key).named("growing row").height(
                        move || {
                            if key == 511 && grown.get() { 41.3 } else { 24.0 }
                        },
                    )
                },
            )
            .size(96.0)
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    s.settle()?;
    s.act("warm anchor and prefetched rows", || list.scroll_to_row(512));
    s.settle()?;
    let anchor = |s: &mut Scenario| {
        let offset = s.read(|| list.scroll().expect("list scroller").offset());
        let frame = s.last();
        let node = frame
            .walk()
            .find(|n| n.name == Some("growing row") && n.seg.element_key() == Some(512))
            .expect("built anchor");
        (node.space(crate::inspect::OUTSIDE), offset)
    };
    let before = anchor(&mut s);
    s.act("grow a prefetched row above the anchor", || grown.set(true));
    s.settle()?;
    assert_eq!(anchor(&mut s), before);
    Ok(())
}

#[test]
fn list_coords_rebases_are_bounded_over_overlapping_windows() -> Result<(), ScenarioError> {
    const STEP: u64 = 40;
    const START: u64 = 495_000;
    const TURN: u64 = START + 4_000;
    let list = ListState::new(32.0);
    let build = move || {
        virtual_each(
            &list,
            || 1_000_000,
            |i| i,
            |row| div().key(row.key()).height(32.0).named("bounded row"),
        )
    };
    let mut s = Scenario::measuring(build, 96, 1_600, 1.0)?;
    let screen_top = |s: &Scenario, key| {
        s.last()
            .walk()
            .find(|n| n.name == Some("bounded row") && n.seg.element_key() == Some(key))
            .expect("built row")
            .bounds(crate::inspect::OUTSIDE)
            .y
    };
    let jump = |s: &mut Scenario, row| {
        s.act("scroll across overlapping windows", || list.scroll_to_row(row));
        s.settle()
    };
    s.settle()?;
    jump(&mut s, START)?;
    let before = crate::list::virtual_list::REBASES.get();
    let bounds = |s: &Scenario| {
        let mut tops = s
            .last()
            .walk()
            .filter(|n| n.name == Some("bounded row"))
            .map(|n| n.space(crate::inspect::OUTSIDE).y);
        let first = tops.next().expect("built window");
        let last = tops.next_back().unwrap_or(first);
        assert!(first >= 0.0 && last + 32.0 <= 131_072.0, "{first}..{last}");
    };
    let mut row = START;
    while row < TURN {
        row = row.saturating_add(STEP);
        jump(&mut s, row)?;
        bounds(&s);
    }
    let continued = screen_top(&s, row);
    jump(&mut s, 900_000)?;
    jump(&mut s, row)?;
    assert_eq!(screen_top(&s, row), continued, "a fresh band shows the same position");
    while row > START {
        row = row.saturating_sub(STEP);
        jump(&mut s, row)?;
        bounds(&s);
    }
    let travel = TURN.saturating_sub(START).saturating_mul(64);
    let rebases = crate::list::virtual_list::REBASES
        .get()
        .saturating_sub(before)
        .saturating_sub(2);
    assert!(
        rebases > 0 && rebases <= travel.div_ceil(32_768).saturating_add(1),
        "{rebases} rebases"
    );
    jump(&mut s, 0)?;
    assert_eq!(screen_top(&s, 0), 0.0);
    bounds(&s);
    Ok(())
}

#[test]
fn list_coords_first_upward_impulse_keeps_built_rows_under_the_pointer() -> Result<(), ScenarioError> {
    let list = ListState::new(24.0);
    let clicked = Signal::new(None);
    let mut s = Scenario::measuring(
        move || {
            virtual_each(
                &list,
                || 1_000_000,
                |i| i,
                move |row| {
                    let key = row.key();
                    div()
                        .height(24.0)
                        .key(key)
                        .named("hit row")
                        .on_click(move |_| clicked.set(Some(key)))
                },
            )
        },
        96,
        96,
        1.0,
    )?;
    s.settle()?;
    s.act("interior", || list.scroll_to_row(500_000));
    s.settle()?;
    let hits: std::collections::HashMap<_, _> = s
        .last()
        .walk()
        .filter(|n| n.name == Some("hit row"))
        .filter_map(|n| Some((crate::compositor::NodeKey::of(n.id), n.seg.element_key()?)))
        .collect();
    let hit_row = |s: &Scenario| {
        let hit = crate::clip::hit_in(&s.presented(), (8.0, 8.0), |target| hits.contains_key(&target.key))?;
        hits.get(&hit.key).copied()
    };
    assert!(hit_row(&s).is_some(), "a row is visible before the impulse");
    let before = s.read(|| list.view_top());
    let committed = s.presented().scroll[0].offset.1;
    assert!(s.compositor_wheel((8.0, 8.0), (0.0, -500.0), 1.0));
    let shown = hit_row(&s).expect("the compositor held at the first built row");
    let frame = s.last();
    let ui = crate::interact::InputState::showing(frame, s.presented());
    let ui_key = ui
        .hit_shown(frame, 8.0, 8.0)
        .and_then(|i| frame.node(i))
        .and_then(|n| n.seg.element_key());
    assert_eq!(ui_key, Some(shown), "UI and compositor hit the same built row");
    let drawn = before + f64::from(s.presented().scroll[0].offset.1 - committed);
    assert!(drawn > before - 500.0);
    s.send(crate::window::Input::MouseDown { x: 8.0, y: 8.0 });
    s.send(crate::window::Input::MouseUp { x: 8.0, y: 8.0 });
    assert_eq!(
        s.read(|| clicked.get()),
        None,
        "the press stops the impulse without activating a row"
    );
    s.settle()?;
    assert_eq!(s.read(|| list.view_top()), drawn);
    assert_eq!(hit_row(&s), Some(shown), "the painted row kept its identity");
    s.click(8.0, 8.0);
    assert_eq!(s.read(|| clicked.get()), Some(shown));
    Ok(())
}

fn band_floor_impulses(delta: f32, count: u32, settle_each: bool) -> Result<(), ScenarioError> {
    let list = ListState::new(24.0);
    let mut s = Scenario::measuring(
        move || virtual_each(&list, || 1_000_000, |i| i, |_| div().height(24.0)),
        200,
        200,
        1.0,
    )?;
    s.settle()?;
    s.act("jump to a distant band", || list.scroll_to_row(500_000));
    s.settle()?;
    let before = s.read(|| list.view_top());
    s.hover(8.0, 8.0);
    for step in 1..=count {
        assert!(s.wheel(delta));
        if settle_each || step == count {
            s.settle()?;
            let expected = before + f64::from(delta) * f64::from(step);
            assert_eq!(s.read(|| list.view_top()), expected, "step {step}");
        }
    }
    Ok(())
}

#[test]
fn list_coords_band_floor_large_impulse() -> Result<(), ScenarioError> {
    band_floor_impulses(-40_000.0, 1, false)
}

#[test]
fn list_coords_band_floor_burst_before_commit() -> Result<(), ScenarioError> {
    band_floor_impulses(-250.0, 132, false)
}

#[test]
fn list_coords_band_floor_repeated_steps() -> Result<(), ScenarioError> {
    band_floor_impulses(-600.0, 70, true)
}

#[test]
fn frame_slot_window_shift_does_not_place_the_following_page_or_layer() -> Result<(), ScenarioError> {
    let shift = window_shift(true)?;
    assert_eq!((shift.page_placements, shift.layer_placements), (0, 0));
    Ok(())
}

#[test]
fn frame_slot_closing_an_earlier_layer_does_not_place_the_retained_layer() -> Result<(), ScenarioError> {
    let first_open = Signal::new(true);
    let placements = Rc::new(Cell::new(0_usize));
    let measured = Rc::clone(&placements);
    let mut s = Scenario::measuring(
        move || {
            let measured = Rc::clone(&measured);
            div()
                .child(deferred(
                    Positioning::Fill,
                    div().display(move || {
                        if first_open.get() {
                            crate::style::Display::Flex
                        } else {
                            crate::style::Display::None
                        }
                    }),
                ))
                .child(deferred(
                    Positioning::Fill,
                    div().named("retained layer").on_measured(move |_| {
                        measured.set(measured.get().saturating_add(1));
                    }),
                ))
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    s.check_cold(true);
    s.settle()?;
    let retained = s
        .last()
        .walk()
        .find(|node| node.name == Some("retained layer"))
        .expect("retained layer")
        .id;
    placements.set(0);
    s.act("close the earlier layer", || first_open.set(false));
    s.frame("close the earlier layer")?;
    assert_eq!(s.last().layers.len(), 1);
    assert!(s.last().index_of(retained).is_some());
    assert_eq!(placements.get(), 0, "the retained layer's geometry did not change");
    Ok(())
}

#[test]
fn frame_slot_disposed_hit_address_never_names_the_replacement() -> Result<(), ScenarioError> {
    let replaced = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            div().child(each(
                move || vec![u64::from(replaced.get())],
                |i| *i,
                |row| div().key(row.key()).size(16.0).background(Color::BLACK),
            ))
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    s.settle()?;
    let presented = s.presented();
    let hit = crate::interact::hit(s.last(), 8.0, 8.0).expect("live target under the pointer");
    let address = s.last().address(hit).expect("published hit address");
    let old = s.last().node(hit).expect("live hit target").id;
    s.act("replace the hit node", || replaced.set(true));
    s.frame("replacement")?;
    let replacement = crate::interact::hit(s.last(), 8.0, 8.0).expect("replacement under the pointer");
    assert_ne!(s.last().node(replacement).expect("replacement hit target").id, old);
    assert!(
        s.last().at_address(address).is_none(),
        "retired hit address still resolves"
    );
    assert_eq!(
        crate::interact::hit_presented(s.last(), Some(&presented), 8.0, 8.0),
        None
    );
    Ok(())
}

#[test]
fn frame_slot_a_retained_hit_cannot_reach_a_reshown_node() -> Result<(), ScenarioError> {
    let visible = Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            div().child(div().named("hideable target").size(16.0).display(move || {
                if visible.get() {
                    crate::style::Display::Flex
                } else {
                    crate::style::Display::None
                }
            }))
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    s.settle()?;
    let shown = s.presented();
    let id = s
        .last()
        .walk()
        .find(|n| n.name == Some("hideable target"))
        .expect("initial node")
        .id;
    s.act("hide", || visible.set(false));
    s.frame("hidden")?;
    s.act("show the retained node", || visible.set(true));
    s.frame("shown")?;
    assert!(s.last().index_of(id).is_some(), "the layout node retained its identity");
    let current = crate::interact::hit(s.last(), 8.0, 8.0).expect("the shown node can take pointer input");
    assert_eq!(s.last().node(current).map(|n| n.id), Some(id));
    assert_eq!(crate::interact::hit_presented(s.last(), Some(&shown), 8.0, 8.0), None);
    Ok(())
}

#[test]
fn frame_slot_hook_edits_stay_in_the_same_incremental_log() -> Result<(), ScenarioError> {
    use super::super::super::changes::{ReadAt, Since, SlotChange};

    let (first, second) = (Signal::new(false), Signal::new(false));
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(show(
                    move || first.get(),
                    move || {
                        crate::component::after_layout(move || second.set(true));
                        div().named("first insert").size(12.0).background(Color::BLACK)
                    },
                ))
                .child(show(
                    move || second.get(),
                    || div().named("hook insert").size(12.0).background(Color::BLACK),
                ))
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    s.settle()?;
    let mut cursor = ReadAt::default();
    let _ = s.last().slot_changes.since(&mut cursor);
    s.act("mount the child with a post-layout hook", || first.set(true));
    s.frame("both inserts")?;
    let shown: Vec<_> = s.last().walk().filter_map(|node| node.name).collect();
    assert_eq!(shown, ["first insert", "hook insert"]);
    let Since::Logged(log) = s.last().slot_changes.since(&mut cursor) else {
        panic!("the log must carry both inserts across the hook");
    };
    let inserted: Vec<_> = log
        .iter()
        .filter_map(|change| match change {
            SlotChange::Inserted(slot) => s.last().at_address(*slot).and_then(|i| s.last().node(i)?.name),
            _ => None,
        })
        .collect();
    assert_eq!(inserted, ["first insert", "hook insert"]);
    Ok(())
}

#[test]
fn frame_slot_tab_visits_each_entry_at_most_once() -> Result<(), ScenarioError> {
    let first = crate::FocusHandle::new();
    let second = crate::FocusHandle::new();
    let mut scenario = Scenario::measuring(
        move || {
            div()
                .child(div().track_focus(first).size(16.0))
                .child(deferred(Positioning::Fill, div().track_focus(second).size(16.0)))
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    scenario.settle()?;
    scenario.act("focus the first stop", || first.focus());
    scenario.settle()?;
    let entries = u64::try_from(scenario.last().len()).expect("fixture length");
    let before = super::super::super::frame::walk_visits();
    scenario.press(crate::NamedKey::Tab, crate::Modifiers::default());
    let visited = super::super::super::frame::walk_visits().saturating_sub(before);
    assert!(
        visited <= entries,
        "Tab visited {visited} entries in a frame with {entries} nodes"
    );
    assert!(scenario.read(|| second.is_focused()));
    Ok(())
}

#[test]
fn frame_slot_reorder_changes_paint_and_hit_order_without_placing_the_boxes() -> Result<(), ScenarioError> {
    let order = Signal::new(vec![1_u64, 2, 3, 4]);
    let placements = Rc::new(Cell::new(0_usize));
    let measured = Rc::clone(&placements);
    let mut s = Scenario::measuring(
        move || {
            stack(|c| {
                c.each(move || order.get(), |key| *key, {
                    let measured = Rc::clone(&measured);
                    move |c, row| {
                        let key = row.key();
                        let measured = Rc::clone(&measured);
                        c.matching(
                            div()
                                .key(key)
                                .named("overlapping row")
                                .size(16.0)
                                .background(if key.is_multiple_of(2) {
                                    Color::WHITE
                                } else {
                                    Color::BLACK
                                })
                                .on_measured(move |_| measured.set(measured.get().saturating_add(1))),
                        );
                    }
                });
            })
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    s.check_cold(true);
    s.settle()?;
    let expected = [4, 2, 1, 3];
    placements.set(0);
    s.act("reorder overlapping rows", || order.set(expected.to_vec()));
    s.frame("keyed reorder")?;
    let frame = s.last();
    let painted = frame
        .walk()
        .filter(|n| n.name == Some("overlapping row"))
        .filter_map(|n| n.seg.element_key());
    assert!(painted.eq(expected));
    let shown = s.presented();
    let hit = crate::interact::hit_presented(frame, Some(&shown), 8.0, 8.0).and_then(|i| frame.node(i));
    assert_eq!(hit.and_then(|n| n.seg.element_key()), Some(3));
    assert_eq!(placements.get(), 0, "changing only order does not move the boxes");
    Ok(())
}

/// An edit stream with nested in-flow and layer parents, checked after
/// every edit against the declared order and the window's cold scene.
pub(super) fn slot_edits(seed: u64, steps: usize) {
    let mut rng = crate::testing::Rng::new(seed ^ 0x4652_414d_4553_4c4f);
    let mut branches = [vec![20_u64, 21], vec![22, 23], vec![24, 25]];
    let model = Signal::new(branches.clone());
    let mut hidden = None;
    let hidden_row = Signal::new(hidden);
    let lower_layers = Signal::new(true);
    let mut next = 26_u64;
    let mut s = Scenario::measuring(
        move || {
            let branch = |index: usize| {
                let rows = each(
                    move || model.with(|branches| branches.get(index).cloned().unwrap_or_default()),
                    |key| *key,
                    move |row| {
                        let key = row.key();
                        div()
                            .named("generated row")
                            .key(key)
                            .size(12.0)
                            .display(move || {
                                if hidden_row.get() == Some(key) {
                                    crate::style::Display::None
                                } else {
                                    crate::style::Display::Flex
                                }
                            })
                            .child(div().named("generated descendant").size(2.0))
                            .background(if key.is_multiple_of(2) {
                                Color::BLACK
                            } else {
                                Color::WHITE
                            })
                    },
                );
                (0..=index).fold(div().child(rows), |child, _| div().child(child))
            };
            let lower = |key| {
                deferred(
                    Positioning::Fill,
                    div().key(key).display(move || {
                        if lower_layers.get() {
                            crate::style::Display::Flex
                        } else {
                            crate::style::Display::None
                        }
                    }),
                )
            };
            div()
                .child(branch(0))
                .child(lower(10_u64))
                .child(lower(11_u64))
                .child(deferred(
                    Positioning::Fill,
                    div()
                        .key(12_u64)
                        .layer(move || crate::Layer::new().modal(lower_layers.get())),
                ))
                .child(deferred(
                    Positioning::At { x: 25.0, y: 0.0 },
                    branch(1)
                        .key(1)
                        .named("generated retained layer")
                        .role(crate::Role::Group),
                ))
                .child(deferred(
                    Positioning::At { x: 50.0, y: 0.0 },
                    branch(2)
                        .key(2)
                        .layer(move || crate::Layer::new().modal(!lower_layers.get())),
                ))
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )
    .expect("generated frame scenario");
    s.check_cold(true);
    s.settle().expect("initial generated frame");
    let retained = s
        .last()
        .walk()
        .find(|node| node.name == Some("generated retained layer"))
        .expect("retained layer")
        .id;
    let retained = crate::access::id_of(retained);
    let mut accessible = None;
    let mut check_access = |s: &mut Scenario| {
        let update = s.pipeline_mut().access_update(1.0, "generated frame");
        if let Some((_, node)) = update.nodes.into_iter().find(|(id, _)| *id == retained) {
            accessible = Some(node.is_hidden());
        }
        let cold = s.pipeline_mut().access_tree(1.0, "generated frame");
        let cold_node = cold
            .nodes
            .iter()
            .find(|(id, _)| *id == retained)
            .expect("retained layer in the cold tree");
        assert_eq!(
            accessible,
            Some(cold_node.1.is_hidden()),
            "seed {seed}: retained layer exposure"
        );
    };
    check_access(&mut s);
    let row = |s: &Scenario| {
        let frame = s.last();
        frame
            .walk()
            .find(|node| node.name == Some("generated row") && node.seg.element_key() == Some(20))
            .and_then(|n| Some((n.id, frame.address(frame.index_of(n.id)?)?)))
    };
    let (old_id, old_slot) = row(&s).expect("initial row");
    s.act("hide generated subtree", || hidden_row.set(Some(20)));
    s.frame("hide generated subtree").expect("hidden subtree");
    assert!(s.last().at_address(old_slot).is_none(), "hidden slot is retired");
    s.act("reshow generated subtree", || hidden_row.set(None));
    s.frame("reshow generated subtree").expect("reshown subtree");
    let (new_id, new_slot) = row(&s).expect("reshown row");
    assert_eq!(old_id, new_id, "visibility preserves the retained row");
    assert_ne!(old_slot, new_slot, "visibility changes the published slot generation");
    check_access(&mut s);
    for step in 0..steps {
        if step.is_multiple_of(7) {
            s.act("move the modal at the same ordinal", || {
                lower_layers.set(!lower_layers.get_untracked())
            });
            s.frame("generated layer edit").expect("generated layer edit");
            check_access(&mut s);
            continue;
        }
        let source = rng.index(branches.len());
        let dest = rng.index(branches.len());
        let from = branches.get_mut(source).expect("generated source branch");
        let mut retained_move = None;
        match rng.below(5) {
            0 if !from.is_empty() => {
                let at = rng.index(from.len());
                from.remove(at);
            }
            1 if !from.is_empty() => {
                let at = rng.index(from.len());
                let key = from.remove(at);
                let to = branches.get_mut(dest).expect("generated destination branch");
                let at = rng.index(to.len().saturating_add(1));
                to.insert(at, key);
            }
            2 if from.len() > 1 => {
                let key = from.remove(0);
                from.push(key);
                if hidden != Some(key) {
                    retained_move = Some(key);
                }
            }
            3 => {
                hidden = match (hidden, from.first()) {
                    (Some(_), _) => None,
                    (None, key) => key.copied(),
                };
            }
            _ => {
                let to = branches.get_mut(dest).expect("generated destination branch");
                let at = rng.index(to.len().saturating_add(1));
                to.insert(at, next);
                next = next.saturating_add(1);
            }
        }
        let subtree_ids = |s: &Scenario, key| {
            let frame = s.last();
            let root = frame
                .walk()
                .find(|n| n.name == Some("generated row") && n.seg.element_key() == Some(key))
                .and_then(|n| frame.index_of(n.id))
                .expect("visible moved subtree");
            frame
                .subtree(root)
                .map(|(i, n)| (n.id, frame.address(i)))
                .collect::<Vec<_>>()
        };
        let before_move = retained_move.map(|key| subtree_ids(&s, key));
        s.act("edit generated frame", || {
            model.set(branches.clone());
            hidden_row.set(hidden);
        });
        s.frame("generated frame").expect("generated edit frame");
        if let Some(key) = retained_move {
            assert_eq!(
                before_move,
                Some(subtree_ids(&s, key)),
                "seed {seed}, step {step}: retained subtree"
            );
        }
        check_access(&mut s);
        let actual = s
            .last()
            .walk()
            .filter(|node| node.name == Some("generated row"))
            .map(|node| node.seg.element_key());
        let declared = branches
            .iter()
            .flatten()
            .copied()
            .filter(|key| Some(*key) != hidden)
            .map(Some);
        assert!(
            actual.eq(declared),
            "seed {seed}, step {step}: incorrect paint order for {branches:?}",
        );
    }
}
