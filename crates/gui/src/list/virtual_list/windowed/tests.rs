//! The windowed list (ADR-0026, K4c): the window is a keyed `each`. The
//! cases of the plan's M11 list (research 2026-11-24, Zgui and Burin):
//! a rotation by one is one move that keeps identity; a cleanup runs once,
//! after the last unmount; rows recycled near the end of ten million rows
//! are one key for their box, their paint, the hit test and accessibility;
//! the rows built stay as many when the source's row count changes.

use crate::hash::Map;
use std::cell::{Cell, RefCell};

use accesskit::{Action, ActionRequest, Role as AccessRole, TreeId};

use super::*;
use crate::app::Scenario;
use crate::component::{StructureStats, once, structure_stats};
use crate::element::text_bound;
use crate::inspect::OUTSIDE;
use crate::layout::Content;
use crate::list::Anchor;
use crate::reactive::{Signal, on_cleanup};
use crate::scroll::ScrollOwner;
use crate::window::Input;

const MILLIONS: u64 = 10_000_000;

mod extent_cap;
mod list_outputs;
mod row_budget;

/// These fixtures key rows by data index. Compare their modeled heights and
/// frame boxes against the viewport's content edge and logical scroll offset.
fn frame_anchor(scene: &Scenario, count: u64, height: impl Fn(u64) -> f32) -> Anchor {
    let frame = scene.last();
    let (viewport, node) = frame
        .entries()
        .find(|(_, n)| n.name == Some("virtual-list-viewport"))
        .unwrap();
    let inset = node.content_box(OUTSIDE).y - node.bounds(OUTSIDE).y;
    let top = node.scroll(OUTSIDE).unwrap().offset.1 + inset;
    frame
        .children(viewport)
        .find_map(|(_, row)| {
            let key = row.seg.element_key()?;
            let bounds = row.bounds(OUTSIDE);
            let y = bounds.y - node.bounds(OUTSIDE).y;
            (key < count && y + height(key) > top && bounds.height == height(key)).then_some(Anchor {
                row: key,
                key: Some(key),
                offset: top - y,
            })
        })
        .expect("a visible data row")
}

#[test]
fn resting_clamped_anchor() {
    let list = ListState::new(20.0);
    let mut scene = Scenario::measuring(
        move || {
            virtual_each(&list, || 100, |i| i, |_| div().height(20.0))
                .height(200.0)
                .into_element()
        },
        300,
        200,
        1.0,
    )
    .unwrap();
    scene.settle().unwrap();
    let mut request_target = Anchor::default();
    for row in [99, 98] {
        scene.act("request past the last viewport top", || {
            list.scroll_to_row(row);
            request_target = list.peek(|s| s.position.anchor()).unwrap();
        });
        scene.settle().unwrap();
    }
    scene.frame("steady").unwrap();
    let expected = frame_anchor(&scene, 100, |_| 20.0);
    assert_eq!(
        expected,
        Anchor {
            row: 90,
            key: Some(90),
            offset: 0.0
        }
    );
    // Broken retirement publishes the outstanding target as the held anchor.
    assert_ne!(request_target, expected);
    assert_eq!(list.anchor(), expected);
}

#[test]
fn steady_list_hook_seeded_geometry_and_owner_reads() {
    crate::testing::run_seeded(3, &[], |seed| {
        let mut rng = crate::testing::Rng::new(seed);
        let list = ListState::new(24.0);
        let height = Signal::new(24.0);
        let mut scene = scenario(move || {
            virtual_each(&list, || 1_000, |i| i, move |_| div().height(move || height.get()))
                .height(200.0)
                .into_element()
        });
        let input = Signal::new(0);
        let projection = list.derive(move |view, rows| (input.get(), view.top, rows.to_vec()));
        for step in 1..=6 {
            let check_anchor = |scene: &Scenario| {
                let h = height.get_untracked();
                assert_eq!(
                    list.anchor(),
                    frame_anchor(scene, 1_000, |_| h),
                    "seed {seed}, step {step}"
                );
            };
            let h = 30.0 + f32::from(u16::try_from(rng.below(32)).unwrap());
            let row = rng.below(800);
            scene.act("move the window", || list.scroll_to_row(row));
            scene.settle().unwrap();
            scene.frame("idle").unwrap();
            check_anchor(&scene);
            scene.act("resize rows", || height.set(h));
            scene.settle().unwrap();
            let (previous, top_before, rows_before) = projection.get();
            assert_eq!(previous, step - 1);
            input.set(step);
            scene.frame("owner metadata alone changed").unwrap();
            check_anchor(&scene);
            let (value, top, rows) = projection.get();
            assert_eq!(value, step);
            assert_eq!((top, rows.as_slice()), (top_before, rows_before.as_slice()));
            assert!(rows.iter().any(|r| r.row == row));
            assert!(rows.iter().all(|r| r.height == h), "seed {seed}, step {step}");
            assert_eq!(list.row_height(row), h);
            scene.act("one pixel within the band", || {
                assert!(list.scroll().unwrap().wheel((0, crate::compositor::motion::units(1.0))));
            });
            scene.settle().unwrap();
            assert_eq!(list.view().top, top + 1.0);
            scene.frame("wheel intent consumed").unwrap();
            check_anchor(&scene);
            assert_eq!(list.wheels(), step);
            let near_edge = rng.below(2);
            scene.act("request beyond a viewport edge", || match step % 3 {
                0 => list.scroll_to_row(999 - near_edge),
                1 => list.scroll_to_row_bottom(near_edge, 0.0),
                _ => list.scroll_to_row_centred(999 - near_edge),
            });
            scene.settle().unwrap();
            assert_eq!(
                list_outputs::worklist::visits(&mut scene),
                0,
                "idle after resize {step}"
            );
            check_anchor(&scene);
        }
    });
}

#[test]
fn list_anchor_splice_above_viewport_during_scroll() {
    let mut measured = None;
    for count in [10_000, 1_000_000] {
        let state = ListState::new(24.0);
        let inserted = Signal::new(false);
        let mut s = scenario(move || {
            virtual_each(
                &state,
                move || count + u64::from(inserted.get()),
                move |i| match (inserted.get(), i) {
                    (true, 490) => count,
                    (true, 491..) => i - 1,
                    _ => i,
                },
                move |r| {
                    div()
                        .height(if r.key() == count { 48.0 } else { 24.0 })
                        .child(crate::text(format!("row {}", r.key())))
                },
            )
            .height(400.0)
            .into_element()
        });
        s.act("scroll to row 500", || state.scroll_to_row(500));
        s.settle().unwrap();
        let before = structure_stats();
        s.take_reports();
        s.act("insert an unmeasured row above the viewport while scrolling", || {
            assert!(
                state
                    .scroll()
                    .unwrap()
                    .wheel((0, crate::compositor::motion::units(12.0)))
            );
            state.splice(490, 0, 1);
            inserted.set(true);
        });
        s.settle().unwrap();
        assert_eq!(state.anchor().row, 501);
        assert_eq!(state.anchor().key, Some(500));
        assert_eq!(
            shown_rows(&s).into_iter().find(|&(key, _)| key == 500),
            Some((500, -12.0))
        );
        let stats = since(before);
        let reports = s.take_reports();
        let bindings: u64 = reports.iter().map(|r| r.bindings).sum();
        let setups: usize = reports.iter().map(|r| r.setups.len()).sum();
        eprintln!(
            "LIST-ANCHOR-MEASURE splice rows={count}: setups={setups} mounts={} unmounts={} bindings={bindings}",
            stats.mounts, stats.unmounts
        );
        let counts = (setups, stats.mounts, stats.unmounts, bindings);
        if let Some(smaller) = measured.replace(counts) {
            assert_eq!(counts, smaller, "splice work follows the size of the window");
        }
        assert!(bindings < 500, "the splice only binds the retained window");
        s.act("delete the measured row above the viewport", || {
            state.splice(490, 1, 0);
            inserted.set(false);
        });
        s.settle().unwrap();
        assert_eq!(state.anchor().row, 500);
        assert_eq!(
            shown_rows(&s).into_iter().find(|&(key, _)| key == 500),
            Some((500, -12.0))
        );
    }
}

#[test]
fn list_anchor_removing_the_anchor_keeps_the_next_row_in_place() {
    let state = ListState::new(24.0);
    let removed = Signal::new(false);
    let mut s = scenario(move || {
        virtual_each(
            &state,
            move || 1_000 - u64::from(removed.get()),
            move |i| i + u64::from(i >= 500 && removed.get()),
            |r| div().height(24.0).child(crate::text(format!("row {}", r.key()))),
        )
        .height(400.0)
        .into_element()
    });
    s.act("scroll partway into the anchor", || {
        state.scroll_to(Anchor {
            row: 500,
            offset: 12.0,
            ..Anchor::default()
        });
    });
    s.settle().unwrap();
    let next = |s: &Scenario| shown_rows(s).into_iter().find(|&(key, _)| key == 501);
    assert_eq!(next(&s), Some((501, 12.0)));
    s.act("remove the anchor", || {
        removed.set(true);
        state.splice(500, 1, 0);
    });
    s.settle().unwrap();
    assert_eq!(next(&s), Some((501, 12.0)));
}

#[test]
fn list_anchor_reader_scroll_cancels_unused_alignment() {
    let state = ListState::new(24.0);
    let mut s = scenario(move || {
        virtual_each(&state, || 1_000, std::convert::identity, |_| div().height(24.0))
            .height(400.0)
            .into_element()
    });
    for (row, wheel, delta) in [(400, true, 12.0), (400, false, 12.0), (0, true, -12.0)] {
        s.act("centre without an Over layer", || state.scroll_to_row_centred(row));
        s.settle().unwrap();
        assert_eq!(state.peek(|s| s.alignment.is_some()), Some(true));
        s.act("reader scrolls", || {
            let scroll = state.scroll().unwrap();
            let delta = (0, crate::compositor::motion::units(delta));
            if wheel {
                assert_eq!(scroll.wheel(delta), row != 0);
            } else {
                assert!(scroll.add(delta));
            }
        });
        s.settle().unwrap();
        assert_eq!(
            state.peek(|s| s.alignment.is_some()),
            Some(false),
            "row {row}, wheel {wheel}"
        );
    }
}

struct GroupedRows<F>(F);

#[derive(Clone, Copy, Debug, PartialEq)]
enum GroupRow {
    Heading(u64),
    Option(u64),
    Separator(u64),
}

impl GroupRow {
    fn key(self) -> u64 {
        match self {
            Self::Heading(key) | Self::Option(key) | Self::Separator(key) => key,
        }
    }
}

#[derive(Clone, Copy)]
struct GroupData(Signal<Vec<GroupRow>>, Option<GroupEdits>);

#[derive(Clone, Copy)]
struct GroupEdits {
    fault: Signal<Option<u64>>,
    dispose_on: Signal<Option<u64>>,
    list: ListState,
}

impl ListRows for GroupData {
    fn row_count(&self) -> u64 {
        self.0.with(|rows| u64::try_from(rows.len()).unwrap())
    }

    fn item_count(&self) -> usize {
        self.0
            .with(|rows| rows.iter().filter(|row| matches!(row, GroupRow::Option(_))).count())
    }

    fn item_position(&self, index: usize) -> Option<usize> {
        self.0.with(|rows| {
            matches!(rows.get(index)?, GroupRow::Option(_)).then(|| {
                rows[..=index]
                    .iter()
                    .filter(|row| matches!(row, GroupRow::Option(_)))
                    .count()
            })
        })
    }

    fn group_heading(&self, row: u64) -> Option<u64> {
        if let Some(edits) = self.1
            && edits.dispose_on.get() == Some(row)
            && crate::reactive::phase() == crate::reactive::Phase::Render
        {
            edits.list.dispose();
        }
        self.0.with(|rows| {
            let row = usize::try_from(row).ok()?;
            assert!(
                !self
                    .1
                    .is_some_and(|edits| rows.get(row).is_some_and(|r| edits.fault.get() == Some(r.key()))),
                "seeded group lookup failure"
            );
            let at = rows
                .get(..=row)?
                .iter()
                .rposition(|r| !matches!(r, GroupRow::Option(_)))?;
            matches!(rows[at], GroupRow::Heading(_)).then(|| u64::try_from(at).unwrap())
        })
    }
}

fn group_lists(scene: &mut Scenario) -> accesskit::TreeUpdate {
    scene.pipeline_mut().access_update(1.0, "grouped list")
}

struct GroupChanges;

impl accesskit_consumer::TreeChangeHandler for GroupChanges {
    fn node_added(&mut self, _: &accesskit_consumer::NodeRef<'_>) {}
    fn node_updated(&mut self, _: &accesskit_consumer::NodeRef<'_>, _: &accesskit_consumer::NodeRef<'_>) {}
    fn focus_moved(
        &mut self,
        _: Option<&accesskit_consumer::NodeRef<'_>>,
        _: Option<&accesskit_consumer::NodeRef<'_>>,
    ) {
    }
    fn node_removed(&mut self, _: &accesskit_consumer::NodeRef<'_>) {}
}

fn check_group_tree(
    tree: &accesskit_consumer::Tree,
    rows: &[GroupRow],
    renamed: bool,
    fault: Option<u64>,
) -> Map<u64, accesskit_consumer::FullNodeId> {
    use accesskit_consumer::{FilterResult, NodeRef};
    let filter = |node: &NodeRef<'_>| {
        if node.role() == Role::GenericContainer {
            FilterResult::ExcludeNode
        } else {
            FilterResult::Include
        }
    };
    let mut todo = vec![tree.state().root()];
    let mut built = Map::default();
    let mut groups = Vec::new();
    while let Some(node) = todo.pop() {
        todo.extend(node.children());
        if node.role() == Role::Group {
            groups.push(node);
        }
        if let Some(key) = node
            .data()
            .label()
            .and_then(|s| s.strip_prefix("row "))
            .and_then(|s| s.parse::<u64>().ok())
        {
            assert!(built.insert(key, node).is_none());
        }
    }
    let total = rows.iter().filter(|row| matches!(row, GroupRow::Option(_))).count();
    let mut expected = Map::<u64, Vec<_>>::default();
    let mut heading = None;
    let mut rank = 0_usize;
    for &row in rows {
        let key = row.key();
        match row {
            GroupRow::Heading(_) => heading = Some(key),
            GroupRow::Separator(_) => heading = None,
            GroupRow::Option(_) => {
                if let Some(node) = built.get(&key) {
                    assert_eq!(
                        node.filtered_parent(&filter)
                            .is_some_and(|parent| parent.role() == Role::Group),
                        heading.is_some() && fault != Some(key),
                        "row {key}"
                    );
                    assert_eq!(node.data().position_in_set(), Some(rank), "row {key}");
                    assert_eq!(node.size_of_set_from_container(&filter), Some(total), "row {key}");
                }
                rank = rank.saturating_add(1);
            }
        }
        if fault != Some(key)
            && let Some(h) = heading
            && let Some(node) = built.get(&key)
        {
            expected.entry(h).or_default().push(node);
        }
    }
    assert_eq!(groups.len(), expected.len(), "synthetic groups");
    let mut ids = Map::default();
    for (key, members) in expected {
        let label = if renamed && key == 0 {
            "renamed".to_owned()
        } else {
            format!("heading {key}")
        };
        let group = groups
            .iter()
            .find(|g| g.data().label() == Some(&label))
            .unwrap_or_else(|| {
                panic!(
                    "missing {label:?} in {:?}",
                    groups.iter().map(|g| g.data().label()).collect::<Vec<_>>()
                )
            });
        ids.insert(key, group.id());
        assert!(group.data().position_in_set().is_none() && group.data().size_of_set().is_none());
        assert!(group.data().transform().is_none());
        assert_eq!(
            members.first().map(|node| node.data().label()),
            Some(Some(format!("row {key}").as_str()))
        );
        let children: Vec<_> = group.children().collect();
        let parents: Vec<_> = members.iter().map(|node| node.parent().unwrap().id()).collect();
        assert_eq!(
            children.iter().map(|node| node.id()).collect::<Vec<_>>(),
            parents,
            "ordered members"
        );
        let bounds = children
            .iter()
            .filter_map(|node| node.raw_bounds())
            .reduce(|a, b| a.union(b));
        assert_eq!(group.raw_bounds(), bounds);
    }
    ids
}

#[test]
fn list_group_bound_height_refreshes_the_pinned_heading_clip() {
    let rows = Signal::new(
        std::iter::once(GroupRow::Heading(0))
            .chain((1..=100).map(GroupRow::Option))
            .collect::<Vec<_>>(),
    );
    let height = Signal::new(216.0);
    let list = ListState::new(24.0);
    let mut scene = Scenario::measuring(
        move || {
            div()
                .child(
                    virtual_each(
                        &list,
                        GroupData(rows, None),
                        move |i| rows.with(|rows| rows[usize::try_from(i).unwrap()].key()),
                        |row| {
                            let body = div().width(100.0).height(24.0);
                            if row.key() == 0 {
                                body.role(Role::GenericContainer).child(crate::text("heading"))
                            } else {
                                body.role(Role::ListBoxOption)
                            }
                        },
                    )
                    .role(Role::ListBox)
                    .height(move || height.get()),
                )
                .into_element()
        },
        300,
        400,
        1.0,
    )
    .unwrap();
    scene.settle().unwrap();
    scene.act("scroll the heading out of the window", || list.scroll_to_row(60));
    scene.settle().unwrap();
    assert!(!scene.read(|| list.window().contains(&0)));
    assert!(scene.read(|| list.pinned().contains(&0)));

    let mut previous = None;
    for expected in [216.0, 120.0, 216.0] {
        scene.act("set the bound list height", || height.set(expected));
        scene.settle().unwrap();
        let committed = scene.compositor().committed();
        let heading = committed
            .chunks
            .iter()
            .find(|chunk| {
                chunk
                    .display
                    .items
                    .iter()
                    .any(|item| matches!(item, crate::scene::Item::Glyph { .. }))
            })
            .expect("the pinned heading keeps its chunk");
        let heights: Vec<_> = committed
            .properties
            .clip_chain(heading.state.clip)
            .map(|(_, clip)| clip.clip.bounds.height)
            .collect();
        assert_eq!(heights, [expected, expected], "viewport and outer list clips");
        if let Some((id, display)) = &previous {
            assert_eq!(heading.id, *id);
            assert!(
                std::sync::Arc::ptr_eq(&heading.display, display),
                "the heading keeps its recording"
            );
        }
        previous = Some((heading.id, heading.display.clone()));
    }
}

#[test]
fn list_group_seeded_projection_matches_model() {
    crate::testing::run_seeded(4, &[666], |seed| {
        let mut rng = crate::testing::Rng::new(seed);
        let mut model = Vec::new();
        for group in 0..12 {
            let key = 100 * group;
            model.push(GroupRow::Heading(key));
            let size = match group {
                0 => 48,
                1 => 8,
                _ => rng.below(36),
            };
            model.extend((1..=size).map(|i| GroupRow::Option(key + i)));
            model.push(GroupRow::Separator(key + 98));
            model.push(GroupRow::Option(key + 99));
        }
        let rows = Signal::new(model.clone());
        let renamed = Signal::new(false);
        let height = Signal::new(120.0);
        let width = Signal::new(300.0);
        let wrapper_height = Signal::new(330.0);
        let wrapper_overflow = Signal::new(Overflow::Visible);
        let open = Signal::new(true);
        let list = ListState::new(24.0);
        let edits = GroupEdits {
            fault: Signal::new(None),
            dispose_on: Signal::new(None),
            list,
        };
        let moved_row_builds = Rc::new(Cell::new(0_u32));
        let builds = Rc::clone(&moved_row_builds);
        let mut scene = Scenario::measuring(
            move || {
                crate::component::show(
                    move || open.get(),
                    move || {
                        let builds = Rc::clone(&builds);
                        let list_box = virtual_each(
                            &list,
                            GroupData(rows, Some(edits)),
                            move |i| rows.with(|rows| rows[usize::try_from(i).unwrap()].key()),
                            move |row| {
                                let key = row.key();
                                if key == 101 && !crate::engine::forking() {
                                    builds.set(builds.get().saturating_add(1));
                                }
                                let kind = rows.with_untracked(|r| r[usize::try_from(row.index_untracked()).unwrap()]);
                                let root = div().height(24.0).aria_label(format!("row {key}"));
                                match kind {
                                    GroupRow::Heading(_) => {
                                        root.role(Role::GenericContainer).child(text_bound(move || {
                                            if key == 0 && renamed.get() {
                                                "renamed".to_owned()
                                            } else {
                                                format!("heading {key}")
                                            }
                                        }))
                                    }
                                    GroupRow::Option(_) => root.role(Role::ListBoxOption),
                                    GroupRow::Separator(_) => root.role(Role::Splitter),
                                }
                            },
                        )
                        .role(Role::ListBox)
                        .height(move || height.get())
                        .width(move || width.get());
                        div()
                            .height(move || wrapper_height.get())
                            .overflow(move || wrapper_overflow.get())
                            .child(list_box)
                    },
                )
                .into_element()
            },
            300,
            400,
            1.0,
        )
        .unwrap();
        scene.settle().unwrap();
        let mut tree = accesskit_consumer::Tree::new(group_lists(&mut scene), true);
        let mut previous = check_group_tree(&tree, &model, false, None);
        for step in 0..36 {
            let at = rng.below(u64::try_from(model.len()).unwrap());
            if step == 16 {
                scene.resize(300, 360).unwrap();
            }
            if matches!(step, 18 | 22 | 26 | 30) {
                scene.act(format!("group seed {seed}, step {step}, wrapper overflow"), || {
                    wrapper_overflow.set(if step % 8 == 2 {
                        Overflow::Hidden
                    } else {
                        Overflow::Visible
                    });
                });
                scene.settle().unwrap();
            }
            if matches!(step, 19 | 23 | 27 | 31) {
                scene.act(format!("group seed {seed}, step {step}, bound wrapper height"), || {
                    wrapper_height.set(if step % 8 == 3 { 300.0 } else { 330.0 });
                });
                scene.settle().unwrap();
            }
            if step > 12 && step % 9 == 6 {
                scene.act(format!("group seed {seed}, step {step}, bound width"), || {
                    width.set(if step % 2 == 0 { 300.0 } else { 260.0 });
                });
                scene.settle().unwrap();
            }
            if step == 8 {
                scene.act("show both groups at the edit boundary", || list.scroll_to_row(45));
                scene.settle().unwrap();
                tree.update_and_process_changes(group_lists(&mut scene), &mut GroupChanges);
            }
            let before_builds = moved_row_builds.get();
            scene.act(format!("group seed {seed}, step {step}"), || match step % 9 {
                0 => {
                    list.scroll_to_row(if step == 0 { 24 } else { at });
                }
                1 => {
                    renamed.set(true);
                    if step == 1 {
                        edits.fault.set(Some(25));
                    }
                }
                2 => {
                    edits.fault.set(None);
                    list.set_active(Some(at));
                }
                3 => height.set(if step % 2 == 0 { 120.0 } else { 216.0 }),
                4 => {
                    list.splice(0, 0, 2);
                    model.splice(..0, [GroupRow::Heading(10_000 + step), GroupRow::Option(11_000 + step)]);
                    rows.set(model.clone());
                }
                5 => {
                    list.splice(0, 2, 0);
                    model.drain(..2);
                    rows.set(model.clone());
                }
                6 => {
                    list.scroll_to_row(list.anchor().row.saturating_sub(1));
                }
                7 => {
                    list.scroll_to_row(list.anchor().row.saturating_add(5));
                }
                _ => {
                    let next = model.iter().position(|row| *row == GroupRow::Heading(100)).unwrap() + 1;
                    if matches!(model.get(next), Some(GroupRow::Option(_))) {
                        let boundary = model.iter().position(|row| *row == GroupRow::Separator(98)).unwrap();
                        let member = model.remove(next);
                        model.insert(boundary, member);
                        list.splice(u64::try_from(next).unwrap(), 1, 0);
                        list.splice(u64::try_from(boundary).unwrap(), 0, 1);
                        rows.set(model.clone());
                    }
                    list.set_active(None);
                }
            });
            scene.settle().unwrap();
            if step == 8 {
                assert!(before_builds > 0, "the moving row was built before the edit");
                assert_eq!(
                    moved_row_builds.get(),
                    before_builds,
                    "moving the same key keeps its body"
                );
            }
            tree.update_and_process_changes(group_lists(&mut scene), &mut GroupChanges);
            let next = check_group_tree(&tree, &model, step >= 1, (step == 1).then_some(25));
            for (key, id) in &next {
                if let Some(before) = previous.get(key) {
                    assert_eq!(id, before, "identity of heading {key}");
                }
            }
            previous = next;
            if step == 18 {
                scene.pipeline_mut().access_reset();
                let full = group_lists(&mut scene);
                scene.pipeline_mut().access_reset();
                let repeat = group_lists(&mut scene);
                assert_eq!(repeat.nodes, full.nodes, "stable projection order");
                tree = accesskit_consumer::Tree::new(full, true);
                assert_eq!(check_group_tree(&tree, &model, true, None), previous);
            }
        }
        if seed.is_multiple_of(2) {
            let target = if scene.read(|| list.window().contains(&1)) {
                u64::try_from(model.len()).unwrap().saturating_sub(1)
            } else {
                1
            };
            scene.act("dispose from the next far-group lookup", || {
                edits.dispose_on.set(Some(target));
                list.set_active(Some(target));
            });
        } else {
            scene.act("unmount the grouped list", || open.set(false));
        }
        scene.settle().unwrap();
        if seed.is_multiple_of(2) {
            assert!(!scene.read(|| list.is_alive()));
        }
        tree.update_and_process_changes(group_lists(&mut scene), &mut GroupChanges);
        assert!(check_group_tree(&tree, &[], false, None).is_empty());
    });
}

struct ControlledGroups {
    mode: Signal<u8>,
    list: ListState,
}

impl ListRows for ControlledGroups {
    fn row_count(&self) -> u64 {
        1_000
    }

    fn item_position(&self, row: usize) -> Option<usize> {
        (!row.is_multiple_of(3)).then(|| row.saturating_sub(row / 3))
    }

    fn group_heading(&self, row: u64) -> Option<u64> {
        match (self.mode.get(), row) {
            (1, 1) => panic!("group read"),
            (2, 1) => return None,
            (3, 0) if self.list.peek(|s| s.pins.active()) != Some(Some(998)) => self.list.set_active(Some(998)),
            _ => {}
        }
        Some(row.saturating_sub(row % 3))
    }
}

#[test]
fn list_group_recovers_from_panics_late_faults_and_reentry() {
    let list = ListState::new(24.0);
    let mode = Signal::new(0);
    let mut s = scenario(move || {
        virtual_each(
            &list,
            ControlledGroups { mode, list },
            |i| i,
            |r| {
                let key = r.key();
                let row = div().height(24.0).aria_label(format!("row {key}"));
                if key.is_multiple_of(3) {
                    row.role(Role::GenericContainer)
                        .child(crate::text(format!("heading {key}")))
                } else {
                    row.role(Role::ListBoxOption)
                }
            },
        )
        .height(120.0)
        .role(Role::ListBox)
        .into_element()
    });
    let grouped = |s: &mut Scenario, key| {
        let tree = s.pipeline_mut().access_tree(1.0, "controlled groups");
        let row = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(&format!("row {key}")))
            .unwrap()
            .0;
        let wrapper = tree.nodes.iter().find(|(_, n)| n.children().contains(&row)).unwrap().0;
        tree.nodes
            .iter()
            .any(|(_, n)| n.role() == Role::Group && n.children().contains(&wrapper))
    };
    assert!(grouped(&mut s, 2));
    for state in [1, 0, 2, 0, 3] {
        s.act("change the group reader", || mode.set(state));
        s.settle().unwrap();
        assert_eq!(grouped(&mut s, 1), !matches!(state, 1 | 2));
        assert_eq!(grouped(&mut s, 2), state != 2, "a failed read affects only its row");
    }
    assert!(grouped(&mut s, 998));
    assert!(s.read(|| list.pinned().contains(&996)));
    s.act("warm a window away from the heading", || {
        list.set_prefetch(0.0);
        list.scroll_to_row(500);
    });
    s.settle().unwrap();
    s.act("the first window row fails its group read", || {
        mode.set(1);
        list.scroll().unwrap().set_reach((0.0, 0.0));
        list.scroll_to_row(1);
    });
    s.settle().unwrap();
    assert_eq!(s.read(|| list.window().start), 1);
    assert!(!grouped(&mut s, 1));
    assert!(grouped(&mut s, 2));
    assert!(s.read(|| list.pinned().contains(&0)));
}

struct DisposeOnGroupRead(ListState);

impl ListRows for DisposeOnGroupRead {
    fn row_count(&self) -> u64 {
        1_100_000
    }

    fn item_position(&self, row: usize) -> Option<usize> {
        (row != 0).then_some(row)
    }

    fn group_heading(&self, row: u64) -> Option<u64> {
        if row == 900 && crate::reactive::phase() == crate::reactive::Phase::Render {
            self.0.dispose();
        }
        Some(0)
    }
}

#[test]
fn list_group_disposal_during_planning_retires_published_groups() {
    let list = ListState::new(24.0);
    let mut scene = scenario(move || {
        virtual_each(
            &list,
            DisposeOnGroupRead(list),
            |i| i,
            |row| {
                let d = div().height(24.0);
                if row.key() == 0 {
                    d.role(Role::GenericContainer).child(crate::text("Heading"))
                } else {
                    d.role(Role::ListBoxOption)
                }
            },
        )
        .role(Role::ListBox)
        .height(120.0)
        .into_element()
    });
    let update = group_lists(&mut scene);
    assert!(update.nodes.iter().any(|(_, n)| n.role() == Role::Group));
    let mut tree = accesskit_consumer::Tree::new(update, true);
    scene.act("plan a far active row that disposes the list", || {
        list.set_active(Some(900))
    });
    scene.settle().unwrap();
    assert!(!scene.read(|| list.is_alive()));
    tree.update_and_process_changes(group_lists(&mut scene), &mut GroupChanges);
    assert!(check_group_tree(&tree, &[], false, None).is_empty());
}

#[test]
fn list_group_nested_lists_in_a_layer_keep_their_own_groups() {
    let outer = ListState::new(64.0);
    let inner = ListState::new(16.0);
    let hidden = Signal::new(false);
    let model = Signal::new(vec![GroupRow::Heading(0), GroupRow::Option(1)]);
    let mut scene = scenario(move || {
        div()
            .child(crate::deferred(
                crate::Positioning::At { x: 10.0, y: 10.0 },
                div().width(200.0).aria_hidden(move || hidden.get()).child(
                    virtual_each(
                        &outer,
                        GroupData(model, None),
                        |i| i,
                        move |outer_row| {
                            let row = div().height(64.0);
                            if outer_row.key() == 0 {
                                return row.role(Role::GenericContainer).child(crate::text("Outer"));
                            }
                            row.role(Role::ListBoxOption).aria_label("outer option").child(
                                virtual_each(
                                    &inner,
                                    GroupData(model, None),
                                    |i| i,
                                    |inner_row| {
                                        let row = div().height(16.0);
                                        if inner_row.key() == 0 {
                                            row.role(Role::GenericContainer).child(crate::text("Inner"))
                                        } else {
                                            row.role(Role::ListBoxOption).aria_label("inner option")
                                        }
                                    },
                                )
                                .role(Role::ListBox)
                                .height(40.0),
                            )
                        },
                    )
                    .role(Role::ListBox)
                    .height(144.0),
                ),
            ))
            .into_element()
    });
    for hide in [false, true, false] {
        scene.act("change the group's ancestor visibility", || hidden.set(hide));
        scene.settle().unwrap();
        let update = scene.pipeline_mut().access_tree(1.0, "nested groups");
        let groups: Vec<_> = update.nodes.iter().filter(|(_, n)| n.role() == Role::Group).collect();
        assert_eq!(groups.len(), if hide { 0 } else { 2 });
        for (_, group) in groups {
            let name = group.label().unwrap();
            let option = update
                .nodes
                .iter()
                .find(|(_, n)| {
                    n.label()
                        == Some(if name == "Outer" {
                            "outer option"
                        } else {
                            "inner option"
                        })
                })
                .unwrap()
                .0;
            let wrapper = update
                .nodes
                .iter()
                .find(|(_, n)| n.children().contains(&option))
                .unwrap()
                .0;
            assert!(group.children().contains(&wrapper));
        }
    }
}

impl<F: Fn() -> u64> ListRows for GroupedRows<F> {
    fn row_count(&self) -> u64 {
        self.0().saturating_add(1)
    }

    fn item_count(&self) -> usize {
        usize::try_from(self.0()).unwrap()
    }

    fn item_position(&self, index: usize) -> Option<usize> {
        (index != 0).then_some(index)
    }
}

/// Read the actual AccessKit options, keyed by their label, including rows
/// outside the clip. The cold scene below supplies ranks directly from data.
fn option_positions(s: &mut Scenario) -> Vec<(String, Option<usize>, Option<usize>)> {
    options_in(s.pipeline_mut().access_tree(1.0, "page"))
}

fn options_in(tree: accesskit::TreeUpdate) -> Vec<(String, Option<usize>, Option<usize>)> {
    tree.nodes
        .into_iter()
        .filter(|(_, n)| n.role() == AccessRole::ListBoxOption)
        .map(|(_, n)| (n.label().unwrap().to_owned(), n.position_in_set(), n.size_of_set()))
        .collect()
}

#[test]
fn list_anchor_dormant_options_wake_with_full_set_positions() {
    for count in [10_000, 1_000_000] {
        let open = Signal::new(false);
        let state = ListState::new(24.0);
        let mut s = scenario(move || {
            virtual_each_in(
                &state,
                GroupedRows(move || count),
                std::convert::identity,
                |r| {
                    div()
                        .height(24.0)
                        .role(if r.key() == 0 {
                            Role::Heading
                        } else {
                            Role::ListBoxOption
                        })
                        .aria_label(format!("row {}", r.key()))
                },
                |v| v.role(Role::ListBox).dormant(move || !open.get()),
            )
            .height(400.0)
            .into_element()
        });
        let before = structure_stats();
        s.take_reports();
        s.act("wake the existing list", || open.set(true));
        s.settle().unwrap();
        let options = option_positions(&mut s);
        assert!(options.contains(&("row 1".to_owned(), Some(0), usize::try_from(count).ok())));
        let sizes = since(before);
        let reports = s.take_reports();
        let bindings: u64 = reports.iter().map(|r| r.bindings).sum();
        let setups: usize = reports.iter().map(|r| r.setups.len()).sum();
        eprintln!(
            "LIST-ANCHOR-MEASURE wake rows={count}: setups={setups} mounts={} unmounts={} bindings={bindings}",
            sizes.mounts, sizes.unmounts
        );
        assert_eq!((setups, sizes.mounts, sizes.unmounts, bindings), (0, 0, 0, 1));
    }
}

#[test]
fn list_anchor_seeded_splice_and_wake() {
    crate::testing::run_seeded(3, &[], |seed| {
        let mut rng = crate::testing::Rng::new(seed);
        let rows = Signal::new((0..160_u64).collect::<Vec<_>>());
        let open = Signal::new(true);
        let list = ListState::new(24.0);
        let mut s = scenario(move || {
            virtual_each_in(
                &list,
                GroupedRows(move || rows.with(|r| u64::try_from(r.len() - 1).unwrap())),
                move |i| rows.with(|r| r[usize::try_from(i).unwrap()]),
                |r| {
                    let key = r.key();
                    div()
                        .height(if key >= 160 { 48.0 } else { 24.0 })
                        .role(if key == 0 { Role::Heading } else { Role::ListBoxOption })
                        .aria_label(format!("row {key}"))
                        .child(crate::text(format!("row {key}")))
                },
                |v| v.role(Role::ListBox).dormant(move || !open.get()),
            )
            .height(400.0)
            .into_element()
        });
        s.act("find the anchor", || list.scroll_to_row(90));
        s.settle().unwrap();
        let top = |s: &Scenario| shown_rows(s).into_iter().find(|&(key, _)| key == 90).unwrap().1;
        for step in 0..8_u64 {
            let at = usize::try_from(76 + rng.below(10)).unwrap();
            let insert = step % 2 == 0;
            let dy = if insert { 6.0 } else { -6.0 };
            let expected = top(&s) - dy;
            s.act(format!("seed {seed}, step {step}: scroll and splice"), || {
                assert!(list.scroll().unwrap().wheel((0, crate::compositor::motion::units(dy))));
                list.splice(u64::try_from(at).unwrap(), u64::from(!insert), u64::from(insert));
                rows.update(|rows| {
                    if insert {
                        rows.insert(at, 160 + step);
                    } else {
                        rows.remove(at);
                    }
                });
            });
            s.settle().unwrap();
            assert_eq!(top(&s), expected, "seed {seed}, step {step}");
            if rng.below(2) == 0 {
                s.act("sleep", || open.set(false));
                s.settle().unwrap();
                assert!(option_positions(&mut s).is_empty());
                s.act("wake", || open.set(true));
                s.settle().unwrap();
            }
            let cold = rows.with_untracked(|keys| {
                let size = keys.len() - 1;
                div()
                    .role(Role::ListBox)
                    .children(keys.iter().skip(1).enumerate().map(|(index, key)| {
                        div()
                            .role(Role::ListBoxOption)
                            .aria_label(format!("row {key}"))
                            .aria_pos_in_set(index + 1, size)
                    }))
            });
            let mut fonts = crate::text::TextSystem::new();
            let frame = crate::layout::layout(
                &cold.into_element(),
                300.0,
                400.0,
                &crate::layout::UiState::default(),
                &mut crate::motion::Motion::default(),
                &mut fonts,
            );
            let oracle = options_in(crate::access::tree(&frame, None, 1.0, "cold", &mut fonts));
            let options = option_positions(&mut s);
            assert!(!options.is_empty());
            assert!(
                options.iter().all(|option| oracle.contains(option)),
                "seed {seed}, step {step}: {options:?}"
            );
            assert_eq!(list_outputs::worklist::visits(&mut s), 0, "idle after splice {step}");
        }
    });
}

fn aligned_list(
    rows: u64,
    row: u64,
    height: impl Fn(u64) -> f32 + Copy + 'static,
    reduced: bool,
    published_views: impl Into<Option<u32>>,
) -> (Scenario, ListState, Signal<bool>, crate::NodeRef) {
    aligned_list_at(rows, row, height, reduced, published_views, (138.0, 1.0))
}

fn aligned_list_at(
    rows: u64,
    row: u64,
    height: impl Fn(u64) -> f32 + Copy + 'static,
    reduced: bool,
    published_views: impl Into<Option<u32>>,
    (middle, scale): (f32, f32),
) -> (Scenario, ListState, Signal<bool>, crate::NodeRef) {
    aligned_list_fixture(
        rows,
        row,
        height,
        reduced,
        published_views,
        (middle, scale),
        OpeningFixture::Regular,
    )
}

#[derive(Clone, Copy)]
enum OpeningFixture {
    Regular,
    LowerEdge,
    Wrapping { trigger_width: f32 },
    BrokenOwner,
    Prepared(u64),
    Overlays(OpeningOverlays),
}

#[derive(Clone, Copy)]
struct OpeningOverlays {
    heights: Signal<(f32, f32)>,
    top: Signal<Option<crate::NodeRef>>,
    bottom: crate::NodeRef,
    padding: f32,
    inset_fraction: f32,
    inset_px: f32,
    wrapper: Option<crate::NodeRef>,
}

impl OpeningOverlays {
    fn new(heights: (f32, f32)) -> Self {
        Self {
            heights: Signal::new(heights),
            top: Signal::new(Some(crate::NodeRef::new())),
            bottom: crate::NodeRef::new(),
            padding: 0.0,
            inset_fraction: 0.0,
            inset_px: 0.0,
            wrapper: None,
        }
    }
}

#[derive(Clone, Copy)]
struct AlignedOpening {
    state: ListState,
    open: Signal<bool>,
    part: crate::NodeRef,
    value: crate::NodeRef,
    row: u64,
}

impl AlignedOpening {
    fn new(row: u64) -> Self {
        let state = ListState::new(24.0);
        state.fit_rows(Some(600.0));
        state.hide_scrollbar(true);
        Self {
            state,
            open: Signal::new(false),
            part: crate::NodeRef::new(),
            value: crate::NodeRef::new(),
            row,
        }
    }

    fn start(self) {
        self.state.set_active(Some(self.row));
        self.state.scroll_to_row_centred(self.row);
        self.open.set(true);
    }

    fn trigger(
        self,
        rows: u64,
        height: impl Fn(u64) -> f32 + Copy + 'static,
        middle: f32,
        fixture: OpeningFixture,
    ) -> Div {
        let Self {
            state,
            open,
            part,
            value,
            row,
        } = self;
        let width = match fixture {
            OpeningFixture::Wrapping { trigger_width } => trigger_width,
            _ => 100.0,
        };
        let content = move || {
            let over = crate::Positioning::Over {
                part,
                anchor_part: value,
                direction: crate::Direction::Ltr,
                min_height: 48.0,
            };
            let list = virtual_each_in(
                &state,
                move || rows,
                std::convert::identity,
                move |r| {
                    if matches!(fixture, OpeningFixture::Wrapping { .. }) && r.key() != row {
                        return div().child(crate::text("words wrap inside the narrower viewport"));
                    }
                    div()
                        .height(height(r.key()))
                        .justify_content(crate::Justify::Center)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .child(
                            div()
                                .height(16.0)
                                .named("selected-part")
                                .node_ref((r.key() == row).then_some(part)),
                        )
                },
                |viewport| {
                    if let OpeningFixture::Overlays(overlays) = fixture {
                        viewport.padding(overlays.padding)
                    } else {
                        viewport.padding(6.0)
                    }
                },
            )
            .width(140.0);
            let list = if let OpeningFixture::Overlays(overlays) = fixture {
                use crate::layout::engine::{Anchor, Edge, Offset};

                let offset = Offset {
                    fraction: crate::layout::engine::Fraction::new(overlays.inset_fraction),
                    px: crate::layout::engine::Px::new(overlays.inset_px),
                };
                crate::column(|lay| {
                    lay.fit(1.0, list);
                    lay.overlay(
                        Anchor {
                            y: Edge::Start(offset),
                            ..Anchor::FILL
                        },
                        div()
                            .node_ref(move || overlays.top.get())
                            .height(move || overlays.heights.get().0),
                    );
                    lay.overlay(
                        Anchor {
                            y: Edge::End(offset),
                            ..Anchor::FILL
                        },
                        div().node_ref(overlays.bottom).height(move || overlays.heights.get().1),
                    );
                })
                .node_ref(overlays.wrapper)
            } else {
                list
            };
            if matches!(fixture, OpeningFixture::Prepared(_)) {
                crate::deferred_at(
                    move || {
                        if open.get() {
                            over
                        } else {
                            crate::Positioning::Anchored {
                                side: crate::Side::Bottom,
                                align: crate::SideAlign::Start,
                                offset: 0.0,
                                match_width: false,
                                fit_height: false,
                            }
                        }
                    },
                    list.dormant(move || !open.get()),
                )
            } else {
                crate::deferred(over, list)
            }
        };
        let trigger = div()
            .position(Position::Absolute)
            .top(middle - 12.0)
            .left(60.0)
            .width(width)
            .height(24.0)
            .node_ref(value)
            .child(crate::text("trigger"));
        if matches!(fixture, OpeningFixture::Prepared(_)) {
            trigger.child(content())
        } else {
            trigger.child(crate::component::show(move || open.get(), content))
        }
    }
}

fn aligned_list_fixture(
    rows: u64,
    row: u64,
    height: impl Fn(u64) -> f32 + Copy + 'static,
    reduced: bool,
    published_views: impl Into<Option<u32>>,
    (middle, scale): (f32, f32),
    fixture: OpeningFixture,
) -> (Scenario, ListState, Signal<bool>, crate::NodeRef) {
    let opening = AlignedOpening::new(row);
    let AlignedOpening { state, open, part, .. } = opening;
    let mut s = Scenario::measuring(
        move || div().child(opening.trigger(rows, height, middle, fixture)),
        300,
        300,
        scale,
    )
    .unwrap();
    s.pipeline_mut().motion().set_reduced(reduced);
    s.frame("closed").unwrap();
    if let OpeningFixture::Prepared(prepared) = fixture {
        s.act("prepare the dormant window", || {
            state.set_active(Some(prepared));
            state.scroll_to_row_centred(prepared);
        });
        s.settle().unwrap();
    }
    let before = structure_stats();
    s.take_reports();
    let publications = Rc::new(Cell::new(0_u32));
    let observed = Rc::clone(&publications);
    s.act("centre before building the layer", || {
        crate::watch(
            move || state.view(),
            move |_, _| {
                observed.set(observed.get().saturating_add(1));
            },
        );
        if matches!(fixture, OpeningFixture::BrokenOwner) {
            state.scroll().unwrap().set_owner(NeverEnough(state));
        }
        opening.start();
    });
    s.frame("open frame 0").unwrap();
    let y = part_centre(&s, part);
    let expected = if matches!(fixture, OpeningFixture::LowerEdge) {
        260.0
    } else {
        middle
    };
    let local = s.read(|| state.scroll().unwrap().offset().1);
    let ulp = if local >= 4_194_304.0 {
        local.next_up() - local
    } else {
        0.0
    };
    assert!(
        (y - expected).abs() < scale.recip() + ulp,
        "part centre at {y}, expected {expected}; viewport y {}, local scroll {}",
        s.read(|| state.scroll().unwrap().layout().unwrap().bounds.y),
        local
    );
    let stats = since(before);
    let reports = s.take_reports();
    let setups: usize = reports.iter().map(|r| r.setups.len()).sum();
    let bindings: u64 = reports.iter().map(|r| r.bindings).sum();
    let passes = s.over_alignment_rebuilds().saturating_add(1);
    let built = state.peek(|s| s.built.keys.len()).unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(stats.unmounts, 0, "the opening window should cover alignment");
    assert!(passes <= 3);
    eprintln!(
        "LIST-ANCHOR-MEASURE open rows={rows} row={row}: built={built} passes={passes} setups={setups} mounts={} unmounts={} bindings={bindings} published_views={}",
        stats.mounts,
        stats.unmounts,
        publications.get()
    );
    if let Some(published_views) = published_views.into() {
        assert_eq!(stats.unmounts, 0, "the opening window should cover alignment");
        assert_eq!(publications.get(), published_views);
    }
    assert!(
        reports.iter().all(|r| r.late.is_empty()),
        "{:?}",
        reports.iter().flat_map(|r| &r.late).collect::<Vec<_>>()
    );
    (s, state, open, part)
}

#[derive(Clone, Copy)]
enum OpeningRows {
    Tall,
    Short,
    ShortThenZero,
}

impl OpeningRows {
    fn height(self, row: u64, k: u64) -> f32 {
        match (self, row.checked_sub(k)) {
            (_, Some(0)) => 24.0,
            (Self::Short, Some(1..=150)) | (Self::ShortThenZero, Some(1..=39)) => 2.0,
            (Self::ShortThenZero, Some(40..=200)) => 0.0,
            _ => 48.0,
        }
    }
}

const OPENING_ROWS: u64 = 10_000;

fn aligned_batch(lists: &[(AlignedOpening, OpeningRows)], initial: usize) -> Scenario {
    let view = lists.to_vec();
    let mut s = Scenario::measuring(
        move || {
            view.iter().copied().fold(div(), |root, (list, rows)| {
                root.child(list.trigger(
                    OPENING_ROWS,
                    move |k| rows.height(list.row, k),
                    138.0,
                    OpeningFixture::Regular,
                ))
            })
        },
        300,
        300,
        1.0,
    )
    .unwrap();
    s.frame("closed").unwrap();
    s.take_reports();
    let first = lists.first().unwrap().0;
    let from_hook: Vec<_> = lists.iter().skip(initial).map(|(list, _)| *list).collect();
    s.act("open initial lists", || {
        crate::watch(
            move || first.state.view(),
            move |_, _| {
                for list in &from_hook {
                    if !list.open.get_untracked() {
                        list.start();
                    }
                }
            },
        );
        for (list, _) in lists.iter().take(initial) {
            list.start();
        }
    });
    s.frame("all aligned on frame 0").unwrap();
    s
}

#[test]
fn list_anchor_layout_hook_opens_a_second_list_with_its_own_budget() {
    let first = AlignedOpening::new(9_000);
    let second = AlignedOpening::new(9_000);
    let mut s = aligned_batch(&[(first, OpeningRows::ShortThenZero), (second, OpeningRows::Short)], 1);
    let second_top = second.state.scroll().unwrap().layout().unwrap().bounds.y;
    assert_eq!(second_top, 10.0, "the second list can measure enough room above");
    assert_eq!(s.over_alignment_round_fault(), None);
    assert_eq!(s.over_alignment_rebuilds(), 3);
    assert_eq!(s.take_reports().len(), 1);
    assert_aligned(&s, first.part);
    assert_aligned(&s, second.part);
}

#[test]
fn list_anchor_seeded_batch_opens_from_an_action_and_from_layout() {
    crate::testing::run_seeded(6, &[], |seed| {
        let mut rng = crate::testing::Rng::new(seed);
        let count = usize::try_from(rng.below(4)).unwrap().saturating_add(2);
        let mut lists = Vec::with_capacity(count);
        lists.push((
            AlignedOpening::new(8_500_u64.saturating_add(rng.below(500))),
            OpeningRows::ShortThenZero,
        ));
        for _ in 1..count {
            let run = [OpeningRows::Short, OpeningRows::ShortThenZero, OpeningRows::Tall];
            let rows = *run.get(usize::try_from(rng.below(3)).unwrap()).unwrap();
            lists.push((AlignedOpening::new(8_500_u64.saturating_add(rng.below(500))), rows));
        }
        let initial = usize::try_from(rng.below(u64::try_from(count.saturating_sub(1)).unwrap()))
            .unwrap()
            .saturating_add(1);
        let mut s = aligned_batch(&lists, initial);
        assert_eq!(s.take_reports().len(), 1);
        assert_eq!(s.over_alignment_round_fault(), None, "seed {seed}");
        assert!(usize::from(s.over_alignment_rebuilds()) <= count.saturating_mul(2));
        for (list, rows) in lists {
            assert_aligned(&s, list.part);
            let expected = expected_open_viewport(OPENING_ROWS, list.row, |k| rows.height(list.row, k));
            let bounds = list.state.scroll().unwrap().layout().unwrap().bounds;
            assert_eq!(
                (f64::from(bounds.y), f64::from(bounds.height)),
                expected,
                "seed {seed}, row {}",
                list.row
            );
        }
    });
}

fn check_broken_over(
    fault: crate::layout::OverFault,
    exercise: impl Fn(Option<crate::layout::OverFault>),
    oracle: &str,
) {
    exercise(None);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| exercise(Some(fault))));
    assert!(outcome.is_err(), "the Over referee accepted a broken variant");
    let Err(err) = outcome else { return };
    let why = err
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| err.downcast_ref::<&str>().copied())
        .unwrap_or_default();
    assert!(why.contains(oracle) || why.contains("differs from a cold one"), "{why}");
}

fn over_fault_scenario(fault: Option<crate::layout::OverFault>, rows: OpeningRows) -> (Scenario, AlignedOpening) {
    let list = AlignedOpening::new(9_000);
    let mut s = Scenario::measuring(
        move || {
            div().child(list.trigger(
                OPENING_ROWS,
                move |k| rows.height(list.row, k),
                138.0,
                OpeningFixture::Regular,
            ))
        },
        300,
        300,
        1.0,
    )
    .unwrap();
    s.frame("closed").unwrap();
    s.set_over_fault(fault);
    s.act("open", || list.start());
    s.frame("frame 0").unwrap();
    (s, list)
}

#[test]
fn list_anchor_referee_catches_over_writing_pixels() {
    check_broken_over(
        crate::layout::OverFault::WritesPixels,
        |fault| {
            let (s, list) = over_fault_scenario(fault, OpeningRows::Tall);
            assert!((part_centre(&s, list.part) - 138.0).abs() < 1.0, "owned Over centre");
        },
        "owned Over centre",
    );
}

#[test]
fn list_anchor_referee_catches_over_realigning_after_reader_scroll() {
    check_broken_over(
        crate::layout::OverFault::Realigns,
        |fault| {
            let (mut s, list) = over_fault_scenario(None, OpeningRows::Tall);
            assert_aligned(&s, list.part);
            s.set_over_fault(fault);
            s.hover(75.0, 138.0);
            assert!(s.wheel(24.0));
            s.frame("after reader scroll").unwrap();
            assert!(
                (part_centre(&s, list.part) - 114.0).abs() < 1.0,
                "reader scroll must persist"
            );
        },
        "reader scroll must persist",
    );
}

#[test]
fn list_anchor_referee_catches_over_deferring_widening() {
    check_broken_over(
        crate::layout::OverFault::DefersRebuild,
        |fault| {
            let (s, list) = over_fault_scenario(fault, OpeningRows::Short);
            // A layout frame 0 left unpublished (its last permitted pass
            // publishes nothing, D432) is a top it did not reach either.
            let top = list.state.scroll().unwrap().layout().map(|l| l.bounds.y);
            assert_eq!(top, Some(10.0), "owned Over top on frame 0");
            assert_aligned(&s, list.part);
        },
        "owned Over top on frame 0",
    );
}

struct NeverEnough(ListState);

impl crate::scroll::ScrollOwner for NeverEnough {
    fn alignment_overlays(&self) -> (Option<crate::NodeRef>, Option<crate::NodeRef>) {
        self.0.alignment_overlays()
    }

    fn overlay_insets(&self, part: crate::scroll::PartAt, y: f32, depths: (f32, f32)) -> (f32, f32) {
        self.0.overlay_insets(part, y, depths)
    }

    fn room(&self) -> Option<crate::scroll::Room> {
        self.0.room()
    }

    fn opening(&self) -> Option<crate::scroll::OverOpening> {
        self.0.opening()
    }

    fn fill(
        &self,
        part: crate::scroll::PartAt,
        needs: (f64, f64),
        available: f64,
        depths: (f32, f32),
        height: &dyn Fn(usize) -> Option<f32>,
        rebuilds: u8,
    ) -> Option<crate::scroll::Fill> {
        let mut measured = self.0.fill(part, needs, available, depths, height, rebuilds)?;
        measured.more = (1, 0);
        Some(measured)
    }

    fn align(&self, part: crate::scroll::PartAt, y: f32, room: crate::scroll::Room) {
        self.0.align(part, y, room);
    }

    fn extend_alignment_window(&self, part: crate::scroll::PartAt, width: f32, more: (u64, u64)) {
        self.0.extend_alignment_window(part, width, more);
    }
}

#[test]
fn list_anchor_alignment_round_cap_recovers_from_a_broken_owner() {
    let (s, state, _, part) = aligned_list_fixture(
        10_000,
        9_000,
        |_| 24.0,
        false,
        None,
        (138.0, 1.0),
        OpeningFixture::BrokenOwner,
    );
    assert_eq!(s.over_alignment_rebuilds(), 2);
    assert_eq!(
        s.over_alignment_round_fault(),
        Some(state.scroll().unwrap().layout().unwrap().id)
    );
    assert_eq!(state.anchor(), frame_anchor(&s, 10_000, |_| 24.0));
    assert_aligned(&s, part);
}

#[test]
fn list_anchor_alignment_measures_wrapping_rows_at_the_final_width() {
    let open = |trigger_width| {
        aligned_list_fixture(
            10_000,
            9_000,
            |_| 24.0,
            false,
            None,
            (138.0, 1.0),
            OpeningFixture::Wrapping { trigger_width },
        )
    };
    let (_, state, _, _) = open(100.0);
    let narrow = state.scroll().unwrap().layout().unwrap();
    let (_, state, _, _) = open(210.0);
    let wide = state.scroll().unwrap().layout().unwrap();
    assert!(wide.bounds.width > narrow.bounds.width);
    assert!(wide.children[0].bounds.height < narrow.children[0].bounds.height);
}

#[test]
fn list_anchor_lower_edge_reads_measured_room_for_the_minimum_height() {
    let (_, state, _, _) = aligned_list_fixture(
        10_000,
        0,
        |k| if k == 0 { 24.0 } else { 2.0 },
        false,
        None,
        (270.0, 1.0),
        OpeningFixture::LowerEdge,
    );
    let viewport = state.scroll().unwrap().layout().unwrap().bounds;
    assert_eq!((viewport.y, viewport.height), (242.0, 48.0));
}

#[test]
fn list_anchor_short_run_before_deep_row_aligns_on_open_frame_zero() {
    let row = 9_000;
    let height = move |k| match k {
        k if k == row => 24.0,
        k if (row - 150..row).contains(&k) => 2.0,
        _ => 48.0,
    };
    for rows in [10_000, 1_000_000] {
        let (s, _, _, _) = aligned_list(rows, row, height, false, None);
        assert_eq!(s.over_alignment_rebuilds(), 1);
    }
}

#[test]
fn list_anchor_forty_short_rows_then_tall_rows_align_on_frame_zero() {
    let row = 9_000;
    aligned_list(
        10_000,
        row,
        |k| {
            if (8_960..9_000).contains(&k) {
                2.0
            } else if k == 9_000 {
                24.0
            } else {
                48.0
            }
        },
        false,
        None,
    );
}

#[test]
fn list_anchor_second_extension_spends_only_remaining_counted_pixels() {
    let (s, state, _, part) = aligned_list(
        1_000_000,
        9_000,
        |k| match k {
            8_800..8_961 => 0.0,
            8_961..9_000 => 2.0,
            9_000 => 24.0,
            _ => 48.0,
        },
        false,
        None,
    );
    assert_eq!(s.over_alignment_rebuilds(), 2);
    let (window, room) = state.peek(|s| (s.window, s.aligned.unwrap().room)).unwrap();
    assert!(window.last - window.first <= 78 + 110);
    assert_eq!(room.up, crate::scroll::Reach::Capped);
    assert_aligned(&s, part);
}

#[test]
fn list_anchor_real_short_prefix_uses_the_measured_start() {
    let (s, state, _, part) = aligned_list(10_000, 3, |k| if k < 3 { 2.0 } else { 24.0 }, false, None);
    assert_aligned(&s, part);
    assert_eq!(state.scroll().unwrap().offset().1, 0.0);
    let root = s.last().layers.last().unwrap().root;
    assert_eq!(s.last().node(root).unwrap().bounds(OUTSIDE).y, 114.0);
}

#[test]
fn list_anchor_zero_height_runs_align_on_frame_zero() {
    for above in [true, false] {
        let (s, state, _, part) = aligned_list(
            10_000,
            5_000,
            move |k| {
                if (above && k < 5_000) || (!above && k > 5_000) {
                    0.0
                } else {
                    24.0
                }
            },
            false,
            None,
        );
        assert_aligned(&s, part);
        let scroller = state.scroll().unwrap().layout().unwrap();
        assert_eq!(scroller.bounds.height, if above { 170.0 } else { 146.0 });
        let room = state.peek(|s| s.aligned.unwrap().room).unwrap();
        assert_eq!(if above { room.up } else { room.down }, crate::scroll::Reach::Capped);
    }
}

#[test]
fn list_anchor_tall_row_beyond_the_short_run_aligns_on_frame_zero() {
    let (s, _, _, part) = aligned_list(
        10_000,
        9_000,
        |k| match k {
            8_940 => 10_000.0,
            8_941..9_000 => 2.0,
            9_000 => 24.0,
            _ => 48.0,
        },
        false,
        None,
    );
    assert_aligned(&s, part);
}

#[test]
fn list_anchor_enough_room_after_a_very_tall_row_preserves_the_trigger_centre() {
    // Past 2^24 px, where an f32 offset steps by 2 px, and with the rows
    // around it inside the layout domain's 2^25 px (D462).
    let height = |k| if k == 8_999 { 33_000_000.0 } else { 24.0 };
    let (s, state, _, _) = aligned_list_at(10_000, 9_000, height, false, None, (139.0, 1.0));
    assert_eq!(state.anchor(), frame_anchor(&s, 10_000, height));
    assert!(state.scroll().unwrap().offset().1 >= 33_000_000.0);
}

#[test]
fn list_anchor_alignment_below_the_local_extent_boundary() {
    for scale in [1.0, 0.75, 2.0] {
        let (_, state, _, _) = aligned_list_at(
            10_000,
            9_000,
            |k| match k {
                8_999 => 4_160_000.0,
                9_000 => 24.25,
                _ => 24.0,
            },
            false,
            None,
            (138.25, scale),
        );
        let local = state.scroll().unwrap().offset().1;
        assert!((4_193_000.0..4_194_304.0).contains(&local));
        let window = state.peek(|s| s.window).unwrap();
        let row_top = 4_160_006.0
            + crate::convert::i64_to_f64(window.top) / 64.0
            + crate::convert::u64_to_f64(8_999 - window.first) * 24.0;
        let want = crate::convert::f64_to_f32(row_top + 12.125 - 128.25);
        assert_eq!(local, want);
        // Rounding the unscrolled centre first changes the offset even
        // though the exact offset itself fits the supported coordinate.
        let broken = crate::convert::f64_to_f32(row_top) + 12.125 - 128.25;
        assert_ne!(broken, want);
    }
}

#[test]
fn list_anchor_alignment_between_device_scroll_offsets() {
    aligned_list_at(10_000, 9_000, |_| 24.0, false, None, (138.0, 0.75));
}

#[test]
fn list_coords_item_alignment_uses_the_same_screen_position_after_a_fresh_rebase() {
    for scale in [1.0_f32, 0.75, 2.0] {
        let open = |fixture| {
            let (s, _, _, part) = aligned_list_fixture(10_000, 9_000, |_| 24.0, false, None, (138.0, scale), fixture);
            part_centre(&s, part)
        };
        assert!((open(OpeningFixture::Regular) - open(OpeningFixture::Prepared(9_000))).abs() < scale.recip());
    }
}

#[test]
fn list_anchor_tall_row_offset_has_no_representable_position_within_tolerance() {
    // D255 classifies this preceding row as Enough and uses the 10 px margin.
    // The selected row's centre is 12 px in and the viewport has 6 px padding.
    let required = 33_554_432.0_f64 + 12.0 + 6.0 - (139.0 - 10.0);
    let rounded = crate::convert::f64_to_f32(required);
    for candidate in [rounded.next_down(), rounded, rounded.next_up()] {
        assert!((f64::from(candidate) - required).abs() > 0.5);
    }
}

#[test]
fn list_anchor_over_aligns_a_deep_row_with_measured_heights() {
    let (mut s, state, open, part) = aligned_list(10_000, 9_000, |_| 48.0, false, 1);
    assert_aligned(&s, part);
    let first = state.scroll().unwrap().offset();
    s.hover(75.0, 138.0);
    assert!(s.wheel(24.0));
    s.settle().unwrap();
    assert!((part_centre(&s, part) - 114.0).abs() <= 0.5);
    s.act("close", || open.set(false));
    s.settle().unwrap();
    s.act("reopen", || {
        state.scroll_to_row_centred(9_000);
        open.set(true);
    });
    s.settle().unwrap();
    assert_aligned(&s, part);

    let (reduced, state, _, part) = aligned_list(10_000, 9_000, |_| 48.0, true, 1);
    assert_aligned(&reduced, part);
    assert_eq!(state.scroll().unwrap().offset(), first);
}

fn assert_aligned(s: &Scenario, part: crate::NodeRef) {
    let y = part_centre(s, part);
    assert!((y - 138.0).abs() <= 0.5, "part centre at {y}");
}

fn part_centre(s: &Scenario, part: crate::NodeRef) -> f32 {
    let selected = part_bounds(s, part);
    selected.y + selected.height / 2.0
}

fn part_bounds(s: &Scenario, part: crate::NodeRef) -> crate::Bounds {
    let frame = s.last();
    let i = frame.ref_index(part).expect("aligned part");
    frame.window_rect(i, frame.node(i).expect("aligned part's node").bounds(OUTSIDE))
}

#[test]
fn list_align_edge_programmatic_scroll_supersedes_alignment() {
    for mode in [0, 1, 2] {
        let (mut s, state, _, part) = aligned_list(10_000, 9_000, |_| 24.0, false, 1);
        let top = s.read(|| state.view_top());
        let before = part_centre(&s, part);
        s.act("scroll the open list", || match mode {
            0 => state.scroll_to_fraction((top + 24.0) / (state.extent() - f64::from(state.viewport_height()))),
            1 => state.scroll_to_row(8_996),
            _ => state.scroll_to(Anchor::default().row(8_996).offset(4.0)),
        });
        s.frame("the scroll wins").unwrap();
        let shift = match mode {
            0 => 24.0,
            1 => 14.0,
            _ => 18.0,
        };
        assert!(
            (part_centre(&s, part) - (before - shift)).abs() <= 0.5,
            "scroll mode {mode}"
        );
    }
}

#[test]
fn list_align_edge_bottom_request_commits_the_measured_anchor() {
    let (mut s, state, _, part) = aligned_list(10_000, 9_000, |_| 24.0, false, 1);
    let committed = Rc::new(Cell::new(None));
    let first = Rc::clone(&committed);
    s.act("observe the anchor when the first layout reports", || {
        crate::watch(
            move || state.view().top,
            move |top, _| {
                if first.get().is_none() {
                    first.set(Some(*top));
                }
            },
        );
    });
    s.act("jump the selected row to the bottom", || {
        state.scroll_to_row_bottom(9_000, 12.0)
    });
    s.frame("the measured bottom jump").unwrap();
    let (layout, top) = s.read(|| (state.scroll().unwrap().layout().unwrap(), state.view_top()));
    let expected = layout.bounds.bottom() - layout.padding.bottom - 12.0 - 12.0;
    assert!((part_centre(&s, part) - expected).abs() <= 0.5);
    assert_eq!(top, 9_001.0 * 24.0 - f64::from(state.viewport_height()) + 12.0);
    assert_eq!(committed.get(), Some(top));
}

#[test]
fn list_align_edge_open_retains_the_dormant_window() {
    for (row, prepared) in [(0, 0), (900, 900), (9_000, 9_000), (9_000, 900)] {
        let (mut s, state, _, _) = aligned_list_fixture(
            10_000,
            row,
            |_| 24.0,
            false,
            None,
            (138.0, 1.0),
            OpeningFixture::Prepared(prepared),
        );
        if row != prepared {
            assert!(s.read(|| state.pinned().contains(&prepared)));
            s.act("the reader takes over from opening", || {
                assert!(
                    state
                        .scroll()
                        .unwrap()
                        .wheel((0, crate::compositor::motion::units(12.0)))
                );
            });
            s.frame("release the outgoing rows").unwrap();
            assert!(s.read(|| state.pinned().is_empty()));
        }
    }
}

#[test]
fn list_align_edge_overlay_clamp_preserves_the_layer_box() {
    assert_edge_overlay_targets(10_000, 9_000, 24.0);
}

fn open_overlay_list(
    rows: u64,
    row: u64,
    height: impl Fn(u64) -> f32 + Copy + 'static,
    middle: f32,
    insets: (f32, f32),
) -> (f32, crate::Bounds) {
    let opening = AlignedOpening::new(row);
    let overlays = OpeningOverlays::new(insets);
    opening.state.set_alignment_overlays(
        overlays.top.get().filter(|_| insets.0 > 0.0),
        (insets.1 > 0.0).then_some(overlays.bottom),
    );
    let mut s = overlay_scenario(opening, overlays, rows, height, middle);
    let before = structure_stats();
    s.act("open at the edge", || opening.start());
    s.frame("overlay clamp").unwrap();
    assert!(s.over_alignment_rebuilds() <= 2);
    assert_eq!(s.over_alignment_round_fault(), None);
    assert_eq!(since(before).unmounts, 0);
    (
        part_centre(&s, opening.part),
        opening.state.scroll().unwrap().layout().unwrap().bounds,
    )
}

fn overlay_scenario(
    opening: AlignedOpening,
    overlays: OpeningOverlays,
    rows: u64,
    height: impl Fn(u64) -> f32 + Copy + 'static,
    middle: f32,
) -> Scenario {
    let mut s = Scenario::measuring(
        move || div().child(opening.trigger(rows, height, middle, OpeningFixture::Overlays(overlays))),
        300,
        300,
        1.0,
    )
    .unwrap();
    s.frame("closed").unwrap();
    s
}

#[test]
fn list_align_edge_overlay_refs_replace_and_clear() {
    let opening = AlignedOpening::new(9000);
    let overlays = OpeningOverlays::new((52.0, 52.0));
    let top = overlays.top.get();
    opening.state.set_alignment_overlays(None, Some(overlays.bottom));
    opening.state.set_alignment_overlays(top, None);
    let mut s = overlay_scenario(opening, overlays, 10_000, |_| 16.0, 12.0);
    s.act("open with the replacement refs", || opening.start());
    s.frame("top only").unwrap();
    assert_eq!(part_centre(&s, opening.part), 70.0);
    s.act("close and clear both edges", || {
        opening.open.set(false);
        opening.state.set_alignment_overlays(None, None);
    });
    s.frame("closed").unwrap();
    s.act("reopen without overlays", || opening.start());
    s.frame("neither edge").unwrap();
    assert_eq!(part_centre(&s, opening.part), 18.0);
}

#[test]
fn list_align_edge_overlay_rejects_stale_external_and_scrolled_refs() {
    for source in 0..3 {
        let opening = AlignedOpening::new(9000);
        let overlays = OpeningOverlays::new((52.0, 0.0));
        let invalid = match source {
            0 => overlays.top.get().unwrap(),
            1 => opening.value,
            _ => opening.part,
        };
        opening.state.set_alignment_overlays(Some(invalid), None);
        let mut s = overlay_scenario(opening, overlays, 10_000, |_| 16.0, 12.0);
        if source == 0 {
            s.act("place the original overlay", || opening.start());
            s.frame("original overlay").unwrap();
            assert!(s.last().ref_index(invalid).is_some());
            s.act("unmount the original overlay", || opening.open.set(false));
            s.frame("original overlay is gone").unwrap();
            assert!(s.last().ref_index(invalid).is_none());
        }
        s.act("open after the overlay ref was replaced", || {
            overlays.top.set(Some(crate::NodeRef::new()));
            opening.start();
        });
        s.frame("invalid edge has zero depth").unwrap();
        assert_eq!(part_centre(&s, opening.part), 18.0, "invalid ref source {source}");
    }
}

#[test]
fn list_align_edge_overlay_reports_an_invalid_ref_to_the_field_log() {
    // The recorded signature includes over-overlay-ref, the top edge site and layout phase.
    // A field log records each UI turn before its lines (format 4; a
    // format-3 log with observations is refused: ADR-0050, D289, D303).
    let log = concat!(
        "gui-input-log 4\nplatform other\nwindow 300 300 1\nseed 0\nwall 0\n",
        "0 obs turn\n0 obs grant 0\n0 obs commit\n",
        "1 incident over-overlay-ref b3aa3ebf32ed7c3f frame 1 ",
        "site Positioning::Over.top_overlay phase layout location -\n",
    );
    for ancestor in [false, true] {
        let result = crate::field::replay(log, move || {
            let opening = AlignedOpening::new(80);
            let (reference, fixture) = if ancestor {
                let wrapper = crate::NodeRef::new();
                let overlays = OpeningOverlays {
                    wrapper: Some(wrapper),
                    ..OpeningOverlays::new((16.0, 0.0))
                };
                (wrapper, OpeningFixture::Overlays(overlays))
            } else {
                (opening.value, OpeningFixture::Regular)
            };
            opening.state.set_alignment_overlays(Some(reference), None);
            opening.start();
            move || {
                div()
                    .child(opening.trigger(128, |_| 16.0, 12.0, fixture))
                    .into_element()
            }
        });
        assert!(
            matches!(result, crate::field::Replayed::Reproduced { .. }),
            "{result:?}"
        );
    }
}

#[test]
fn list_align_edge_overlay_rejects_a_scroller_ancestor() {
    let opening = AlignedOpening::new(9000);
    let wrapper = crate::NodeRef::new();
    let overlays = OpeningOverlays {
        wrapper: Some(wrapper),
        ..OpeningOverlays::new((16.0, 0.0))
    };
    opening.state.set_alignment_overlays(Some(wrapper), None);
    let mut s = overlay_scenario(opening, overlays, 10_000, |_| 16.0, 12.0);
    s.act("open with the scroller's parent registered as its overlay", || {
        opening.start()
    });
    s.frame("ancestor contributes zero depth").unwrap();
    assert_eq!(part_centre(&s, opening.part), 18.0);
}

#[test]
fn list_align_edge_overlay_discards_extension_for_an_overlay_above_the_cut() {
    assert_overlay_above_cut_does_not_extend(120.0);
}

fn assert_overlay_above_cut_does_not_extend(offset: f32) {
    let run = |registered| {
        let opening = AlignedOpening::new(9000);
        let overlays = OpeningOverlays {
            inset_fraction: 0.5,
            inset_px: -offset,
            ..OpeningOverlays::new((16.0, 0.0))
        };
        let top = overlays.top.get().unwrap();
        if registered {
            opening.state.set_alignment_overlays(Some(top), None);
        }
        let height = |k| if (8700..9000).contains(&k) { 0.25 } else { 16.0 };
        let mut s = overlay_scenario(opening, overlays, 9013, height, 12.0);
        let before = structure_stats();
        s.act("open against the top of the window", || opening.start());
        s.frame("opening cut").unwrap();
        let viewport = opening.state.scroll().unwrap().layout().unwrap().bounds;
        let overlay = part_bounds(&s, top);
        assert!(overlay.bottom() <= viewport.y, "{overlay:?} over {viewport:?}");
        (
            since(before).mounts,
            s.over_alignment_rebuilds(),
            part_centre(&s, opening.part),
            viewport,
        )
    };
    let baseline = run(false);
    assert_eq!((baseline.0, baseline.1), (78, 0), "opening without an overlay");
    assert_eq!(run(true), baseline, "an overlay above the cut cannot widen the window");
}

#[test]
fn list_align_edge_overlay_ignores_a_late_registration_after_disposal() {
    let removed = ListState::new(16.0);
    removed.set_alignment_overlays(Some(crate::NodeRef::new()), None);
    removed.dispose();
    let current = ListState::new(16.0);
    let refs = (None, Some(crate::NodeRef::new()));
    current.set_alignment_overlays(refs.0, refs.1);
    removed.set_alignment_overlays(Some(crate::NodeRef::new()), None);
    assert_eq!(current.alignment_overlays(), refs);
    assert_eq!(removed.alignment_overlays(), (None, None));
    current.dispose();
}

#[test]
fn list_align_edge_overlay_uses_the_cut_viewport_content_edges() {
    for top in [true, false] {
        let opening = AlignedOpening::new(9000);
        let overlays = OpeningOverlays {
            padding: 6.0,
            inset_fraction: 0.125,
            ..OpeningOverlays::new((20.0, 20.0))
        };
        let refs = if top {
            (overlays.top.get(), None)
        } else {
            (None, Some(overlays.bottom))
        };
        opening.state.set_alignment_overlays(refs.0, refs.1);
        let mut s = overlay_scenario(opening, overlays, 10_000, |_| 16.0, if top { 12.0 } else { 284.0 });
        s.act("open with a cut-dependent overlay position", || opening.start());
        s.frame("cut content box").unwrap();
        let edge = part_bounds(&s, refs.0.or(refs.1).unwrap());
        let expected = if top { edge.bottom() + 8.0 } else { edge.y - 8.0 };
        assert!((part_centre(&s, opening.part) - expected).abs() < 0.02, "{edge:?}");
    }
}

#[test]
fn list_align_edge_overlay_is_zero_at_the_data_edges() {
    let (first, _) = open_overlay_list(10_000, 0, |_| 16.0, 12.0, (52.0, 0.0));
    assert_eq!(first, open_overlay_list(10_000, 0, |_| 16.0, 12.0, (0.0, 0.0)).0);
    let (last, _) = open_overlay_list(10_000, 9_999, |_| 16.0, 284.0, (0.0, 52.0));
    assert_eq!(last, open_overlay_list(10_000, 9_999, |_| 16.0, 284.0, (0.0, 0.0)).0);
}

#[test]
fn list_align_edge_overlay_resize_in_the_opening_turn() {
    assert_resized_overlay(1_000_000, 900_000, 52.0, true);
    assert_resized_overlay(10_000, 9_000, 52.0, false);
}

fn assert_resized_overlay(rows: u64, row: u64, resized: f32, top: bool) {
    let opening = AlignedOpening::new(row);
    let heights = |depth| if top { (depth, 0.0) } else { (0.0, depth) };
    let initial = heights(16.0);
    let overlays = OpeningOverlays::new(initial);
    if top {
        opening.state.set_alignment_overlays(overlays.top.get(), None);
    } else {
        opening.state.set_alignment_overlays(None, Some(overlays.bottom));
    }
    let mut s = overlay_scenario(opening, overlays, rows, |_| 16.0, if top { 12.0 } else { 284.0 });
    s.act("resize overlay and open", || {
        overlays.heights.set(heights(resized));
        opening.start();
    });
    s.frame("opening frame").unwrap();
    let overlay = if top {
        overlays.top.get().unwrap()
    } else {
        overlays.bottom
    };
    let edge = part_bounds(&s, overlay);
    assert_eq!(edge.height, resized);
    let expected = if top { edge.bottom() + 8.0 } else { edge.y - 8.0 };
    assert_eq!(
        part_centre(&s, opening.part),
        expected,
        "opening clears the resized overlay"
    );

    let frame = s.last();
    let row_id = frame.node(frame.ref_index(opening.part).unwrap()).unwrap().id;
    let before = structure_stats();
    s.act("resize after opening", || overlays.heights.set(heights(resized + 8.0)));
    s.frame("the open list keeps its alignment").unwrap();
    assert_eq!(part_bounds(&s, overlay).height, resized + 8.0);
    let frame = s.last();
    assert_eq!(frame.node(frame.ref_index(opening.part).unwrap()).unwrap().id, row_id);
    assert_eq!(since(before).unmounts, 0);
    assert_eq!(part_centre(&s, opening.part), expected);
}

#[test]
fn list_align_edge_overlay_extends_through_subpixel_prefix() {
    assert_subpixel_overlay(10_000, 9_000, 300, 0.25);
}

#[test]
fn list_align_edge_overlay_extends_through_subpixel_suffix() {
    let height = |k| if (9_001..9_301).contains(&k) { 0.25 } else { 16.0 };
    let (_, before) = open_overlay_list(10_000, 9_000, height, 284.0, (0.0, 0.0));
    let (y, after) = open_overlay_list(10_000, 9_000, height, 284.0, (0.0, 100.0));
    assert_eq!(before, after);
    assert!((y - (after.bottom() - 100.0 - 8.0)).abs() < 1.0, "part centre: {y}");
}

fn assert_subpixel_overlay(rows: u64, row: u64, prefix: u64, short: f32) {
    let start = row.checked_sub(prefix).expect("prefix fits before the anchor");
    let height = move |k| if (start..row).contains(&k) { short } else { 16.0 };
    let (_, before) = open_overlay_list(rows, row, height, 12.0, (0.0, 0.0));
    let (y, after) = open_overlay_list(rows, row, height, 12.0, (24.0, 0.0));
    assert_eq!(before, after);
    assert!((y - (after.y + 24.0 + 8.0)).abs() < 1.0, "part centre: {y}");
}

#[test]
fn list_align_edge_overlay_bounds_oversized_insets() {
    assert_oversized_overlays(10_000, 9_000, 1000.0);
}

fn assert_oversized_overlays(rows: u64, row: u64, oversized: f32) {
    for (insets, expected) in [
        ((oversized, 0.0), 282.0),
        ((0.0, oversized), 18.0),
        ((oversized, oversized), 282.0),
    ] {
        let (y, viewport) = open_overlay_list(rows, row, |_| 16.0, 138.0, insets);
        assert_eq!((viewport.y, viewport.bottom()), (10.0, 290.0));
        assert_eq!(y, expected, "insets: {insets:?}");
    }
}

fn assert_edge_overlay_targets(rows: u64, row: u64, inset: f32) {
    for (middle, top, bottom, expected) in [
        (12.0, inset, 0.0, 18.0 + inset),
        (284.0, 0.0, inset, 282.0 - inset),
        (138.0, inset, inset, 138.0),
    ] {
        let (_, before) = open_overlay_list(rows, row, |_| 16.0, middle, (0.0, 0.0));
        let (y, after) = open_overlay_list(rows, row, |_| 16.0, middle, (top, bottom));
        assert_eq!(after, before, "the overlay only moves the part");
        assert_eq!(y, expected);
    }
}

#[test]
fn list_anchor_over_places_first_and_last_rows_in_a_short_viewport() {
    for (count, row) in [
        (10_000, 0),
        (10_000, 1),
        (10_000, 9_000),
        (10_000, 9_998),
        (10_000, 9_999),
        (1_000_000, 0),
        (1_000_000, 500_000),
        (1_000_000, 999_999),
    ] {
        let (s, state, _, part) = aligned_list(count, row, |_| 24.0, false, 1);
        assert_aligned(&s, part);
        let y = state.scroll().unwrap().offset().1;
        assert!(
            (0.0..=2.0 * super::super::list_pixels(super::super::LIST_BAND)).contains(&y),
            "a million-row list remains in its bounded coordinate band: {y}"
        );
        if row < 2 {
            assert_eq!(y, 0.0);
        }
    }
}

#[test]
fn list_anchor_seeded_opens_with_mixed_heights() {
    crate::testing::run_seeded(3, &[4, 7, 9, 17, 18, 20, 25, 26, 27], |seed| {
        let mut rng = crate::testing::Rng::new(seed);
        let rows = 256;
        for (sample, row) in [rng.below(4), 4 + rng.below(rows - 8), rows - 1 - rng.below(4)]
            .into_iter()
            .enumerate()
        {
            let short_run = 4 + rng.below(12);
            let short_height = [0.0, 1.0, 2.0][usize::try_from(rng.below(3)).unwrap()];
            let tall = 4_192_000.0 + f32::from(u16::try_from(rng.below(500)).unwrap());
            let height = move |k: u64| {
                if sample == 1 && k + 1 == row {
                    tall
                } else if (row.saturating_sub(short_run)..row).contains(&k) {
                    short_height
                } else if k == row || (k + seed).is_multiple_of(3) {
                    24.0
                } else if (k + seed).is_multiple_of(7) {
                    400.0
                } else {
                    48.0
                }
            };
            let fixture = if rng.below(2) == 0 {
                OpeningFixture::Prepared(row)
            } else {
                OpeningFixture::Regular
            };
            let (mut s, state, _, part) = aligned_list_fixture(rows, row, height, false, None, (138.0, 1.0), fixture);
            let (y, cut) = expected_open_viewport(rows, row, height);
            // These fixtures have 6 px of viewport padding, a 16 px part,
            // and zero overlay depth. Keep the part whole inside that span.
            let expected = 138.0_f64.clamp(y + 14.0, y + cut - 14.0);
            let layout = state.scroll().unwrap().layout().unwrap();
            let frame = s.last();
            let raw = frame.node(frame.ref_index(part).unwrap()).unwrap().bounds(OUTSIDE);
            let scroll = frame
                .node(frame.index_of(layout.id).unwrap())
                .unwrap()
                .scroll(OUTSIDE)
                .unwrap();
            let centre = f64::from(raw.y) + f64::from(raw.height) / 2.0;
            let offset = f64::from(scroll.offset.1);
            // The fixture checks D257's presented bound. Check the alignment
            // before snapping, then account for the floor at device scale 1.
            let unsnapped = centre - offset;
            assert!(
                (unsnapped - expected).abs() <= 0.5,
                "seed {seed}, row {row}, unsnapped centre {unsnapped}, model centre {expected}"
            );
            assert_eq!(
                f64::from(part_centre(&s, part)),
                centre - offset.floor(),
                "seed {seed}, row {row}"
            );
            let viewport = layout.bounds;
            assert_eq!(f64::from(viewport.y), y, "seed {seed}, row {row}");
            assert_eq!(f64::from(viewport.height), cut, "seed {seed}, row {row}");

            let dy = 4.0 + f32::from(u16::try_from(rng.below(17)).unwrap());
            let dy = if sample == 2 { -dy } else { dy };
            let before = part_centre(&s, part);
            s.act("reader scroll after the open", || {
                assert!(state.scroll().unwrap().wheel((0, crate::compositor::motion::units(dy))));
            });
            s.frame("the reader owns the offset").unwrap();
            assert!(
                (part_centre(&s, part) - (before - dy)).abs() < 1.0,
                "seed {seed}, row {row}"
            );

            if sample == 1 {
                let above = f32::from(u16::try_from(rng.below(11)).unwrap());
                s.act("jump to the selected row's bottom", || {
                    state.scroll_to_row_bottom(row, above)
                });
                s.frame("the jump owns the offset").unwrap();
                let layout = state.scroll().unwrap().layout().unwrap();
                let expected = layout.bounds.bottom() - layout.padding.bottom - height(row) / 2.0 - above;
                assert!((part_centre(&s, part) - expected).abs() < 1.0, "seed {seed}, row {row}");
            }
        }
        let overlay = 16.0 + f32::from(u16::try_from(rng.below(16)).unwrap());
        assert_edge_overlay_targets(rows, 32 + rng.below(rows - 64), overlay);
        let row = 700 + rng.below(200);
        let prefix = 200 + rng.below(200);
        let short = [0.125, 0.25, 0.5][usize::try_from(rng.below(3)).unwrap()];
        assert_subpixel_overlay(1000, row, prefix, short);
        assert_oversized_overlays(10_000, 9_000, 500.0 + overlay);
        assert_resized_overlay(rows, 32 + rng.below(rows - 64), overlay + 16.0, rng.below(2) == 0);
        assert_overlay_above_cut_does_not_extend(120.0 + f32::from(u16::try_from(rng.below(20)).unwrap()));
    });
}

/// Room from the data, independent of the live window, the estimates and
/// the choice of extension rounds.
fn expected_open_viewport(rows: u64, row: u64, height: impl Fn(u64) -> f32) -> (f64, f64) {
    let measure = |indices: &mut dyn Iterator<Item = u64>, budget: f64| {
        let mut measured = 0.0;
        let mut counted = 0.0;
        for k in indices {
            if counted >= budget {
                break;
            }
            let h = f64::from(height(k));
            measured += h;
            counted += h.max(1.0);
        }
        measured
    };
    let above = measure(&mut (0..row).rev(), 110.0) + 18.0;
    let below = measure(&mut (row.saturating_add(1)..rows), 268.0) + 18.0;
    let y = (138.0 - above).max(10.0);
    let cut = (below + above.min(128.0)).min(290.0 - y);
    (y, cut)
}

#[test]
fn list_anchor_checks_short_rows_before_clamping() {
    let (s, state, _, part) = aligned_list(600, 55, |k| if k == 55 { 24.0 } else { 2.0 }, false, 1);
    assert_eq!(
        s.over_alignment_rebuilds(),
        1,
        "the short rows need one alignment rebuild"
    );
    assert_aligned(&s, part);
    assert_eq!(state.scroll().unwrap().offset().1, 0.0);
}

#[test]
fn list_anchor_pixel_requests_cannot_write_an_owned_offset() {
    let (mut s, state, _, part) = aligned_list(10_000, 9_000, |_| 48.0, false, 1);
    let scroll = state.scroll().unwrap();
    let offset = scroll.offset();
    let generation = scroll.generation();
    s.act("another writer tries the owned handle", || {
        scroll.scroll_to((0.0, 1.0));
        scroll.glide_to((0.0, 1.0));
        scroll.reset();
    });
    s.settle().unwrap();
    assert_eq!(scroll.offset(), offset);
    assert_eq!(scroll.generation(), generation);
    assert_aligned(&s, part);
}

fn since(before: StructureStats) -> StructureStats {
    let now = structure_stats();
    StructureStats {
        commits: now.commits.saturating_sub(before.commits),
        mounts: now.mounts.saturating_sub(before.mounts),
        unmounts: now.unmounts.saturating_sub(before.unmounts),
        moves: now.moves.saturating_sub(before.moves),
    }
}

/// What the rows did, by key: views run, cleanups run, bindings run.
#[derive(Default)]
struct Log {
    views: RefCell<Map<ElementKey, u32>>,
    cleanups: RefCell<Map<ElementKey, u32>>,
    bindings: Cell<u32>,
}

impl Log {
    fn views(&self, k: ElementKey) -> u32 {
        self.views.borrow().get(&k).copied().unwrap_or(0)
    }

    fn cleanups(&self, k: ElementKey) -> u32 {
        self.cleanups.borrow().get(&k).copied().unwrap_or(0)
    }

    fn total_views(&self) -> u32 {
        self.views.borrow().values().sum()
    }

    fn total_cleanups(&self) -> u32 {
        self.cleanups.borrow().values().sum()
    }
}

fn bump(map: &RefCell<Map<ElementKey, u32>>, k: ElementKey) {
    let mut m = map.borrow_mut();
    let n = m.entry(k).or_insert(0);
    *n = n.saturating_add(1);
}

/// A row keyed `k`: as tall as its key says, its text bound to its row of
/// the data; its view and cleanups logged.
fn row_view(r: ListRow, log: &Rc<Log>) -> Element {
    let k = r.key();
    bump(&log.views, k);
    let l = Rc::clone(log);
    on_cleanup(move || bump(&l.cleanups, k));
    let l = Rc::clone(log);
    div()
        .height(if k.is_multiple_of(3) { 40.0 } else { 24.0 })
        .child(text_bound(move || {
            // Live runs: a cold frame runs every binding again.
            if !crate::engine::is_cold() {
                l.bindings.set(l.bindings.get().saturating_add(1));
            }
            format!("row {}", r.index())
        }))
        .into_element()
}

/// A list of `rows()` rows keyed `key(i)`, 300 by 400, in a box `shown`
/// mounts while it holds.
fn page(
    state: ListState,
    rows: Signal<u64>,
    key: impl Fn(u64) -> ElementKey + Clone + 'static,
    log: &Rc<Log>,
    shown: Signal<bool>,
) -> impl Fn() -> Element + Clone + 'static {
    let log = Rc::clone(log);
    move || {
        let log = Rc::clone(&log);
        let key = key.clone();
        div()
            .width(300.0)
            .child(crate::component::show(
                move || shown.get(),
                move || {
                    let log = Rc::clone(&log);
                    virtual_each(&state, move || rows.get(), key.clone(), move |r| row_view(r, &log)).height(400.0)
                },
            ))
            .into_element()
    }
}

fn scenario(page: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(page, 300, 400, 1.0).unwrap();
    s.settle().unwrap();
    s
}

/// The rows laid out, in paint order: their row of the data, as their text
/// says, and their box's top.
/// The rows' tops where the window shows them: the list's scroll moves
/// them only on the way there (ADR-0048, D272), never in their boxes.
fn shown_rows(s: &Scenario) -> Vec<(u64, f32)> {
    s.last()
        .walk()
        .filter_map(|n| match &n.content {
            Content::Text { content, .. } => {
                let row = content.strip_prefix("row ")?.parse().ok()?;
                Some((row, crate::testing::window_bounds(s.last(), n).y))
            }
            _ => None,
        })
        .collect()
}

/// What a scroll over row boundaries did to a list of `rows` rows: the
/// structure counts, the views and the bindings that ran, and the rows
/// built after.
fn wheel_over(rows: u64) -> (StructureStats, u32, u32, u32, usize) {
    let state = ListState::new(30.0);
    let log = Rc::new(Log::default());
    let count = Signal::new(rows);
    let mut s = scenario(page(state, count, |i| i, &log, Signal::new(true)));
    s.hover(100.0, 200.0);
    let (before, views, cleanups) = (structure_stats(), log.total_views(), log.total_cleanups());
    log.bindings.set(0);
    for _ in 0..24 {
        s.wheel(100.0);
        s.settle().unwrap();
    }
    assert!(state.anchor().row > 60, "{:?}", state.anchor());
    let stats = since(before);
    (
        stats,
        log.total_views().saturating_sub(views),
        log.total_cleanups().saturating_sub(cleanups),
        log.bindings.get(),
        shown_rows(&s).len(),
    )
}

/// A wheel over row boundaries mounts the rows that came and disposes the
/// rows that left; the rows kept run nothing (no view, no binding) and none
/// moves. The same at ten thousand and ten million rows (M11).
#[test]
fn a_wheel_mounts_what_came_and_disposes_what_left_alike_at_ten_thousand_and_ten_million() {
    let small = wheel_over(10_000);
    let large = wheel_over(MILLIONS);
    let (stats, views, cleanups, bindings, built) = large;
    assert!(stats.mounts > 0, "the window moved: {stats:?}");
    assert_eq!(stats.moves, 0, "a scroll moves no row");
    assert_eq!(
        u64::from(views),
        stats.mounts,
        "a view ran per mount, none for a kept row"
    );
    assert_eq!(u64::from(cleanups), stats.unmounts, "a cleanup ran per row disposed");
    // The rows that came read their row once as they laid out; a kept
    // row's binding did not run again.
    assert_eq!(u64::from(bindings), stats.mounts, "only the new rows' bindings ran");
    assert!(built < 80, "{built} rows built");
    assert_eq!(
        (
            small.0.mounts,
            small.0.unmounts,
            small.0.moves,
            small.1,
            small.2,
            small.3,
            small.4
        ),
        (
            stats.mounts,
            stats.unmounts,
            stats.moves,
            views,
            cleanups,
            bindings,
            built
        ),
        "ten thousand and ten million rows do the same work"
    );
}

/// The rows built stay as many when the data's row count changes, and none
/// is mounted or disposed: what the total costs is apart from the window.
#[test]
fn the_rows_built_stay_as_many_when_the_source_row_count_changes() {
    let state = ListState::new(30.0);
    let log = Rc::new(Log::default());
    let count = Signal::new(10_000);
    let mut s = scenario(page(state, count, |i| i, &log, Signal::new(true)));
    let built = shown_rows(&s);
    let before = structure_stats();
    s.act("ten million rows", || count.set(MILLIONS));
    s.settle().unwrap();
    assert_eq!(shown_rows(&s), built, "the same rows, where they were");
    let stats = since(before);
    assert_eq!((stats.mounts, stats.unmounts, stats.moves), (0, 0, 0), "{stats:?}");
    assert_eq!(state.len(), MILLIONS);
    s.act("back to ten thousand", || count.set(10_000));
    s.settle().unwrap();
    assert_eq!(shown_rows(&s), built);
    let stats = since(before);
    assert_eq!((stats.mounts, stats.unmounts), (0, 0), "{stats:?}");
}

/// Data rotated by one: the first key goes last. One row moves, as itself
/// (no row mounted or disposed, no view run), and each row is written its
/// new row of the data.
#[test]
fn a_rotation_by_one_is_one_move_that_keeps_identity() {
    let state = ListState::new(30.0);
    let log = Rc::new(Log::default());
    let order = Signal::new((0..10_u64).collect::<Vec<_>>());
    let key = move |i: u64| {
        order.with(|o| {
            o.get(usize::try_from(i).unwrap_or(usize::MAX))
                .copied()
                .unwrap_or(u64::MAX)
        })
    };
    let mut s = scenario(page(state, Signal::new(10), key, &log, Signal::new(true)));
    assert_eq!(shown_rows(&s).len(), 10);
    let (before, views) = (structure_stats(), log.total_views());
    s.act("rotate by one", || order.update(|o| o.rotate_left(1)));
    s.settle().unwrap();
    let stats = since(before);
    assert_eq!((stats.mounts, stats.unmounts, stats.moves), (0, 0, 1), "{stats:?}");
    assert_eq!(log.total_views(), views, "no view ran again");
    assert_eq!(log.total_cleanups(), 0, "no row was disposed");
    // Each row shows its new row of the data, in data order.
    let shown: Vec<u64> = shown_rows(&s).into_iter().map(|(r, _)| r).collect();
    assert_eq!(shown, (0..10).collect::<Vec<_>>());
    // Key 0, first before, is the last row now: it is 40 tall (its key),
    // the rest as their keys say.
    let last = s.last().walk().find(|n| n.seg.element_key() == Some(0));
    assert!(last.is_some_and(|n| n.bounds(OUTSIDE).height == 40.0 && n.bounds(OUTSIDE).y > 200.0));
}

/// A row's cleanups run once, when it is disposed: scrolled out of the
/// window, or with the list. A row disposed once runs none again.
#[test]
fn a_cleanup_runs_once_after_the_last_unmount() {
    let state = ListState::new(30.0);
    let log = Rc::new(Log::default());
    let shown = Signal::new(true);
    let mut s = scenario(page(state, Signal::new(MILLIONS), |i| i, &log, shown));
    assert_eq!(log.cleanups(0), 0);
    s.act("far away", || state.scroll_to_row(5_000));
    s.settle().unwrap();
    assert_eq!(log.cleanups(0), 1, "row 0 left the window");
    assert_eq!(log.views(0), 1);
    s.act("back", || state.scroll_to_row(0));
    s.settle().unwrap();
    assert_eq!(log.views(0), 2, "row 0 came back as a new mount");
    assert_eq!(log.cleanups(0), 1);
    let built = shown_rows(&s).len();
    s.act("the list goes", || shown.set(false));
    s.settle().unwrap();
    assert!(shown_rows(&s).is_empty());
    assert_eq!(log.cleanups(0), 2, "its second mount's cleanup, once");
    // Every mount's cleanup ran exactly once.
    let views = log.views.borrow().clone();
    for (k, n) in views {
        assert_eq!(log.cleanups(k), n, "row {k}");
    }
    assert!(built > 0);
    s.settle().unwrap();
    assert_eq!(log.cleanups(0), 2, "nothing runs again");
}

/// Near the end of ten million rows, rows that leave and come again (their
/// storage reused) are each one key: the box laid out for it, the text it
/// paints, the node a click there hits and the node a screen reader reads
/// are its own row's.
#[test]
fn rows_recycled_near_the_end_of_ten_million_are_one_key_for_bounds_paint_hit_and_access() {
    let state = ListState::new(30.0);
    let log = Rc::new(Log::default());
    let mut s = scenario(page(state, Signal::new(MILLIONS), |i| i, &log, Signal::new(true)));
    s.act("near the end", || state.scroll_to_row(MILLIONS - 60));
    s.settle().unwrap();
    s.hover(100.0, 200.0);
    // Each step's accessibility id of each row built, by key: a row kept
    // from one step to the next keeps its id, and no id is two keys'.
    let ids = |s: &Scenario| -> Map<ElementKey, crate::geometry::NodeId> {
        s.last()
            .walk()
            .filter_map(|n| {
                let k = n.seg.element_key()?;
                matches!(n.seg, crate::geometry::PathSeg::Component(..)).then_some((k, n.id))
            })
            .collect()
    };
    let mut was = ids(&s);
    assert!(was.len() > 5, "each row is its row instance's root");
    let mut every: Map<accesskit::NodeId, ElementKey> = Map::default();
    for dy in [120.0, 200.0, -90.0, 300.0, -400.0, 250.0] {
        s.wheel(dy);
        s.settle().unwrap();
        let now = ids(&s);
        for (k, path) in &now {
            if let Some(before) = was.get(k) {
                assert_eq!(
                    crate::access::id_of(*before),
                    crate::access::id_of(*path),
                    "row {k} kept its id"
                );
            }
            let key = every.entry(crate::access::id_of(*path)).or_insert(*k);
            assert_eq!(*key, *k, "an id names one key");
        }
        was = now;
    }
    let rows = shown_rows(&s);
    assert!(rows.len() > 5, "{rows:?}");
    assert!(rows.iter().all(|&(r, _)| (MILLIONS - 80..MILLIONS).contains(&r)));
    // Paint order is data order.
    assert!(rows.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1), "{rows:?}");
    let u = s.pipeline_mut().access_tree(1.0, "page");
    let access: Map<accesskit::NodeId, accesskit::Node> = u.nodes.into_iter().collect();
    let frame = s.last();
    let mut checked = 0;
    for (i, n) in frame.entries() {
        let Content::Text { content, .. } = &n.content else {
            continue;
        };
        let Some(row) = content.strip_prefix("row ").and_then(|r| r.parse::<u64>().ok()) else {
            continue;
        };
        // The row node: the text's ancestor keyed as a row of the list.
        let wrapper = frame
            .ancestors(i)
            .find(|&a| frame.node(a).is_some_and(|n| n.seg.element_key().is_some()))
            .unwrap();
        let w = frame.node(wrapper).expect("wrapper of virtual row");
        assert_eq!(w.seg.element_key(), Some(row), "its box is its key's");
        let b = n.bounds(OUTSIDE);
        let wb = w.bounds(OUTSIDE);
        assert!(
            b.y >= wb.y && b.y + b.height <= wb.y + wb.height,
            "its text paints in its box"
        );
        // A click in its middle, where the viewport shows it, hits it.
        let (x, y) = (b.x + b.width / 2.0, b.y + b.height / 2.0);
        if (1.0..399.0).contains(&y) {
            let hit = crate::interact::hit(frame, x, y).unwrap();
            assert!(
                std::iter::once(hit).chain(frame.ancestors(hit)).any(|a| a == wrapper),
                "a click on row {row} hits its row"
            );
        }
        // Its accessibility node is its row of the data.
        let id = crate::access::id_of(w.id);
        let node = access.get(&id).unwrap();
        assert_eq!(node.role(), AccessRole::ListItem);
        assert_eq!(
            node.row_index(),
            usize::try_from(row).ok(),
            "a screen reader reads row {row}"
        );
        checked += 1;
    }
    assert_eq!(checked, rows.len());
}

/// The focused row is kept, the same row, when it scrolls out of the
/// window: pinned, its view not run again, focus on it; a screen reader's
/// `ScrollIntoView` on it brings it back.
#[test]
fn the_focused_row_stays_the_same_row_while_scrolled_away() {
    let state = ListState::new(24.0);
    let handles: Rc<RefCell<Map<ElementKey, crate::FocusHandle>>> = Rc::default();
    let log = Rc::new(Log::default());
    let (h, l) = (Rc::clone(&handles), Rc::clone(&log));
    let ui = move || {
        let (h, l) = (Rc::clone(&h), Rc::clone(&l));
        div()
            .width(300.0)
            .child(
                virtual_each(
                    &state,
                    || MILLIONS,
                    |i| i,
                    move |r| {
                        let focus = crate::FocusHandle::new();
                        h.borrow_mut().insert(r.key(), focus);
                        bump(&l.views, r.key());
                        div()
                            .height(24.0)
                            .track_focus(focus)
                            .child(text_bound(move || format!("row {}", r.index())))
                    },
                )
                .height(400.0),
            )
            .into_element()
    };
    let mut s = scenario(ui);
    let focus = handles.borrow().get(&3).copied().unwrap();
    s.act("focus row 3", || focus.focus());
    s.settle().unwrap();
    s.act("far away", || state.scroll_to_row(5_000));
    s.settle().unwrap();
    assert_eq!(s.read(crate::focus::focused), Some(focus.id()), "row 3 keeps focus");
    assert_eq!(state.focused_row(), Some(3));
    assert_eq!(state.pinned(), [3]);
    assert_eq!(log.views(3), 1, "the same row, not mounted again");
    let (_, y) = s.locate("row 3").unwrap();
    assert!(y < 0.0, "kept above the viewport");
    let u = s.pipeline_mut().access_tree(1.0, "page");
    let row3 = u
        .nodes
        .iter()
        .find(|(_, n)| n.role() == AccessRole::ListItem && n.row_index() == Some(3))
        .map(|(id, _)| *id)
        .unwrap();
    let out = s.send(Input::Act(ActionRequest {
        action: Action::ScrollIntoView,
        target_tree: TreeId::ROOT,
        target_node: row3,
        data: None,
    }));
    assert!(out.handled_by.is_some());
    s.settle().unwrap();
    s.settle().unwrap();
    assert!(s.locate("row 3").unwrap().1 >= 0.0, "row 3 is in view again");
    assert_eq!(log.views(3), 1, "and still the same row");
    assert_eq!(s.read(crate::focus::focused), Some(focus.id()));
}

/// The active row ([`ListState::active_from`], read by the window's source)
/// stays built while it is scrolled away, and goes when it is no longer
/// active.
#[test]
fn the_active_row_stays_built_while_scrolled_away() {
    let state = ListState::new(24.0);
    let active = Signal::new(Some(800_u64));
    let log = Rc::new(Log::default());
    let l = Rc::clone(&log);
    let ui = move || {
        let l = Rc::clone(&l);
        once::component(move || {
            state.active_from(move || active.get());
            div()
                .width(300.0)
                .child(virtual_each(&state, || MILLIONS, |i| i, move |r| row_view(r, &l)).height(400.0))
        })
        .into_element()
    };
    let mut s = scenario(ui);
    assert_eq!(state.pinned(), [800], "built while away");
    assert!(s.locate("row 800").unwrap().1 < 0.0);
    s.act("to it", || state.scroll_to_row(790));
    s.settle().unwrap();
    assert!(state.pinned().is_empty(), "in the window now");
    assert_eq!(log.views(800), 1, "the same row");
    s.act("away again, and none active", || {
        state.scroll_to_row(0);
        active.set(None);
    });
    s.settle().unwrap();
    assert!(state.pinned().is_empty());
    assert!(s.locate("row 800").is_err());
    assert_eq!(log.cleanups(800), 1);
}

const PIN: u64 = 900;

fn pin_measure_scene(
    list: ListState,
    active: Signal<Option<u64>>,
    count: impl Fn() -> u64 + Clone + 'static,
    height: impl Fn(u64) -> f32 + Clone + 'static,
) -> Scenario {
    pin_measure_page(list, active, count, move |r| {
        let height = height.clone();
        div().height(move || height(r.index()))
    })
}

fn pin_measure_page(
    list: ListState,
    active: Signal<Option<u64>>,
    count: impl Fn() -> u64 + Clone + 'static,
    body: impl Fn(ListRow) -> Div + Clone + 'static,
) -> Scenario {
    list.hide_scrollbar(true);
    scenario(move || {
        let count = count.clone();
        let body = body.clone();
        once::component(move || {
            list.active_from(move || active.get());
            virtual_each(&list, count, std::convert::identity, move |r| {
                body(r).child(text_bound(move || format!("row {}", r.index())))
            })
            .width(300.0)
            .height(400.0)
        })
        .into_element()
    })
}

fn assert_pin_height(list: ListState, row: u64, height: f32) {
    assert!(
        list.is_measured(row),
        "row {row} should have been measured at {height} px"
    );
    assert_eq!(list.row_height(row), height);
    assert_eq!(
        list.offset_of(row.saturating_add(1)) - list.offset_of(row),
        f64::from(height)
    );
}

fn resize_pin(rows: u64) -> (usize, u64, u64, u64) {
    let list = ListState::new(24.0);
    let height = Signal::new(24.0);
    let mut s = pin_measure_scene(
        list,
        Signal::new(Some(PIN)),
        move || rows,
        move |r| {
            if r == PIN { height.get() } else { 24.0 }
        },
    );
    let before = structure_stats();
    let anchor = list.anchor();
    let above = shown_rows(&s).into_iter().find(|&(row, _)| row == 0);
    s.act("resize the pin", || height.set(48.0));
    let report = s.frame("resize the pin").unwrap();
    let changes = since(before);
    assert_eq!(list.anchor(), anchor);
    assert_eq!(shown_rows(&s).into_iter().find(|&(row, _)| row == 0), above);
    let counts = (report.setups.len(), changes.mounts, changes.unmounts, report.bindings);
    eprintln!(
        "PIN-MEASURE rows={rows} setups {} mounts {} unmounts {} bindings {}",
        counts.0, counts.1, counts.2, counts.3
    );
    assert_eq!(list.row_height(PIN), 48.0, "resized pin's cached height");
    assert_pin_height(list, PIN, 48.0);
    // The measured pin contributes to the estimate of unmeasured rows.
    assert!(list.row_height(PIN + 1) > 24.0);
    counts
}

#[test]
fn pin_measure_resize() {
    let small = resize_pin(10_000);
    let large = resize_pin(MILLIONS);
    assert_eq!(small, large);
    assert_eq!(large, (0, 0, 0, 1));
}

#[test]
fn pin_measure_data_edit() {
    let list = ListState::new(24.0);
    let data = Signal::new([24.0, 24.0]);
    let mut s = pin_measure_scene(
        list,
        Signal::new(Some(PIN)),
        || 1_000,
        move |r| {
            if r == PIN { data.with(|d| d[0] + d[1]) } else { 24.0 }
        },
    );
    s.act("replace the pinned item's data", || data.set([8.0, 48.0]));
    s.settle().unwrap();
    assert_pin_height(list, PIN, 56.0);
}

#[test]
fn pin_measure_moves_to_a_row_before_the_window() {
    let list = ListState::new(24.0);
    let active = Signal::new(Some(PIN));
    let mut s = pin_measure_scene(list, active, || 1_000, |r| if r == 100 { 60.0 } else { 24.0 });
    s.act("scroll below the next pin", || list.scroll_to_row(500));
    s.settle().unwrap();
    s.act("move the pin from after the window to before it", || {
        active.set(Some(100))
    });
    s.settle().unwrap();
    assert_eq!(list.pinned(), [100]);
    assert_eq!(list.anchor().row, 500);
    assert_pin_height(list, 100, 60.0);
}

#[test]
fn pin_measure_enters_and_leaves_the_window() {
    let list = ListState::new(24.0);
    let height = Signal::new(36.0);
    let mut s = pin_measure_scene(
        list,
        Signal::new(Some(PIN)),
        || 1_000,
        move |r| {
            if r == PIN { height.get() } else { 24.0 }
        },
    );
    s.act("enter the window", || list.scroll_to_row(PIN));
    s.settle().unwrap();
    assert!(list.pinned().is_empty());
    assert_pin_height(list, PIN, 36.0);
    s.act("leave and resize", || {
        list.scroll_to_row(0);
        height.set(52.0);
    });
    s.settle().unwrap();
    assert_eq!(list.pinned(), [PIN]);
    assert_pin_height(list, PIN, 52.0);
}

#[test]
fn pin_measure_removal_drops_its_extent() {
    let list = ListState::new(24.0);
    let count = Signal::new(PIN + 1);
    let mut s = pin_measure_scene(
        list,
        Signal::new(Some(PIN)),
        move || count.get(),
        |r| {
            if r == PIN { 72.0 } else { 24.0 }
        },
    );
    let estimate_with_pin = list.row_height(PIN - 1);
    s.act("remove the pinned row", || count.set(PIN));
    s.settle().unwrap();
    assert!(list.pinned().is_empty());
    assert!(!list.is_measured(PIN));
    assert_eq!(list.extent(), 24.0 * f64::from(u32::try_from(PIN).unwrap()));
    assert!(estimate_with_pin > list.row_height(PIN - 1));
}

#[test]
fn pin_measure_during_user_scroll() {
    let list = ListState::new(24.0);
    let height = Signal::new(24.0);
    let mut s = pin_measure_scene(
        list,
        Signal::new(Some(PIN)),
        || 1_000,
        move |r| {
            if r == PIN { height.get() } else { 24.0 }
        },
    );
    s.hover(100.0, 200.0);
    s.settle().unwrap();
    assert!(s.wheel(48.0));
    s.act("resize before the wheel's UI frame", || height.set(64.0));
    s.settle().unwrap();
    assert_eq!(list.anchor().row, 2);
    assert_eq!(list.view_top(), 48.0);
    assert_pin_height(list, PIN, 64.0);
}

#[test]
fn pin_measure_is_available_in_the_same_layout_hook() {
    let list = ListState::new(24.0);
    list.set_end_space(30.0);
    let active = Signal::new(None);
    let mut s = pin_measure_scene(list, active, || PIN + 1, |r| if r == 800 { 48.0 } else { 24.0 });
    s.act("lay out the end spacer", || list.scroll_to_end());
    s.settle().unwrap();
    let observed = Rc::new(Cell::new(None));
    s.act("observe a pin before the window and an end spacer after it", || {
        let observed = Rc::clone(&observed);
        crate::watch(
            move || (list.rows(), list.view().top, list.row_height(800)),
            move |(rows, top, height), _| {
                if let (Some(pin), Some(last)) = (rows.first(), rows.last()) {
                    observed.set(Some((*pin, *height, *top, last.row)));
                }
            },
        );
        active.set(Some(800));
    });
    s.settle().unwrap();
    assert_eq!(list.pinned(), [800]);
    let (row, measured, top, last) = observed.get().unwrap();
    assert_eq!(row.row, 800);
    assert_eq!(row.height, 48.0);
    assert_eq!(measured, 48.0);
    assert_eq!(f64::from(row.top), list.offset_of(800) - top);
    assert_eq!(last, PIN);
}

#[test]
fn pin_measure_replaced_during_layout() {
    replace_pin_during_layout(100, 72.0, 96.0);
}

fn replace_pin_during_layout(row: u64, old_height: f32, new_height: f32) {
    let first = ListState::new(24.0);
    let list = ListState::new(24.0);
    let active = Signal::new(Some(row));
    let replaced = Signal::new(false);
    let mut s = scenario(move || {
        once::component(move || {
            list.active_from(move || active.get());
            div()
                .width(300.0)
                .child(virtual_each(&first, || 100, std::convert::identity, |_| div().height(24.0)).height(80.0))
                .child(
                    virtual_each(
                        &list,
                        || 160,
                        move |i| if i == row && replaced.get() { 160 } else { i },
                        move |r| {
                            div().height(if r.key() == row {
                                old_height
                            } else if r.key() == 160 {
                                new_height
                            } else {
                                24.0
                            })
                        },
                    )
                    .height(300.0),
                )
        })
        .into_element()
    });
    assert_pin_height(list, row, old_height);
    s.act("replace the pin from an earlier list's layout hook", || {
        crate::watch(
            move || first.view(),
            move |_, _| {
                if replaced.get_untracked() {
                    return;
                }
                list.splice(row, 1, 1);
                replaced.set(true);
                active.set(None);
            },
        );
        first.scroll_to_row(10);
    });
    s.settle().unwrap();
    assert!(list.pinned().is_empty());
    assert!(
        !list.is_measured(row),
        "the replaced item's old pinned measurement survived: {}",
        list.row_height(row)
    );
    s.act("pin the replacement", || active.set(Some(row)));
    s.settle().unwrap();
    assert_pin_height(list, row, new_height);
}

#[test]
fn pin_measure_resize_in_overscan_keeps_the_visible_row() {
    resize_pin_in_overscan(100, 96.0, 6.0);
}

fn resize_pin_in_overscan(row: u64, new_height: f32, offset: f32) {
    let list = ListState::new(24.0);
    let height = Signal::new(24.0);
    let mut s = pin_measure_scene(
        list,
        Signal::new(Some(row)),
        || 1_000,
        move |r| if r == row { height.get() } else { 24.0 },
    );
    let visible = row.saturating_add(2);
    s.act("scroll just past the active row", || {
        list.scroll_to(Anchor {
            row: visible,
            offset,
            ..Anchor::default()
        });
    });
    s.settle().unwrap();
    assert!(list.window().contains(&row));
    assert!(list.pinned().is_empty());
    let row_top = |s: &Scenario| shown_rows(s).into_iter().find(|&(r, _)| r == visible).unwrap().1;
    let before = row_top(&s);
    s.act("grow the active row inside the overscan", || height.set(new_height));
    s.settle().unwrap();
    assert_eq!(list.anchor().row, visible);
    assert_eq!(list.anchor().offset, offset);
    assert_eq!(row_top(&s), before);
    assert_pin_height(list, row, new_height);
}

#[test]
fn pin_measure_seeded_against_cold_layout() {
    const ROWS: usize = 160;
    crate::testing::run_seeded(4, &[666], |seed| {
        let mut rng = crate::testing::Rng::new(seed);
        let list = ListState::new(24.0);
        let active = Signal::new(Some(122));
        let data = Signal::new([24_u16; ROWS]);
        // A frame can measure a row in one pass and drop it from the
        // window in the next. Observe placed boxes before either is lost.
        let placed = Rc::new(RefCell::new([None; ROWS]));
        let observed = Rc::clone(&placed);
        let mut s = pin_measure_page(
            list,
            active,
            || 160,
            move |r| {
                let observed = Rc::clone(&observed);
                div()
                    .height(move || data.with(|h| f32::from(h[usize::try_from(r.index()).unwrap()])))
                    .on_measured(move |crate::Placed { bounds: b, .. }| {
                        observed.borrow_mut()[usize::try_from(r.index_untracked()).unwrap()] = Some(b.height);
                    })
            },
        );
        let mut measured = [None; ROWS];
        let mut fonts = crate::text::TextSystem::new();
        for step in 0..24 {
            if step > 0 {
                let row = [0, 64, 122][usize::try_from(rng.below(3)).unwrap()];
                s.act(format!("pin measure seed {seed} step {step}"), || match step % 3 {
                    1 => {
                        active.set(Some(row));
                        data.update(|h| h[usize::try_from(row).unwrap()] = 24 + u16::try_from(rng.below(40)).unwrap());
                    }
                    2 => list.scroll_to_row(row),
                    _ => data.update(|h| {
                        let current = active.get_untracked().unwrap();
                        h[usize::try_from(current).unwrap()] = 24 + u16::try_from(rng.below(40)).unwrap();
                    }),
                });
                s.settle().unwrap();
            }
            let data = data.get_untracked();
            let cold = crate::layout::layout(
                &div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .children(
                        data.into_iter()
                            .map(|height| div().named("cold-row").flex(Flex::NONE).height(f32::from(height))),
                    )
                    .into_element(),
                300.0,
                400.0,
                &crate::layout::UiState::default(),
                &mut crate::motion::Motion::default(),
                &mut fonts,
            );
            let heights = cold.walk().filter(|n| n.name == Some("cold-row"));
            let shown = shown_rows(&s);
            let current = active.get_untracked().unwrap();
            assert!(shown.iter().any(|&(row, _)| row == current), "active row is laid out");
            let placed = std::mem::replace(&mut *placed.borrow_mut(), [None; ROWS]);
            for (r, (height, node)) in data.into_iter().zip(heights).enumerate() {
                if let Some(px) = placed[r] {
                    assert_eq!(px, node.bounds(OUTSIDE).height, "cold row {r}, step {step}");
                    assert_eq!(px, f32::from(height));
                    measured[r] = Some(u32::from(height) * 64);
                }
            }
            let n = u32::try_from(measured.iter().flatten().count()).unwrap();
            let estimate = (measured.iter().flatten().sum::<u32>() + n / 2) / n;
            let mut prefix = 0_u32;
            for (r, height) in measured.iter().enumerate() {
                let r = u64::try_from(r).unwrap();
                assert_eq!(
                    list.is_measured(r),
                    height.is_some(),
                    "measurement at row {r}, step {step}"
                );
                assert_eq!(
                    list.offset_of(r),
                    f64::from(prefix) / 64.0,
                    "offset at row {r}, step {step}"
                );
                prefix += height.unwrap_or(estimate);
            }
            assert_eq!(list.extent(), f64::from(prefix) / 64.0, "extent at step {step}");
            assert_eq!(
                list_outputs::worklist::visits(&mut s),
                0,
                "idle after pin resize {step}"
            );
        }
        let row = 80_u64.saturating_add(rng.below(50));
        let old_height = 64.0 + f32::from(u16::try_from(rng.below(48)).unwrap());
        let new_height = 32.0 + f32::from(u16::try_from(rng.below(32)).unwrap());
        replace_pin_during_layout(row, old_height, new_height);
        let offset = f32::from(u8::try_from(rng.below(24)).unwrap());
        resize_pin_in_overscan(row, old_height, offset);
    });
}

/// Rows inserted above the reader's row: the anchor follows its key, so the
/// rows in view stay where they were, the same rows, written their new
/// rows of the data.
#[test]
fn rows_inserted_above_keep_the_readers_rows_in_place() {
    let state = ListState::new(30.0);
    let log = Rc::new(Log::default());
    // Keys are ids; the data inserts `shift` ids before the first.
    let shift = Signal::new(0_u64);
    let count = Signal::new(MILLIONS);
    let key = move |i: u64| i.wrapping_sub(shift.get()).wrapping_add(1_000);
    let mut s = scenario(page(state, count, key, &log, Signal::new(true)));
    s.act("to 2 000", || state.scroll_to_row(2_000));
    s.settle().unwrap();
    let top_key = state.anchor().key.unwrap();
    let before: Vec<f32> = shown_rows(&s).into_iter().map(|(_, y)| y).collect();
    let (stats, views) = (structure_stats(), log.total_views());
    s.act("insert 5 rows at the start", || {
        state.splice(0, 0, 5);
        shift.set(5);
        count.set(MILLIONS + 5);
    });
    s.settle().unwrap();
    assert_eq!(state.anchor().key, Some(top_key), "the anchor kept its key");
    assert_eq!(state.anchor().row, 2_005);
    let after = shown_rows(&s);
    let ys: Vec<f32> = after.iter().map(|&(_, y)| y).collect();
    assert_eq!(ys, before, "the rows in view did not move");
    let stats = since(stats);
    assert_eq!((stats.mounts, stats.unmounts), (0, 0), "the same rows: {stats:?}");
    assert_eq!(log.total_views(), views);
    assert!(
        after.iter().all(|&(r, _)| (1_980..2_100).contains(&r)),
        "their new rows: {after:?}"
    );
}

/// Focus moved to a row and a scroll far away asked in the same turn: the
/// row is found by its own key under its row instance's root as the window
/// is worked out, so it is kept built and keeps focus.
#[test]
fn a_row_focused_then_scrolled_away_at_once_keeps_focus() {
    let state = ListState::new(30.0);
    let handles: Rc<RefCell<Map<ElementKey, crate::FocusHandle>>> = Rc::default();
    let h = Rc::clone(&handles);
    let ui = move || {
        let h = Rc::clone(&h);
        div()
            .width(300.0)
            .child(
                virtual_each(
                    &state,
                    || MILLIONS,
                    |i| i,
                    move |r| {
                        let focus = crate::FocusHandle::new();
                        h.borrow_mut().insert(r.key(), focus);
                        div()
                            .height(24.0)
                            .track_focus(focus)
                            .child(text_bound(move || format!("row {}", r.index())))
                    },
                )
                .height(400.0),
            )
            .into_element()
    };
    let mut s = scenario(ui);
    let focus = handles.borrow().get(&3).copied().unwrap();
    s.act("focus row 3 and jump away", || {
        focus.focus();
        state.scroll_to_row(5_000);
    });
    s.settle().unwrap();
    assert!(state.anchor().row >= 5_000, "the window moved");
    assert_eq!(s.read(crate::focus::focused), Some(focus.id()), "row 3 keeps focus");
    assert_eq!(state.focused_row(), Some(3), "kept built, pinned");
}

// ── Round 1 (review K4c r1): plan inputs behind the version ─────────────────

/// Focus handles of a focusable list's rows, by the row of the data each
/// was mounted at (`index_untracked`, so equal keys are told apart).
type Handles = Rc<RefCell<Map<u64, crate::FocusHandle>>>;

/// A list of `rows()` rows keyed `key(i)`, 24 tall each, each row focusable
/// with its handle kept in `handles` by its row when mounted.
fn focusable(
    state: ListState,
    rows: Signal<u64>,
    key: impl Fn(u64) -> ElementKey + Clone + 'static,
    handles: &Handles,
) -> impl Fn() -> Element + Clone + 'static {
    let handles = Rc::clone(handles);
    move || {
        let h = Rc::clone(&handles);
        div()
            .width(300.0)
            .child(
                virtual_each(
                    &state,
                    move || rows.get(),
                    key.clone(),
                    move |r| {
                        let focus = crate::FocusHandle::new();
                        h.borrow_mut().insert(r.index_untracked(), focus);
                        div()
                            .height(24.0)
                            .track_focus(focus)
                            .child(text_bound(move || format!("row {}", r.index())))
                    },
                )
                .height(400.0),
            )
            .into_element()
    }
}

/// The duplicate keys the frames rendered since the last call told.
fn duplicates(s: &mut Scenario) -> Vec<crate::component::DuplicateKey> {
    s.take_reports().into_iter().flat_map(|r| r.duplicate_keys).collect()
}

fn handle(handles: &Handles, row: u64) -> crate::FocusHandle {
    handles.borrow().get(&row).copied().unwrap()
}

/// Opus 1: an identity reorder of a list followed at its end resets the
/// rows built, and the source gives the plan it gave before. That plan is
/// taken in again, so the focused row pinned outside the window stays.
#[test]
fn identity_reorder_at_followed_end_keeps_pinned_focus() {
    for at_end in [false, true] {
        let state = ListState::new(24.0);
        let handles = Handles::default();
        let mut s = scenario(focusable(state, Signal::new(1_000), |i| i, &handles));
        let focus = handle(&handles, 3);
        s.act("focus row 3", || focus.focus());
        s.settle().unwrap();
        s.act("away", || {
            if at_end {
                state.follow_tail(true);
                state.scroll_to_end();
            } else {
                state.scroll_to_row(500);
            }
        });
        s.settle().unwrap();
        assert_eq!(state.pinned(), [3], "at_end={at_end}");
        s.act("identity reorder", || assert!(state.reorder(1_000, Some)));
        s.settle().unwrap();
        assert_eq!(
            s.read(crate::focus::focused),
            Some(focus.id()),
            "at_end={at_end}: focus kept"
        );
        assert_eq!(state.focused_row(), Some(3), "at_end={at_end}");
        assert_eq!(state.pinned(), [3], "at_end={at_end}");
    }
}

/// Opus 2: a row at the window's edge gains focus; the rows kept around it
/// that lie outside the window are pinned with it.
#[test]
fn focus_at_window_edge_with_neighbours() {
    let state = ListState::new(24.0);
    let handles = Handles::default();
    let mut s = scenario(focusable(state, Signal::new(MILLIONS), |i| i, &handles));
    s.act("around 2, far away", || {
        state.keep_around_focus(2);
        state.scroll_to_row(5_000);
    });
    s.settle().unwrap();
    let first = state.window().start;
    assert!(first > 4_000, "{first}");
    let focus = handle(&handles, first);
    s.act("focus the window's first row", || focus.focus());
    s.settle().unwrap();
    assert_eq!(state.focused_row(), Some(first));
    assert_eq!(state.pinned(), [first - 2, first - 1]);
}

/// Codex 1: rows spliced in far above a focused row pinned outside the
/// window: it follows its key to its new row and stays pinned and focused.
#[test]
fn pinned_focus_large_splice() {
    let state = ListState::new(24.0);
    let handles = Handles::default();
    let shift = Signal::new(0_u64);
    let count = Signal::new(10_000_u64);
    let key = move |i: u64| i.wrapping_sub(shift.get());
    let mut s = scenario(focusable(state, count, key, &handles));
    let focus = handle(&handles, 3);
    s.act("focus key 3 and jump", || {
        focus.focus();
        state.scroll_to_row(5_000);
    });
    s.settle().unwrap();
    assert_eq!(state.pinned(), [3]);
    s.act("insert 1 000 rows at the start", || {
        state.splice(0, 0, 1_000);
        shift.set(1_000);
        count.set(11_000);
    });
    s.settle().unwrap();
    assert_eq!(state.anchor().row, 6_000);
    assert_eq!(state.focused_row(), Some(1_003));
    assert_eq!(state.pinned(), [1_003]);
    assert_eq!(s.read(crate::focus::focused), Some(focus.id()));
}

/// Codex 2: the active row set alone, nothing else changed, is built.
#[test]
fn changing_active_alone() {
    let state = ListState::new(24.0);
    let handles = Handles::default();
    let mut s = scenario(focusable(state, Signal::new(10_000), |i| i, &handles));
    s.act("active 900", || state.set_active(Some(900)));
    s.settle().unwrap();
    assert_eq!(state.pinned(), [900]);
    s.act("none active", || state.set_active(None));
    s.settle().unwrap();
    assert!(state.pinned().is_empty());
}

/// Codex 3: rows 3 and 4 share a key; focus on row 4 is row 4's, not the
/// first row with its key.
#[test]
fn duplicate_inside_window_focus() {
    let state = ListState::new(24.0);
    let handles = Handles::default();
    let key = |i: u64| if i == 4 { 3 } else { i };
    let mut s = scenario(focusable(state, Signal::new(1_000), key, &handles));
    let reported = duplicates(&mut s);
    assert_eq!(reported.len(), 1, "{reported:?}");
    let focus = handle(&handles, 4);
    s.act("focus row 4", || focus.focus());
    s.settle().unwrap();
    assert_eq!(state.focused_row(), Some(4));
    // Laid out again with both rows in the window: still row 4.
    s.hover(100.0, 200.0);
    s.wheel(10.0);
    s.settle().unwrap();
    assert_eq!(state.focused_row(), Some(4));
    assert_eq!(s.read(crate::focus::focused), Some(focus.id()));
}

/// Codex 4: the last of 10 000 rows repeats key 9 998, far outside the
/// window: a debug build tells it once, from the whole source.
#[cfg(debug_assertions)]
#[test]
fn duplicate_outside_window() {
    let state = ListState::new(24.0);
    let handles = Handles::default();
    let key = |i: u64| if i == 9_999 { 9_998 } else { i };
    let mut s = scenario(focusable(state, Signal::new(10_000), key, &handles));
    let reported = duplicates(&mut s);
    assert_eq!(reported.len(), 1, "{reported:?}");
    assert_eq!(reported.first().map(|d| (d.key.as_str(), d.count)), Some(("9998", 2)));
    s.act("scroll", || state.scroll_to_row(300));
    s.settle().unwrap();
    let again = duplicates(&mut s);
    assert!(again.is_empty(), "told once per row count: {again:?}");
}

/// The referee: a pin input written past its setter (the version never
/// hears of it) is caught by the layout hook's check, not left to drop a
/// row later.
#[cfg(debug_assertions)]
#[test]
fn a_pin_input_written_untold_is_caught_at_layout() {
    let state = ListState::new(24.0);
    let handles = Handles::default();
    let mut s = scenario(focusable(state, Signal::new(10_000), |i| i, &handles));
    s.act("active 900", || state.set_active(Some(900)));
    s.settle().unwrap();
    assert_eq!(state.pinned(), [900]);
    s.act("active 950, untold", || {
        state.write(|st| st.pins.set_active_untold(Some(950)));
    });
    s.hover(100.0, 200.0);
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        s.wheel(10.0);
        s.settle()
    }));
    let message = match caught {
        Err(p) => p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|m| (*m).to_owned()))
            .unwrap_or_default(),
        Ok(r) => format!("{:?}", r.err()),
    };
    assert!(message.contains("without bumping its version"), "{message}");
}

/// Kept Codex r2: the last of 10 000 keys changed in place, the row count
/// the same, to repeat its neighbour's: told once (D033: the check reads
/// every key tracked).
#[cfg(debug_assertions)]
#[test]
fn a_key_changed_in_place_to_a_duplicate_is_told() {
    let state = ListState::new(24.0);
    let handles = Handles::default();
    let last = Signal::new(9_999_u64);
    let key = move |i: u64| if i == 9_999 { last.get() } else { i };
    let mut s = scenario(focusable(state, Signal::new(10_000), key, &handles));
    assert!(duplicates(&mut s).is_empty());
    s.act("key 9999 becomes 9998", || last.set(9_998));
    s.settle().unwrap();
    let reported = duplicates(&mut s);
    assert_eq!(reported.len(), 1, "{reported:?}");
    assert_eq!(reported.first().map(|d| (d.key.as_str(), d.count)), Some(("9998", 2)));
}

/// Fresh Codex r2 3: a same-length splice past the window replaces the
/// last row with one keyed as its neighbour: told once.
#[cfg(debug_assertions)]
#[test]
fn same_length_offscreen_splice() {
    let state = ListState::new(24.0);
    let handles = Handles::default();
    let last = Signal::new(999_u64);
    let key = move |i: u64| if i == 999 { last.get() } else { i };
    let mut s = scenario(focusable(state, Signal::new(1_000), key, &handles));
    assert!(duplicates(&mut s).is_empty());
    s.act("replace the last row", || {
        state.splice(999, 1, 1);
        last.set(998);
    });
    s.settle().unwrap();
    let reported = duplicates(&mut s);
    assert_eq!(reported.len(), 1, "{reported:?}");
}

/// The whole-source check reads every key once per change of what it
/// read, in a debug build alone; a scroll reads the window's keys only.
#[test]
fn the_key_check_runs_in_debug_alone_and_never_on_scroll() {
    let state = ListState::new(24.0);
    let handles = Handles::default();
    let calls = Rc::new(Cell::new(0_u64));
    let c = Rc::clone(&calls);
    let key = move |i: u64| {
        c.set(c.get().saturating_add(1));
        i
    };
    let mut s = scenario(focusable(state, Signal::new(10_000), key, &handles));
    assert_eq!(
        calls.get() >= 10_000,
        cfg!(debug_assertions),
        "keys read at mount: {}",
        calls.get()
    );
    calls.set(0);
    s.act("scroll", || state.scroll_to_row(5_000));
    s.settle().unwrap();
    assert!(calls.get() < 2_000, "keys read by a scroll: {}", calls.get());
}

/// A source over the check's cap is told once as not checked whole.
#[cfg(debug_assertions)]
#[test]
fn a_source_over_the_key_check_cap_is_told_once() {
    let state = ListState::new(24.0);
    let handles = Handles::default();
    let rows = (1_u64 << 20) + 1;
    let mut s = scenario(focusable(state, Signal::new(rows), |i| i, &handles));
    let reported = duplicates(&mut s);
    assert_eq!(reported.len(), 1, "{reported:?}");
    assert!(
        reported
            .first()
            .is_some_and(|d| d.count == 0 && d.key.starts_with("not checked")),
        "{reported:?}"
    );
    s.act("scroll", || state.scroll_to_row(5_000));
    s.settle().unwrap();
    assert!(duplicates(&mut s).is_empty());
}

/// Fresh Codex r2 1: a list's layout callback sets a sibling list's active
/// row through its setter, mid-pass: legal, the sibling builds it next, and
/// the referee does not take the plan built before as stale.
#[test]
fn sibling_layout_updates_pin() {
    let (first, second) = (ListState::new(24.0), ListState::new(24.0));
    let rows = |r: ListRow| {
        div()
            .height(24.0)
            .child(text_bound(move || format!("row {}", r.index())))
    };
    let mut s = scenario(move || {
        div()
            .width(300.0)
            .child(virtual_each(&first, || 1_000, |i| i, rows).height(200.0))
            .child(virtual_each(&second, || 1_000, |i| i, rows).height(200.0))
            .into_element()
    });
    let once = Cell::new(false);
    crate::watch(
        move || first.view(),
        move |_, _| {
            if once.replace(true) {
                return;
            }
            second.set_active(Some(900));
        },
    );
    s.hover(100.0, 100.0);
    s.wheel(8.0);
    s.settle().unwrap();
    s.settle().unwrap();
    assert_eq!(second.pinned(), [900]);
}

/// Two 1 000-row lists in one page, 200 tall each.
fn two_lists(first: ListState, second: ListState) -> impl Fn() -> Element + Clone + 'static {
    let rows = |r: ListRow| {
        div()
            .height(24.0)
            .child(text_bound(move || format!("row {}", r.index())))
    };
    move || {
        div()
            .width(300.0)
            .child(virtual_each(&first, || 1_000, |i| i, rows).height(200.0))
            .child(virtual_each(&second, || 1_000, |i| i, rows).height(200.0))
            .into_element()
    }
}

/// Codex r4 1: a list's layout callback writes the signal a sibling's
/// active row is read from, mid-pass: the sibling's source tracks it and
/// runs again; the referee does not take the plan built before as stale.
/// In an act, the same write is the control.
#[test]
fn sibling_layout_changes_active_from_signal() {
    for mid_pass in [false, true] {
        let (first, second) = (ListState::new(24.0), ListState::new(24.0));
        let act = Signal::new(None::<u64>);
        second.active_from(move || act.get());
        let mut s = scenario(two_lists(first, second));
        if mid_pass {
            let once = Cell::new(false);
            crate::watch(
                move || first.view(),
                move |_, _| {
                    if once.replace(true) {
                        return;
                    }
                    act.set(Some(900));
                },
            );
        } else {
            s.act("active 900", || act.set(Some(900)));
        }
        s.hover(100.0, 100.0);
        s.wheel(8.0);
        s.settle().unwrap();
        s.settle().unwrap();
        assert_eq!(second.pinned(), [900], "mid_pass={mid_pass}");
    }
}

/// Codex r4 2: the whole-source key check of a list whose state was
/// disposed does nothing when its keys change (no plan worked out from a
/// state that is gone). The check alone: a list left mounted on a disposed
/// state is its owner's bug, apart from this.
#[cfg(debug_assertions)]
#[test]
fn disposed_state_then_duplicate_key() {
    let state = ListState::new(24.0);
    let dup = Signal::new(false);
    let key: Rc<dyn Fn(u64) -> ElementKey> = Rc::new(move |i| if i == 99 && dup.get() { 98 } else { i });
    let source = crate::access::RowSource::of(&key);
    super::check_keys(state, Rc::new(|| 100), key, source);
    assert!(crate::component::take_duplicate_keys().is_empty());
    state.dispose();
    dup.set(true);
    assert!(crate::component::take_duplicate_keys().is_empty());
}

/// What drops the rows built by place while focus may be newer than the
/// last layout (fresh Codex r2 2).
#[derive(Clone, Copy, Debug)]
enum Discard {
    /// One row inserted at the start.
    Splice,
    /// The rows reversed.
    Reorder,
}

/// Focus moved to row 3 in the same turn as `discard` and a jump away: the
/// row holding focus is found where it is now, before the rows built are
/// dropped, and followed through.
#[test]
fn focus_then_discard_in_one_turn() {
    for discard in [Discard::Splice, Discard::Reorder] {
        let state = ListState::new(24.0);
        let handles = Handles::default();
        let (shift, reversed) = (Signal::new(0_u64), Signal::new(false));
        let count = Signal::new(10_000_u64);
        let key = move |i: u64| {
            if reversed.get() {
                9_999_u64.wrapping_sub(i)
            } else {
                i.wrapping_sub(shift.get())
            }
        };
        let mut s = scenario(focusable(state, count, key, &handles));
        let focus = handle(&handles, 3);
        let expected = match discard {
            Discard::Splice => 4,
            Discard::Reorder => 9_996,
        };
        s.act("focus, discard, jump", || {
            focus.focus();
            match discard {
                Discard::Splice => {
                    state.splice(0, 0, 1);
                    shift.set(1);
                    count.set(10_001);
                }
                Discard::Reorder => {
                    assert!(state.reorder(10_000, |p| Some(9_999 - p)));
                    reversed.set(true);
                }
            }
            state.scroll_to_row(5_000);
        });
        s.settle().unwrap();
        assert_eq!(state.focused_row(), Some(expected), "{discard:?}");
        assert_eq!(state.pinned(), [expected], "{discard:?}");
        assert_eq!(s.read(crate::focus::focused), Some(focus.id()), "{discard:?}");
    }
}

/// Turns of a chat, each many screens tall: forty paragraphs that wrap, one box fixed between them.
fn chat_scene(list: ListState, width: Signal<f32>, shown: Signal<bool>, open: Signal<bool>) -> Scenario {
    let ui = move || {
        once::component(move || {
            div().child(
                div()
                    .width(move || width.get())
                    .height(400.0)
                    .display(move || if shown.get() { Display::Block } else { Display::None })
                    .child(
                        virtual_each(
                            &list,
                            || 30,
                            std::convert::identity,
                            move |r| {
                                let first = r.key().saturating_mul(100);
                                div().padding(8.0).children((0..40).map(move |i| {
                                    let more = (first, i) == (1200, 3);
                                    div()
                                        .padding_bottom(6.0)
                                        .child(crate::text(format!(
                                            "row {} {}",
                                            first.saturating_add(i),
                                            "words that wrap at another place in a narrower column ".repeat(6)
                                        )))
                                        .child(div().height(move || if more && open.get() { 500.0 } else { 30.0 }))
                                }))
                            },
                        )
                        .height(400.0),
                    ),
            )
        })
        .into_element()
    };
    let mut s = Scenario::measuring(ui, 900, 500, 1.0).unwrap();
    s.frame("first").unwrap();
    s
}

/// The paragraph at the viewport's top, and the share of it above that.
fn read_at_top(s: &Scenario) -> (u64, f32) {
    s.last()
        .walk()
        .filter_map(|n| match &n.content {
            Content::Text { content, .. } => {
                let row = content.strip_prefix("row ")?.split(' ').next()?.parse().ok()?;
                let b = crate::testing::window_bounds(s.last(), n);
                (b.bottom() > 0.0).then_some((row, -b.y / b.height))
            }
            _ => None,
        })
        .next()
        .expect("a paragraph")
}

#[test]
fn what_is_read_in_a_tall_row_stays_at_another_width() {
    let list = ListState::new(100.0);
    list.follow_tail(true);
    let (width, shown, open) = (Signal::new(700.0), Signal::new(true), Signal::new(false));
    let mut s = chat_scene(list, width, shown, open);
    s.act("read in the middle of a turn", || {
        list.scroll_to(Anchor {
            row: 12,
            offset: 2310.0,
            ..Anchor::default()
        })
    });
    s.settle().unwrap();
    let before = read_at_top(&s);
    assert!(
        before.0 / 100 == 12 && before.0 % 100 > 5,
        "in the turn's middle: {before:?}"
    );
    let same = |s: &Scenario, what: &str| {
        let now = read_at_top(s);
        // To a line: what is above the first line shown, in shares of a paragraph of six lines or more.
        assert!(
            now.0 == before.0 && (now.1 - before.1).abs() < 0.17,
            "{what}: {before:?} is now {now:?}"
        );
    };
    for to in [340.0, 420.0, 365.0, 610.0, 250.0, 700.0] {
        s.act(format!("the column is {to} px wide"), || width.set(to));
        s.settle().unwrap();
        assert_eq!(list.view().width, to);
        same(&s, &format!("{to} px"));
    }
    s.act("a box above it in the turn opens", || open.set(true));
    s.settle().unwrap();
    same(&s, "a box above it opened");
    s.act("the list is hidden", || shown.set(false));
    s.settle().unwrap();
    s.act("and its room is narrower as it comes back", || {
        width.set(400.0);
        shown.set(true);
    });
    s.settle().unwrap();
    same(&s, "shown again");
}

#[test]
fn a_list_at_its_end_is_at_its_end_at_another_width() {
    let list = ListState::new(100.0);
    list.follow_tail(true);
    let (width, shown) = (Signal::new(700.0), Signal::new(true));
    let mut s = chat_scene(list, width, shown, Signal::new(false));
    s.act("to the end", || list.scroll_to_end());
    s.settle().unwrap();
    for to in [340.0, 700.0, 250.0, 640.0] {
        s.act(format!("the column is {to} px wide"), || width.set(to));
        s.settle().unwrap();
        assert_eq!(list.view().width, to);
        assert!(list.is_at_end(), "{to} px");
    }
    s.act("hidden", || shown.set(false));
    s.settle().unwrap();
    s.act("shown narrower", || {
        width.set(400.0);
        shown.set(true);
    });
    s.settle().unwrap();
    assert!(list.is_at_end(), "shown again");
    // Close to the end is not at it: a wider column brings the end nearer.
    s.act("up from the end", || {
        list.scroll_to(Anchor {
            row: 29,
            offset: 3000.0,
            ..Anchor::default()
        })
    });
    s.settle().unwrap();
    let before = read_at_top(&s).0;
    s.act("wide", || width.set(700.0));
    s.settle().unwrap();
    assert_eq!(read_at_top(&s).0, before);
    assert!(!list.is_at_end());
}
