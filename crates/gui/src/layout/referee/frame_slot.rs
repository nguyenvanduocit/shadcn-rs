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

#[derive(Clone, Copy, Default)]
struct StickyProbe {
    height: f32,
    leading: f32,
    padding: (f32, f32),
    margin_bottom: f32,
    insets: crate::Sticky,
    cage: Option<f32>,
    offset: f32,
}

fn sticky_constraint_probe(probe: StickyProbe, expected_y: f32) -> Result<(), ScenarioError> {
    use crate::style::{FlexDirection, Overflow};
    let StickyProbe {
        height,
        leading,
        padding,
        margin_bottom,
        insets,
        cage,
        offset,
    } = probe;
    let handle = crate::ScrollHandle::new();
    let mut scenario = Scenario::measuring(
        move || {
            let header = div()
                .width(20.0)
                .height(height)
                .flex_shrink(0.0)
                .margin_bottom(margin_bottom)
                .sticky(insets)
                .named("constraint probe")
                .background(Color::BLACK);
            let port = div()
                .size(100.0)
                .flex_direction(FlexDirection::Column)
                .padding_top(padding.0)
                .padding_bottom(padding.1)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&handle);
            match cage {
                Some(height) => port
                    .child(
                        div()
                            .height(height)
                            .flex_shrink(0.0)
                            .flex_direction(FlexDirection::Column)
                            .child(div().height(leading).flex_shrink(0.0))
                            .child(header),
                    )
                    .child(div().height(180.0).flex_shrink(0.0)),
                None => port.child(header),
            }
        },
        100,
        100,
        1.0,
    )?;
    scenario.settle()?;
    scenario.act("scroll the constraint probe", || handle.scroll_to((0.0, offset)));
    scenario.settle()?;
    let frame = scenario.last();
    let (i, node) = frame
        .entries()
        .find(|(_, n)| n.name == Some("constraint probe"))
        .expect("sticky probe");
    let slot = frame.address(i).expect("probe slot");
    let shown = scenario.presented();
    let hit = shown
        .hits
        .iter()
        .find(|hit| hit.target.slot == Some(slot))
        .expect("probe hit");
    let applied = shown.scroll.first().expect("shown scroll").applied;
    let (_, reference) = frame.sticky_reference(slot).expect("reference constraint");
    let laid = node.bounds(crate::inspect::OUTSIDE);
    let reference_y = laid.y + applied.1 + reference.reference_displacement(applied, (0.0, 0.0), 1.0).1;
    assert_eq!(reference_y, expected_y, "Blink reference");
    assert_eq!(
        hit.rect.y + shown.properties.transform(hit.transform).offset.1,
        reference_y,
        "presented sticky box"
    );
    assert_eq!(frame.window_rect(i, laid).y, reference_y, "laid sticky box");
    let provisional = crate::compositor::Presented::of_layout(scenario.parts().0, 0);
    let hit = provisional
        .hits
        .iter()
        .find(|hit| hit.target.slot == Some(slot))
        .expect("provisional hit");
    assert_eq!(
        hit.rect.y + provisional.properties.transform(hit.transform).offset.1,
        reference_y
    );
    Ok(())
}

#[test]
fn sticky_constraint_opposing_insets() -> Result<(), ScenarioError> {
    sticky_constraint_probe(
        StickyProbe {
            height: 150.0,
            leading: 20.0,
            insets: crate::Sticky::top(0.0).bottom(0.0),
            cage: Some(250.0),
            offset: 50.0,
            ..StickyProbe::default()
        },
        0.0,
    )
}

#[test]
fn sticky_constraint_opposing_nonzero_insets() -> Result<(), ScenarioError> {
    sticky_constraint_probe(
        StickyProbe {
            height: 120.0,
            leading: 20.0,
            insets: crate::Sticky::top(10.0).bottom(10.0),
            cage: Some(250.0),
            offset: 10.0,
            ..StickyProbe::default()
        },
        10.0,
    )
}

#[test]
fn sticky_constraint_top_padding() -> Result<(), ScenarioError> {
    sticky_constraint_probe(
        StickyProbe {
            height: 10.0,
            padding: (20.0, 0.0),
            insets: crate::Sticky::top(0.0),
            cage: Some(210.0),
            offset: 100.0,
            ..StickyProbe::default()
        },
        20.0,
    )
}

#[test]
fn sticky_constraint_end_padding() -> Result<(), ScenarioError> {
    sticky_constraint_probe(
        StickyProbe {
            height: 90.0,
            padding: (0.0, 20.0),
            insets: crate::Sticky::top(0.0),
            offset: 10.0,
            ..StickyProbe::default()
        },
        -10.0,
    )
}

#[test]
fn sticky_constraint_child_margin() -> Result<(), ScenarioError> {
    sticky_constraint_probe(
        StickyProbe {
            height: 20.0,
            margin_bottom: 15.0,
            insets: crate::Sticky::top(0.0),
            cage: Some(120.0),
            offset: 100.0,
            ..StickyProbe::default()
        },
        -15.0,
    )
}

#[test]
fn sticky_seeded_window_geometry() -> Result<(), ScenarioError> {
    use crate::style::{FlexDirection, Overflow, Sticky};
    let handle = crate::ScrollHandle::new();
    let mut scenario = Scenario::measuring(
        move || {
            div()
                .size(80.0)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&handle)
                .child(
                    div()
                        .height(160.0)
                        .flex_shrink(0.0)
                        .flex_direction(FlexDirection::Column)
                        .child(div().height(20.0).flex_shrink(0.0))
                        .child(
                            div()
                                .size(20.0)
                                .flex_shrink(0.0)
                                .sticky(Sticky::top(0.3).left(0.0))
                                .named("sticky header")
                                .role(crate::Role::Group)
                                .background(Color::BLACK),
                        ),
                )
        },
        80,
        80,
        1.25,
    )?;
    scenario.settle()?;
    let mut access = AccessTree::new(scenario.pipeline_mut().access_update(1.25, "sticky"), true);
    for offset in [0.0_f32, 8.0, 40.0, 80.0, 24.0, 0.0] {
        scenario.act("jump the sticky scroller", || handle.scroll_to((0.0, offset)));
        scenario.settle()?;
        access.update_and_process_changes(
            scenario.pipeline_mut().access_update(1.25, "sticky"),
            &mut Removed::default(),
        );
        let frame = scenario.last();
        let (i, node) = frame
            .entries()
            .find(|(_, n)| n.name == Some("sticky header"))
            .expect("header");
        let laid = node.bounds(crate::inspect::OUTSIDE);
        let applied = frame
            .node(node.parent.expect("cage"))
            .and_then(|parent| parent.parent)
            .and_then(|port| frame.node(port))
            .and_then(|port| port.scroll(crate::inspect::OUTSIDE))
            .expect("scrollport")
            .applied
            .1;
        // At scale 1.25, the 0.3 px inset rounds the displacement down
        // to the same device-pixel lattice as the unpinned recording.
        let push = ((0.3_f32 - laid.y - applied).max(0.0) * 1.25).round() / 1.25;
        let expected_y = laid.y + (applied + push);
        assert_eq!(frame.window_rect(i, laid).y, expected_y);
        let shown = scenario.presented();
        let hit = shown
            .hits
            .iter()
            .find(|hit| hit.target.slot == frame.address(i))
            .expect("header hit");
        let view = crate::clip::HitView::of(&shown, None);
        assert_eq!(view.local(hit, (laid.x, expected_y)), Some((0.0, 0.0)));
        let accessible = access
            .state()
            .node_by_tree_local_id(crate::access::id_of(node.id), accesskit::TreeId::ROOT)
            .and_then(|node| node.bounding_box())
            .expect("accessible header");
        assert_eq!(accessible.y0, f64::from(expected_y * 1.25));
    }
    Ok(())
}

#[derive(Debug)]
struct Sample {
    placed: u64,
    alloc: u64,
    publication_alloc: u64,
    /// The hit index packed with the published table (D341), apart.
    index_alloc: u64,
    setups: u64,
    unmounts: u64,
    bindings: u64,
    hit_visits: u64,
    walk_visits: u64,
    offset_writes: u64,
    rebases: u64,
    access_sent: usize,
    group_nodes: Option<usize>,
    prop_writes: usize,
    chunks_recorded: usize,
    table_walks: usize,
    interest_moves: u64,
    resolve_visits: u64,
    anchored_placed: u64,
}

fn measure(s: &mut Scenario, edit: impl FnOnce(&mut Scenario)) -> Result<Sample, ScenarioError> {
    s.settle()?;
    let walk_before = super::super::super::frame::walk_visits();
    let component_before = crate::component::stats();
    let offsets_before = crate::scroll::offset_writes();
    let rebases_before = crate::list::virtual_list::REBASES.get();
    let resolve_before = s.compositor().resolve_visits();
    edit(s);
    let ((report, publication_alloc, index_alloc), alloc) =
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
        index_alloc,
        setups: component_after.setups.saturating_sub(component_before.setups),
        unmounts: component_after.unmounts.saturating_sub(component_before.unmounts),
        bindings: report.bindings,
        hit_visits,
        walk_visits,
        offset_writes: crate::scroll::offset_writes().saturating_sub(offsets_before),
        rebases: crate::list::virtual_list::REBASES.get().saturating_sub(rebases_before),
        access_sent: 0,
        group_nodes: None,
        prop_writes: report.paint.prop_writes,
        chunks_recorded: report.paint.recorded,
        table_walks: report.paint.table_walks,
        interest_moves: report.visits.interest_moves,
        resolve_visits: s.compositor().resolve_visits().saturating_sub(resolve_before),
        anchored_placed: report.visits.anchored_placed,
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
            .collect::<crate::hash::Map<_, _>>()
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
    wheel_in_window_with_rows(delta, 1_000_000)
}

#[derive(Clone, Copy)]
struct MeasuredGroups {
    stride: u64,
    prefix: u64,
    moved: Option<(u64, u64)>,
}

impl crate::list::ListRows for MeasuredGroups {
    fn row_count(&self) -> u64 {
        1_000_000
    }

    fn item_position(&self, index: usize) -> Option<usize> {
        let row = u64::try_from(index).ok()?;
        let is_heading = self.group_heading(row) == Some(row);
        let mut headings = row.checked_sub(self.prefix).map_or(0, |row| row / self.stride + 1);
        headings += u64::from(self.moved.is_some_and(|(from, to)| (to..from).contains(&row)));
        (!is_heading).then(|| index + 1 - usize::try_from(headings).unwrap())
    }

    fn group_heading(&self, row: u64) -> Option<u64> {
        let local = row.checked_sub(self.prefix)?;
        let heading = row - local % self.stride;
        if let Some((from, to)) = self.moved
            && (heading == from || (to..from).contains(&row))
        {
            return Some(to);
        }
        Some(heading)
    }
}

fn group_measure_scene(window: u32, data: MeasuredGroups) -> Result<(Scenario, ListState), ScenarioError> {
    use crate::list::ListRows;
    let list = ListState::new(24.0);
    let height = (window - 2) * 24;
    let s = Scenario::measuring(
        move || {
            virtual_each(
                &list,
                data,
                |i| i,
                move |row| {
                    let i = row.key();
                    let d = div().height(24.0);
                    if data.group_heading(i) == Some(i) {
                        d.role(crate::Role::GenericContainer).child(crate::text("Heading"))
                    } else {
                        d.aria_hidden(true)
                    }
                },
            )
            .role(crate::Role::ListBox)
            .height(crate::convert::u32_to_f32(height))
        },
        SIZE.0,
        height,
        1.0,
    )?;
    Ok((s, list))
}

fn group_frame_measure(window: u32, data: MeasuredGroups, down: bool, wheel: bool) -> Result<Sample, ScenarioError> {
    let (mut s, list) = group_measure_scene(window, data)?;
    s.settle()?;
    s.act("warm grouped interior", || {
        if !wheel {
            list.set_prefetch(0.0);
        }
        list.hide_scrollbar(true);
        list.scroll_to_row(513);
    });
    s.settle()?;
    let mut sample = if wheel {
        s.hover(8.0, 8.0);
        measure_wheel(&mut s, 4.0, true)?
    } else {
        s.act("warm the old reach", || {
            list.scroll().unwrap().set_reach((0.0, if down { -24.0 } else { 24.0 }));
            list.set_prefetch(0.001);
        });
        s.settle()?;
        let before = s.read(|| list.window());
        let sample = measure_list(&mut s, |s| {
            s.act("shift one row", || {
                list.scroll().unwrap().set_reach((0.0, if down { 24.0 } else { -24.0 }));
                list.set_prefetch(0.0);
            });
        })?;
        let after = s.read(|| list.window());
        let shift = if down {
            before.start + 1..before.end + 1
        } else {
            before.start - 1..before.end - 1
        };
        assert_eq!(after, shift);
        sample
    };
    let nodes = s.pipeline_mut().access_tree(1.0, "grouped frame measure").nodes;
    sample.group_nodes = Some(nodes.iter().filter(|(_, n)| n.role() == crate::Role::Group).count());
    Ok(sample)
}

fn group_scroll_through() -> Result<(), ScenarioError> {
    let data = MeasuredGroups {
        stride: 3,
        prefix: 0,
        moved: None,
    };
    let (mut s, list) = group_measure_scene(5, data)?;
    s.settle()?;
    let mut maximum = 0;
    let mut last = 0;
    for row in (513..1_000_000).step_by(31_247) {
        s.act("visit another group", || {
            list.set_prefetch(0.0);
            list.scroll_to_row(row);
        });
        s.settle()?;
        let expected = s.read(|| {
            list.window()
                .chain(list.pinned())
                .map(|row| row / 3)
                .collect::<crate::hash::Set<_>>()
                .len()
        });
        let p = s.pipeline_mut();
        let _ = p.access_update(1.0, "group scroll");
        let full = p.access_tree(1.0, "group scroll");
        assert_eq!(p.access_stats().nodes, full.nodes.len(), "kept nodes at row {row}");
        last = full
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == crate::Role::Group)
            .count();
        assert_eq!(last, expected, "groups kept for the actual window at {row}");
        maximum = maximum.max(last);
    }
    println!("FRAME-MEASURE group_scroll_through: group_nodes {maximum} kept_groups {last}");
    Ok(())
}

fn wheel_in_window_with_rows(delta: f32, rows: u64) -> Result<Sample, ScenarioError> {
    let list = ListState::new(24.0);
    let mut s = Scenario::measuring(
        move || virtual_each(&list, move || rows, |i| i, |_| div().height(24.0)).size(96.0),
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
    let sample = measure_wheel(&mut s, delta, true)?;
    assert_eq!(s.read(|| list.window()), before);
    Ok(sample)
}

fn measure_wheel(s: &mut Scenario, delta: f32, keep_hits: bool) -> Result<Sample, ScenarioError> {
    let before = s.presented();
    let sample = measure_list(s, |s| {
        assert!(
            s.wheel(delta),
            "wheel {delta} did not scroll: {:?}",
            s.presented().scrollers
        );
    })?;
    let after = s.presented();
    if keep_hits {
        assert!(
            std::sync::Arc::ptr_eq(&before.hits, &after.hits),
            "scroll keeps hit entries"
        );
    }
    let roots: Vec<_> = before
        .scrollers
        .iter()
        .zip(after.scrollers.iter())
        .filter_map(|(before, after)| (before.applied != after.applied).then_some(after.content))
        .collect();
    let entries = (0_u32..)
        .zip(&after.properties.transforms)
        .filter(|(id, _)| {
            let mut at = *id;
            loop {
                if roots.contains(&at) {
                    return true;
                }
                let parent = after.properties.transform(at).parent;
                if at == 0 || parent == at {
                    return false;
                }
                at = parent;
            }
        })
        .count();
    assert_eq!(sample.resolve_visits, u64::try_from(entries).expect("entry count"));
    Ok(sample)
}

fn plain_scroller(rows: u32, thumb: bool, anchor: bool) -> Result<Scenario, ScenarioError> {
    let mut s = Scenario::measuring(
        move || {
            let mut root = div()
                .size(96.0)
                .overflow_y(crate::style::Overflow::Scroll)
                .flex_direction(crate::style::FlexDirection::Column)
                .scrollbar_hidden(!thumb);
            for i in 0..rows {
                let mut row = div().height(40.0).flex_shrink(0.0).background(Color::WHITE);
                if anchor && i == 1 {
                    row = row.child(deferred(
                        Positioning::Anchored {
                            side: crate::Side::Bottom,
                            align: crate::SideAlign::Start,
                            offset: 0.0,
                            match_width: false,
                            fit_height: false,
                        },
                        div().size(16.0).child(div().size(4.0)),
                    ));
                }
                root = root.child(row);
            }
            root
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    s.settle()?;
    s.hover(8.0, 8.0);
    Ok(s)
}

fn scroll_wheel_gate(sample: &Sample, writes: usize) {
    assert_eq!(sample.walk_visits, 0, "a wheel uses the published frame indexes");
    assert_eq!(
        (sample.placed, sample.offset_writes, sample.access_sent, sample.rebases),
        (1, 1, 1, 0),
        "{sample:?}"
    );
    assert_eq!(
        (
            sample.prop_writes,
            sample.chunks_recorded,
            sample.table_walks,
            sample.interest_moves
        ),
        (writes, 0, 0, 0),
        "{sample:?}"
    );
}

#[test]
fn scroll_space_round_two_thumb_visibility_updates_during_scroll() -> Result<(), ScenarioError> {
    let hidden = Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            div()
                .size(96.0)
                .overflow_y(crate::style::Overflow::Scroll)
                .scrollbar_hidden(move || hidden.get())
                .child(div().height(240.0).flex_shrink(0.0).background(Color::WHITE))
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    let has_thumb = |s: &Scenario| s.presented().scrollers.first().expect("scroller").thumb.is_some();
    s.settle()?;
    assert!(!has_thumb(&s));
    s.hover(8.0, 8.0);
    assert!(s.wheel(4.0));
    s.settle()?;
    s.act("show the thumb at the scrolled offset", || hidden.set(false));
    s.settle()?;
    assert!(has_thumb(&s), "the displayed scroll node still has no thumb");
    s.act("hide the thumb at the scrolled offset", || hidden.set(true));
    s.settle()?;
    assert!(!has_thumb(&s), "the displayed scroll node still has a thumb");
    Ok(())
}

#[test]
fn scroll_space_round_two_large_impulse_never_shows_unrecorded_rows() -> Result<(), ScenarioError> {
    let mut s = Scenario::measuring(
        || {
            let mut root = div()
                .size(96.0)
                .background(Color::BLACK)
                .flex_direction(crate::style::FlexDirection::Column)
                .overflow_y(crate::style::Overflow::Scroll)
                .scrollbar_hidden(true);
            for _ in 0..180 {
                root = root.child(div().height(40.0).flex_shrink(0.0).background(Color::WHITE));
            }
            root
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    let assert_rows = |s: &mut Scenario, stage| {
        let (_, headless) = s.parts();
        let pixels = headless.gpu.read_canvas().expect("presented canvas");
        for y in 0..96 {
            assert_eq!(
                pixels.pixel(20, y),
                Some([255, 255, 255, 255]),
                "{stage}: the viewport shows an unrecorded row at y={y}"
            );
        }
    };
    let shown_y = |s: &Scenario| {
        let shown = s.presented();
        let scroller = shown.scrollers.first().expect("scroller");
        shown.properties.transform(scroller.content).offset.1
    };
    s.settle()?;
    assert_rows(&mut s, "initial frame");
    s.hover(8.0, 8.0);
    assert!(s.wheel(6000.0));
    assert_rows(&mut s, "compositor-only frame");
    assert_eq!(shown_y(&s), -crate::paint::CULL_MARGIN);
    assert!(s.compositor().scrolled(), "the crossing must request a main frame");
    s.settle()?;
    assert_rows(&mut s, "first commit after the impulse");
    assert_eq!(shown_y(&s), -6000.0);
    s.settle()?;
    assert_rows(&mut s, "settled with no further input");
    assert!(!s.compositor().scrolled());
    Ok(())
}

#[test]
fn scroll_space_measure() -> Result<(), ScenarioError> {
    fn report(case: &str, s: &Sample) {
        println!(
            "FRAME-MEASURE {case}: placed {} offset_writes {} access_sent {} rebases {} prop_writes {} chunks_recorded {} table_walks {} interest_moves {} resolve_visits {} anchored_placed {}",
            s.placed,
            s.offset_writes,
            s.access_sent,
            s.rebases,
            s.prop_writes,
            s.chunks_recorded,
            s.table_walks,
            s.interest_moves,
            s.resolve_visits,
            s.anchored_placed,
        );
    }
    let large = wheel_in_window(4.0)?;
    let small = wheel_in_window_with_rows(4.0, 1_000)?;
    scroll_wheel_gate(&large, 1);
    scroll_wheel_gate(&small, 1);
    assert_eq!(large.resolve_visits, small.resolve_visits);
    report("wheel_in_window_visible", &large);
    report("wheel_in_window_visible_1k", &small);
    for (case, rows, thumb) in [
        ("wheel_plain", 50, false),
        ("wheel_plain_thumb", 50, true),
        ("wheel_plain_10k", 10_000, false),
    ] {
        let mut s = plain_scroller(rows, thumb, false)?;
        let sample = measure_wheel(&mut s, 4.0, true)?;
        scroll_wheel_gate(&sample, if thumb { 2 } else { 1 });
        let frame = s.last();
        let shown = s.presented();
        let sight = crate::inspect::OUTSIDE;
        let content = shown.scrollers.first().expect("plain scroller").content;
        let mut inside = [content].into_iter().collect::<crate::hash::Set<_>>();
        inside.extend(shown.hits.iter().filter_map(|hit| {
            let node = frame.node(frame.at_address(hit.target.slot?)?)?;
            let band = frame.interest_of(node, |_| true)?;
            (!band.intersect(&node.bounds(sight)).is_empty()).then_some(hit.transform)
        }));
        assert!(sample.resolve_visits <= u64::try_from(inside.len()).expect("interest entries"));
        report(case, &sample);
    }
    let mut nested = Scenario::measuring(
        || {
            let scroller = |size| {
                div()
                    .size(size)
                    .overflow_y(crate::style::Overflow::Scroll)
                    .flex_direction(crate::style::FlexDirection::Column)
                    .flex_shrink(0.0)
                    .background(Color::WHITE)
                    .scrollbar_hidden(true)
            };
            scroller(96.0)
                .child(div().height(20.0).flex_shrink(0.0))
                .child(scroller(192.0).child(scroller(288.0).child(div().size(384.0).flex_shrink(0.0))))
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    nested.settle()?;
    nested.hover(8.0, 8.0);
    let nested = measure_wheel(&mut nested, 4.0, true)?;
    scroll_wheel_gate(&nested, 1);
    assert_eq!(nested.resolve_visits, 3);
    report("wheel_nested_outer", &nested);

    let mut anchor = plain_scroller(50, false, true)?;
    let frame = anchor.last();
    let root = frame.layers.first().expect("anchored layer").root;
    let size = u64::try_from(frame.subtree(root).count()).expect("layer entries");
    let y = frame.node(root).expect("layer root").bounds(crate::inspect::OUTSIDE).y;
    let moved = measure_wheel(&mut anchor, 4.0, false)?;
    assert_eq!((moved.placed, moved.anchored_placed), (size.saturating_add(1), size));
    report("wheel_anchored_popover", &moved);
    let root_bounds = anchor
        .last()
        .node(root)
        .expect("anchor keeps its layer")
        .bounds(crate::inspect::OUTSIDE);
    assert_eq!(root_bounds.y, y - 4.0);
    let idle = measure(&mut anchor, |_| {})?;
    assert_eq!((idle.placed, idle.anchored_placed), (0, 0));
    report("idle_anchored_popover", &idle);

    let mut plain = plain_scroller(500, false, false)?;
    let mut access = AccessTree::new(plain.pipeline_mut().access_update(1.0, "scroll through"), true);
    let mut moves = 0_u64;
    let mut recorded = 0_usize;
    for _ in 0..64 {
        assert!(plain.wheel(250.0));
        let frame = plain.frame("scroll through")?;
        access.update_and_process_changes(
            plain.pipeline_mut().access_update(1.0, "scroll through"),
            &mut Removed::default(),
        );
        assert_eq!(frame.visits.placed, 1);
        moves = moves.saturating_add(frame.visits.interest_moves);
        if frame.visits.interest_moves > 0 {
            recorded = recorded.saturating_add(frame.paint.recorded);
            println!(
                "FRAME-MEASURE scroll_through_plain_move_{moves}: interest_chunks_recorded {}",
                frame.paint.recorded
            );
        }
    }
    assert!(
        moves > 0 && moves <= 16_000_u64.div_ceil(4_000).saturating_add(1),
        "interest moves: {moves}"
    );
    println!("FRAME-MEASURE scroll_through_plain: placed 1 interest_moves {moves} interest_chunks_recorded {recorded}");
    Ok(())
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
fn scroll_space_visible_list_wheel_places_only_its_scroller() -> Result<(), ScenarioError> {
    let wheel = wheel_in_window(4.0)?;
    assert_eq!(
        (wheel.placed, wheel.offset_writes, wheel.access_sent, wheel.rebases),
        (1, 1, 1, 0)
    );
    Ok(())
}

#[test]
fn scroll_space_measured_placement_maps_lazily_and_expires() -> Result<(), ScenarioError> {
    let measured = Rc::new(Cell::new(None));
    let calls = Rc::new(Cell::new(0_u32));
    let shown = Signal::new(true);
    let scroll = crate::ScrollHandle::new();
    let keep = Rc::clone(&measured);
    let count = Rc::clone(&calls);
    let mut s = Scenario::measuring(
        move || {
            let keep = Rc::clone(&keep);
            let scroller_count = Rc::clone(&count);
            let count = Rc::clone(&count);
            div().child(
                div()
                    .size(96.0)
                    .overflow_y(crate::style::Overflow::Scroll)
                    .track_scroll(&scroll)
                    .on_measured(move |_| scroller_count.set(scroller_count.get().saturating_add(1)))
                    .child(
                        div().size(240.0).child(
                            div()
                                .size(20.0)
                                .display(move || {
                                    if shown.get() {
                                        crate::style::Display::Flex
                                    } else {
                                        crate::style::Display::None
                                    }
                                })
                                .on_measured(move |placed| {
                                    keep.set(Some(*placed));
                                    count.set(count.get().saturating_add(1));
                                }),
                        ),
                    ),
            )
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    s.settle()?;
    let saved: crate::Placed = measured.get().expect("measured child");
    let before = s.read(|| saved.to_window()).expect("live placement");
    let initial_calls = calls.get();
    s.act("scroll without measuring the child", || scroll.scroll_to((0.0, 24.0)));
    s.settle()?;
    assert_eq!(calls.get(), initial_calls);
    assert_eq!(s.read(|| saved.to_window()), Some(before.translated(0.0, -24.0)));
    s.act("retire the child slot", || shown.set(false));
    s.settle()?;
    assert_eq!(s.read(|| saved.to_window()), None);
    s.act("reuse the slot", || shown.set(true));
    s.settle()?;
    assert_eq!(s.read(|| saved.to_window()), None);
    assert!(s.read(|| measured.get().and_then(crate::Placed::to_window)).is_some());
    Ok(())
}

#[test]
fn scroll_space_nested_offsets_keep_descendant_boxes() -> Result<(), ScenarioError> {
    scroll_space_nested_wheels(&[NestedScrollStep::Move(4.0)])
}

#[derive(Clone, Copy)]
enum NestedScrollStep {
    Move(f32),
    ToggleThumb,
    ResizeContent(f32),
    PortPadding(f32),
    Sticky(Option<f32>),
}

#[test]
fn sticky_seeded_nested_wheels() -> Result<(), ScenarioError> {
    let mut rng = crate::testing::Rng::new(0x5343_524f_4c4c);
    let mut steps = vec![
        NestedScrollStep::Move(4.0),
        NestedScrollStep::Sticky(Some(3.0)),
        NestedScrollStep::PortPadding(9.0),
        NestedScrollStep::ToggleThumb,
        NestedScrollStep::ResizeContent(448.0),
    ];
    let amount = |rng: &mut crate::testing::Rng| f32::from(u16::try_from(rng.below(49)).expect("bounded delta"));
    steps.extend((0..32).map(|_| match rng.below(7) {
        0 => NestedScrollStep::ToggleThumb,
        1 => NestedScrollStep::ResizeContent(400.0 + amount(&mut rng)),
        2 => NestedScrollStep::Sticky(Some(amount(&mut rng))),
        3 => NestedScrollStep::Sticky(None),
        4 => NestedScrollStep::PortPadding(amount(&mut rng)),
        _ => NestedScrollStep::Move(amount(&mut rng) - 16.0),
    }));
    scroll_space_nested_wheels(&steps)
}

fn scroll_space_nested_wheels(steps: &[NestedScrollStep]) -> Result<(), ScenarioError> {
    let handles = [
        crate::ScrollHandle::new(),
        crate::ScrollHandle::new(),
        crate::ScrollHandle::new(),
    ];
    let [outer, middle, inner] = handles;
    let hidden = Signal::new(true);
    let extent = Signal::new(400.0);
    let padding = Signal::new(0.0);
    let sticky = Signal::new(None);
    let mut s = Scenario::measuring(
        move || {
            let column = |size| {
                div()
                    .size(size)
                    .flex_direction(crate::style::FlexDirection::Column)
                    .flex_shrink(0.0)
            };
            let scrollers = column(100.0)
                .track_scroll(&outer)
                .overflow_y(crate::style::Overflow::Scroll)
                .child(
                    column(200.0)
                        .track_scroll(&middle)
                        .overflow_y(crate::style::Overflow::Scroll)
                        .child(
                            column(300.0)
                                .padding_top(move || padding.get())
                                .track_scroll(&inner)
                                .named("inner scroller")
                                .overflow_y(crate::style::Overflow::Scroll)
                                .scrollbar_hidden(move || hidden.get())
                                .child(
                                    column(400.0)
                                        .height(move || extent.get())
                                        .named("scroll space leaf")
                                        .role(crate::Role::Group)
                                        .background(Color::WHITE)
                                        .child(
                                            column(20.0)
                                                .named("nested sticky")
                                                .sticky(move || {
                                                    sticky.get().map_or_else(crate::Sticky::default, |top| {
                                                        crate::Sticky::top(top).bottom(290.0)
                                                    })
                                                })
                                                .role(crate::Role::Group)
                                                .background(Color::BLACK),
                                        ),
                                ),
                        ),
                );
            div().child(scrollers).child(deferred(
                Positioning::At { x: 1.0, y: 1.0 },
                div().size(4.0).background(Color::BLACK),
            ))
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    s.check_cold(true);
    s.settle()?;
    let geometry = |s: &Scenario| {
        s.last()
            .walk()
            .cloned()
            .map(|mut node| {
                node.scroll = None;
                node
            })
            .collect::<Vec<_>>()
    };
    let mut before = geometry(&s);
    let mut access = AccessTree::new(s.pipeline_mut().access_update(1.0, "nested scroll"), true);
    for (turn, &step) in steps.iter().enumerate() {
        match step {
            NestedScrollStep::ToggleThumb => s.act("toggle the inner thumb", || hidden.update(|h| *h = !*h)),
            NestedScrollStep::Sticky(inset) => s.act("change a nested sticky inset", || sticky.set(inset)),
            NestedScrollStep::ResizeContent(height) => s.act("change the scroll range", || extent.set(height)),
            NestedScrollStep::PortPadding(value) => s.act("change the scrollport padding", || padding.set(value)),
            NestedScrollStep::Move(step) if turn == 0 => {
                s.act("initial inner scroll", || inner.scroll_to((0.0, step)));
            }
            NestedScrollStep::Move(step) => match handles.get(turn % 4) {
                Some(handle) => s.act("nested program jump", || handle.scroll_to((0.0, step.abs()))),
                None => {
                    s.hover(8.0, 8.0);
                    s.wheel(step);
                }
            },
        }
        s.settle()?;
        let geometry = geometry(&s);
        if !matches!(
            step,
            NestedScrollStep::ResizeContent(_) | NestedScrollStep::PortPadding(_)
        ) {
            assert_eq!(geometry, before);
        }
        before = geometry;
        access.update_and_process_changes(
            s.pipeline_mut().access_update(1.0, "nested scroll"),
            &mut Removed::default(),
        );
        let frame = s.last();
        let (i, leaf) = frame
            .entries()
            .find(|(_, n)| n.name == Some("scroll space leaf"))
            .expect("leaf");
        let sight = crate::inspect::OUTSIDE;
        let (header, header_node) = frame
            .entries()
            .find(|(_, n)| n.name == Some("nested sticky"))
            .expect("header");
        let header_bounds = header_node.bounds(sight);
        let port = frame.node(leaf.parent.expect("inner port")).expect("inner scroller");
        let scroll = port.scroll(sight).expect("inner translation");
        let push = frame
            .address(header)
            .and_then(|slot| frame.sticky_reference(slot))
            .map_or(0.0, |(_, c)| {
                c.reference_displacement(scroll.applied, (0.0, 0.0), 1.0).1
            });
        let in_window = |i, rect: crate::Bounds| {
            let (x, y) = frame
                .ancestors(i)
                .skip(1)
                .filter_map(|i| frame.node(i)?.scroll(sight))
                .fold((0.0, 0.0), |(x, y), scroll| {
                    (x + scroll.applied.0, y + scroll.applied.1)
                });
            rect.translated(x, y + if i == header { push } else { 0.0 })
        };
        let laid = leaf.bounds(sight);
        let bounds = in_window(i, laid);
        if turn == 0 {
            assert!(bounds.y < laid.y, "the probe changes the committed translation");
        }
        assert_eq!(frame.window_rect(i, laid), bounds);
        let shown = s.presented();
        let (inner_slot, scroll) = frame
            .entries()
            .find(|(_, n)| n.name == Some("inner scroller"))
            .and_then(|(i, n)| Some((frame.address(i)?, n.scroll(sight)?)))
            .expect("laid inner scroller");
        let drawn = shown
            .scrollers
            .iter()
            .find(|s| s.slot == Some(inner_slot))
            .expect("committed inner scroller");
        assert_eq!((drawn.max, drawn.generation), (scroll.max, scroll.generation));
        assert_eq!(drawn.thumb.is_some(), !hidden.get_untracked());
        let hit = shown
            .hits
            .iter()
            .find(|h| h.target.key == crate::compositor::NodeKey::of(leaf.id))
            .expect("leaf hit");
        let view = crate::clip::HitView::of(&shown, None);
        assert_eq!(view.local(hit, (bounds.x, bounds.y)), Some((0.0, 0.0)));
        let header_hit = shown
            .hits
            .iter()
            .find(|h| h.target.slot == frame.address(header))
            .expect("header hit");
        let expected = in_window(header, header_bounds);
        assert_eq!(frame.window_rect(header, header_bounds), expected);
        assert_eq!(view.local(header_hit, (expected.x, expected.y)), Some((0.0, 0.0)));
        let header_access = access
            .state()
            .node_by_tree_local_id(crate::access::id_of(header_node.id), accesskit::TreeId::ROOT)
            .and_then(|node| node.bounding_box())
            .expect("header accessibility");
        assert_eq!(
            (header_access.x0, header_access.y0),
            (f64::from(expected.x), f64::from(expected.y))
        );
        for point in [(2.5, 2.5), (8.5, 8.5), (88.5, 88.5), (125.5, 8.5)] {
            let inside = |bounds: crate::Bounds| bounds.contains(point.0, point.1);
            let expected = shown.hits.iter().rev().find(|h| {
                let Some(i) = h.target.slot.and_then(|slot| frame.at_address(slot)) else {
                    return false;
                };
                let Some(node) = frame.node(i) else { return false };
                inside(in_window(i, node.bounds(sight)))
                    && std::iter::successors(node.clipper, |&i| frame.node(i)?.clipper).all(|i| {
                        frame
                            .node(i)
                            .is_some_and(|owner| inside(in_window(i, crate::clip::clip_box(owner))))
                    })
            });
            assert_eq!(view.hit(point, |_| true), expected);
        }
        let accessible = access
            .state()
            .node_by_tree_local_id(crate::access::id_of(leaf.id), accesskit::TreeId::ROOT)
            .and_then(|node| node.bounding_box())
            .expect("accessible leaf");
        assert_eq!(
            (accessible.x0, accessible.y0),
            (f64::from(bounds.x), f64::from(bounds.y))
        );
    }
    Ok(())
}

#[test]
fn sticky_seeded_window_rebases() -> Result<(), ScenarioError> {
    let list = ListState::new(24.0);
    let mut s = Scenario::measuring(
        move || {
            virtual_each(
                &list,
                || 1_000_000,
                |i| i,
                |_| {
                    div().height(24.0).child(
                        div()
                            .size(8.0)
                            .sticky(crate::Sticky::top(3.0))
                            .named("rebased sticky")
                            .background(Color::BLACK),
                    )
                },
            )
            .size(100.0)
        },
        100,
        100,
        1.0,
    )?;
    s.settle()?;
    let mut rng = crate::testing::Rng::new(0x5354_4943_4b59);
    for base in [500_000_u64, 20, 800_000, 1000] {
        let row = base.saturating_add(rng.below(63));
        let before = crate::list::virtual_list::REBASES.get();
        s.act("rebase the sticky row window", || list.scroll_to_row(row));
        s.settle()?;
        assert!(crate::list::virtual_list::REBASES.get() > before);
        s.hover(50.0, 50.0);
        s.wheel(6.0);
        s.settle()?;
        let frame = s.last();
        let presented = s.presented();
        let view = crate::clip::HitView::of(&presented, None);
        let sight = crate::inspect::OUTSIDE;
        let mut pinned = false;
        for (i, cell) in frame.entries().filter(|(_, n)| n.name == Some("rebased sticky")) {
            let scroller = frame
                .node(cell.scroller.expect("scroller").index())
                .expect("scroller box");
            let applied = scroller.scroll(sight).expect("shown offset").applied.1;
            let laid = cell.bounds(sight);
            let flow = laid.y + applied;
            let (_, c) = frame
                .sticky_reference(frame.address(i).expect("row slot"))
                .expect("row reference");
            let expected = flow + c.reference_displacement((0.0, applied), (0.0, 0.0), 1.0).1;
            pinned |= expected == scroller.content_box(sight).y + 3.0 && flow < expected;
            assert_eq!(frame.window_rect(i, laid).y, expected);
            let hit = presented
                .hits
                .iter()
                .find(|h| h.target.slot == frame.address(i))
                .expect("row hit");
            assert_eq!(view.local(hit, (laid.x, expected)), Some((0.0, 0.0)));
        }
        assert!(pinned, "a row crossed the inset in the rebased window");
    }
    Ok(())
}

#[test]
fn scroll_space_overflow_changes_and_remount_drop_old_transforms() -> Result<(), ScenarioError> {
    use crate::style::{FlexDirection, Overflow};
    let overflow = Signal::new(true);
    let key = Signal::new(1_u64);
    let handle = crate::ScrollHandle::new();
    let replacement = crate::ScrollHandle::new();
    let mut s = Scenario::measuring(
        move || {
            div().child(each(
                move || vec![key.get()],
                |key| *key,
                move |row| {
                    div()
                        .key(row.key())
                        .size(96.0)
                        .track_scroll(if row.key() == 1 { &handle } else { &replacement })
                        .flex_direction(FlexDirection::Column)
                        // Visible, not hidden: a tracked hidden box stays a
                        // scroller that code can scroll (D409, e3f8bfea).
                        .overflow_y(move || {
                            if overflow.get() {
                                Overflow::Scroll
                            } else {
                                Overflow::Visible
                            }
                        })
                        .child(
                            div()
                                .size(240.0)
                                .flex_shrink(0.0)
                                .named("remount leaf")
                                .background(Color::WHITE),
                        )
                },
            ))
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )?;
    s.check_cold(true);
    s.settle()?;
    s.act("jump inside scroller", || handle.scroll_to((0.0, 40.0)));
    s.settle()?;
    let shown = s.presented();
    let old = shown.scrollers.first().expect("scroller");
    assert_eq!(shown.properties.transform(old.content).scroll, (0.0, -40.0));
    s.act("drop overflow", || overflow.set(false));
    s.settle()?;
    assert!(s.presented().scrollers.is_empty());
    assert_eq!(s.presented().properties.transform(old.content).scroll, (0.0, 0.0));
    let y = |s: &Scenario| {
        let node = s.last().walk().find(|n| n.name == Some("remount leaf")).expect("leaf");
        crate::testing::window_bounds(s.last(), node).y
    };
    assert_eq!(y(&s), 0.0);
    s.act("restore overflow with new key", || {
        handle.scroll_to((0.0, 120.0));
        overflow.set(true);
        key.set(2);
    });
    s.settle()?;
    let shown = s.presented();
    let next = shown.scrollers.first().expect("replacement scroller");
    assert_ne!(next.instance, old.instance);
    assert_ne!(next.slot, old.slot);
    assert_eq!(shown.properties.transform(next.content).scroll, (0.0, 0.0));
    assert_eq!(y(&s), 0.0);
    Ok(())
}

#[test]
fn scroll_space_rtl_wheels_keep_fractional_glyph_recordings() -> Result<(), ScenarioError> {
    use crate::style::{Direction, Overflow};
    let handle = crate::ScrollHandle::new();
    let mut s = Scenario::measuring(
        move || {
            div()
                .size(96.0)
                .direction(Direction::Rtl)
                .overflow_x(Overflow::Scroll)
                .track_scroll(&handle)
                .scrollbar_hidden(true)
                .child(div().width(320.25).flex_shrink(0.0).child(crate::text("Scroll space")))
        },
        SIZE.0,
        SIZE.1,
        1.5,
    )?;
    s.check_cold(true);
    s.settle()?;
    let displays = |s: &mut Scenario| {
        s.parts()
            .0
            .chunks
            .iter()
            .map(|c| std::sync::Arc::clone(&c.display))
            .collect::<Vec<_>>()
    };
    let before = displays(&mut s);
    assert!(!before.is_empty());
    for x in [1.0, 17.25, 3.5, 31.0, 0.0] {
        s.act("RTL program pan", || handle.scroll_to((x, 0.0)));
        s.settle()?;
        let shown = s.presented();
        let scroller = shown.scrollers.first().expect("RTL scroller");
        assert_eq!(scroller.applied.0, crate::geometry::device_snapped((x, 0.0), 1.5).0);
        assert_eq!(
            shown.properties.transform(scroller.content).scroll.0,
            scroller.applied.0
        );
        let now = displays(&mut s);
        assert_eq!(now.len(), before.len());
        assert!(now.iter().zip(&before).all(|(a, b)| std::sync::Arc::ptr_eq(a, b)));
    }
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
        let groups = sample
            .group_nodes
            .map_or_else(String::new, |n| format!(" group_nodes {n}"));
        println!(
            "FRAME-MEASURE {case}: setups {} unmounts {} bindings {} placed {} hit_visits {} walk_visits {} alloc {} index_alloc {} frame_alloc {} offset_writes {} access_sent {} rebases {}{insert_visits}{groups}",
            sample.setups,
            sample.unmounts,
            sample.bindings,
            sample.placed,
            sample.hit_visits,
            sample.walk_visits,
            sample.publication_alloc,
            sample.index_alloc,
            sample.alloc,
            sample.offset_writes,
            sample.access_sent,
            sample.rebases,
        );
    }

    let cold = crate::app::cold_check_asked();
    let mut inserts = Vec::new();
    // D384 (settling D383): D341 packs the hit index of the one changed
    // space in the frame's publication, so the plain ceiling holds the frame
    // without the index (`frame_alloc - index_alloc`, was 97/102/104 for the
    // whole frame before D341) and the index is asserted apart below. Cold,
    // the whole frame. Exact, no margin: counts are deterministic. Issue
    // 1008 lowers these when it removes allocations, never raises them.
    for (n, plain_alloc, cold_alloc, before_hit) in [
        (64, 105, 1_241, 74),
        (1024, 109, 12_023, 1_099),
        (4096, 111, 45_896, 4_377),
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
        for down in [true, false] {
            let direction = if down { "down" } else { "up" };
            let data = MeasuredGroups {
                stride: 2_000,
                prefix: 0,
                moved: None,
            };
            let shift = group_frame_measure(rows, data, down, false)?;
            report(&format!("group_shift_in_{direction}_w{rows}"), &shift, false);
            assert_eq!(shift.group_nodes, Some(1));
            assert_eq!(shift.placed, window.sample.placed);
            assert_eq!((shift.offset_writes, shift.access_sent, shift.rebases), (0, 3, 0));
        }
    }
    for (case, down, head_enters, access_sent) in [
        ("group_cross_heading_down", true, true, 7),
        ("group_cross_last_down", true, false, 8),
        ("group_cross_up", false, false, 8),
    ] {
        for stride in [3, 100] {
            for rows in [5, 50, 500] {
                let end = 512 + u64::from(rows);
                let boundary = if head_enters { end } else { 513 };
                let prefix = boundary % stride;
                // Isolate the intended boundary from the opposite edge of the window.
                let moved = if head_enters {
                    (512..=513).find(|row| row % stride == prefix).map(|from| (from, 511))
                } else {
                    (end % stride == prefix).then_some((end, end - 1))
                };
                let data = MeasuredGroups { stride, prefix, moved };
                let shift = group_frame_measure(rows, data, down, false)?;
                report(&format!("{case}_g{stride}_w{rows}"), &shift, false);
                assert_eq!(
                    (shift.access_sent, shift.offset_writes, shift.rebases),
                    (access_sent, 0, 0)
                );
            }
        }
    }
    let data = MeasuredGroups {
        stride: 100,
        prefix: 0,
        moved: None,
    };
    let group_wheel = group_frame_measure(6, data, true, true)?;
    report("group_wheel_visible", &group_wheel, false);
    assert_eq!(
        (group_wheel.placed, group_wheel.offset_writes, group_wheel.access_sent),
        (1, 1, 1)
    );
    group_scroll_through()?;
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
    // What publishes the frame allocates the same at 64, 1024 and 4096
    // siblings. The hit index packed with the published table (D341,
    // issue 958) is counted apart (`index_alloc`): an insert changes the
    // one space all the siblings share, which is packed again, in as many
    // allocations however many siblings it holds (D382, D384: at most 14).
    let mut publications = inserts
        .iter()
        .map(|(sample, _, _)| (sample.placed, sample.publication_alloc));
    let first = publications.next();
    assert!(publications.all(|observed| Some(observed) == first));
    if !cold {
        let indexes: Vec<u64> = inserts.iter().map(|(sample, _, _)| sample.index_alloc).collect();
        assert!(
            indexes.windows(2).all(|w| matches!(w, [a, b] if a == b)) && indexes.iter().all(|&a| a <= 14),
            "index allocations at 64, 1024, 4096 siblings: {indexes:?} (D384: equal, at most 14)"
        );
    }
    for (sample, before_alloc, before_hit) in inserts {
        assert!(sample.placed <= 2);
        let frame = if cold {
            sample.alloc
        } else {
            sample.alloc.saturating_sub(sample.index_alloc)
        };
        assert!(
            frame <= before_alloc,
            "insert frame {frame} allocations (index {} apart when plain), ceiling {before_alloc} (D384)",
            sample.index_alloc
        );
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
        let node = s
            .last()
            .walk()
            .find(|n| n.name == Some("bounded row") && n.seg.element_key() == Some(key))
            .expect("built row");
        crate::testing::window_bounds(s.last(), node).y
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
    let hits: crate::hash::Map<_, _> = s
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
