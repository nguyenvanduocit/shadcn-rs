//! ADR-0054. The referee observes the presented tree and owns the data model.
use super::*;
use crate::app::LeftOver;
use crate::list::virtual_list::LIST_STEPS;
use crate::list::{Edge, Hold, RowLayout, Stick};
use crate::reactive::{Effect, Scope, watch};

mod feedback;
mod tolerance;
pub(super) mod worklist;

#[test]
fn class2_feedback_loop_names_the_effect_at_the_pass_limit() {
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    let effect = watch(
        move || list.view().top,
        move |top, _| {
            list.scroll_to_row(if *top > 0.0 { 0 } else { 1 });
        },
    );
    scene.act("start feedback", || list.scroll_to_row(1));
    scene.frame("bounded").unwrap();
    scene.frame("told a frame late").unwrap();
    assert_eq!(scene.left_over(), &[(LeftOver::Output, Some(effect.created_at()))]);
    effect.dispose();
    scene.settle().unwrap();
    scene.frame("at rest").unwrap();
    assert!(scene.left_over().is_empty());
}

/// A list 100 px high in which row 92 grows by 20 px each time it is
/// measured, up to 200, a box as high as the list's offset beside it when `beside`, and
/// an effect that takes the list to row 2, 3 and then `last`, a round each.
fn three_more_rounds(last: u64, beside: bool) -> (Scenario, Effect) {
    let list = ListState::new(20.0);
    let mut scene = hundred(move || {
        let rows = virtual_each(
            &list,
            || 100,
            |i| i,
            |row| {
                let (height, late) = (Signal::new(20.0_f32), row.index() == 92);
                div().height(move || height.get()).on_measured(move |p| {
                    if late && p.bounds.height < 200.0 {
                        height.set(p.bounds.height + 20.0);
                    }
                })
            },
        );
        let offset = move || {
            if beside {
                crate::convert::f64_to_f32(list.view().top)
            } else {
                1.0
            }
        };
        div()
            .height(100.0)
            .child(rows.height(100.0))
            .child(div().height(offset).width(5.0))
            .into_element()
    });
    // Its thumb is drawn with the values held back.
    scene.act("no thumb", || list.hide_scrollbar(true));
    scene.settle().unwrap();
    let steps = watch(
        move || list.view().top,
        move |top, _| match *top {
            20.0 => list.scroll_to_row(2),
            40.0 => list.scroll_to_row(3),
            60.0 => list.scroll_to_row(last),
            _ => {}
        },
    );
    scene.act("start", || list.scroll_to_row(1));
    (scene, steps)
}

#[test]
fn class2_a_frame_that_ends_right_in_its_last_round_reports_nothing() {
    let (mut scene, steps) = three_more_rounds(4, false);
    for frame in ["right in the fourth round", "told", "at rest"] {
        scene.frame(frame).unwrap();
        assert_eq!(scene.left_over(), &[], "{frame}");
    }
    steps.dispose();
}

#[test]
fn class2_what_is_drawn_a_frame_late_names_the_effect_of_the_last_round() {
    let (mut scene, steps) = three_more_rounds(4, true);
    scene.frame("the box has the offset of a round before").unwrap();
    assert_eq!(scene.left_over(), &[]);
    scene.frame("told").unwrap();
    assert_eq!(scene.left_over(), &[(LeftOver::Output, Some(steps.created_at()))]);
    scene.frame("at rest").unwrap();
    assert_eq!(scene.left_over(), &[]);
    steps.dispose();
}

#[test]
fn class2_a_row_measured_in_the_last_round_is_reported_by_its_size() {
    let (mut scene, steps) = three_more_rounds(90, false);
    // Drawn with a height it no longer has: a cold frame differs in that row.
    scene.check_cold(false);
    scene.frame("row 92 still grows").unwrap();
    // The offset of the list that moved for it is named as well.
    let left = scene.left_over();
    assert!(left.iter().all(|&(what, _)| what == LeftOver::Size), "{left:?}");
    assert!(
        left.iter().any(|(_, at)| at.is_some_and(|at| at.file() == file!())),
        "{left:?}"
    );
    for _ in 0..3 {
        scene.settle().unwrap();
    }
    scene.frame("at rest").unwrap();
    assert_eq!(scene.left_over(), &[]);
    steps.dispose();
}

/// A list that never agrees with itself ends its frame at the last round
/// kept for lists, and rests: it lays out again for an edit, not for the
/// frames after.
#[test]
fn class2_a_list_that_never_settles_stops_at_eight_rounds_and_rests() {
    use crate::app::FEEDBACK_PASSES;
    use crate::list::virtual_list::{BROKEN, Broken};
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    let rounds = |scene: &mut Scenario| {
        let before = FEEDBACK_PASSES.with(Cell::get);
        scene.frame("a frame").unwrap();
        FEEDBACK_PASSES.with(Cell::get) - before
    };
    BROKEN.set(Some(Broken::NeverPlaced));
    for row in [1, 2] {
        scene.act("edit", || list.scroll_to_row(row));
        let first = rounds(&mut scene);
        let [(LeftOver::List, Some(rows))] = scene.left_over() else {
            panic!("{:?}", scene.left_over());
        };
        assert_eq!(rows.file(), file!());
        let frames: Vec<_> = std::iter::once(first)
            .chain((1..6).map(|_| rounds(&mut scene)))
            .collect();
        assert_eq!(scene.left_over(), &[], "at rest");
        assert_eq!(frames[0], 8, "{frames:?}");
        assert!(frames[3..].iter().all(|&n| n <= 1), "at rest: {frames:?}");
        assert_eq!(frame_anchor(&scene, 100, |_| 20.0).row, row);
    }
    BROKEN.set(None);
}

#[test]
fn class37_row_follows_its_key_and_releases_on_input() {
    let list = ListState::new(20.0);
    let shift = Signal::new(0);
    let mut scene = hundred(move || {
        virtual_each(
            &list,
            move || 100_u64.saturating_add(shift.get()),
            move |i| i.wrapping_sub(shift.get()),
            |_| div().height(20.0),
        )
        .height(100.0)
        .into_element()
    });
    scene.act("hold", || {
        list.set_stick(at(50, Edge::Center, Hold::WhileGrowing, false))
    });
    scene.settle().unwrap();
    assert_eq!(list.view().top, 954.0);
    scene.act("prepend", || {
        list.splice(0, 0, 5);
        shift.set(5);
    });
    scene.settle().unwrap();
    assert_eq!(list.view().top, 1054.0);
    assert!(matches!(
        list.stick(),
        Stick::Row {
            row: 55,
            key: Some(50),
            ..
        }
    ));
    // A source edit can move the key without an explicit splice.
    scene.act("insert above", || shift.set(6));
    scene.frame("key moved").unwrap();
    assert_eq!(list.view().top, 1074.0);
    assert!(matches!(
        list.stick(),
        Stick::Row {
            row: 56,
            key: Some(50),
            ..
        }
    ));
    scene.act("remove above", || shift.set(5));
    scene.settle().unwrap();
    scene.hover(10.0, 10.0);
    scene.wheel(-12.0);
    scene.settle().unwrap();
    assert_eq!(list.stick(), Stick::Free);
    assert_eq!(list.view().top, 1042.0);
    scene.act("one shot", || {
        list.set_stick(Stick::Row {
            row: 104,
            key: Some(99),
            edge: Edge::Start,
            margin: 6.0,
            hold: Hold::UntilPlaced,
            then_end: false,
        })
    });
    scene.settle().unwrap();
    assert_eq!(list.view().top, 2074.0);
    assert_eq!(list.stick(), Stick::Free);
    scene.frame("rest").unwrap();
    assert_eq!(list.view().top, 2074.0);
    scene.act("replace", || list.scroll_to_row(1));
    scene.settle().unwrap();
    assert_eq!(list.end_space(), 0.0);
    scene.act("append and hold in the same turn", || {
        shift.set(6);
        list.set_stick(Stick::Row {
            row: 105,
            key: Some(99),
            edge: Edge::Start,
            margin: 6.0,
            hold: Hold::WhileGrowing,
            then_end: false,
        });
    });
    scene.frame("appended").unwrap();
    assert_eq!(list.view().top, 2094.0);
    assert_eq!(list.end_space(), 74.0);
    scene.act("remove held key", || {
        list.splice(105, 1, 0);
        shift.set(5);
    });
    scene.settle().unwrap();
    assert_eq!(list.stick(), Stick::Free);
}

fn at(row: u64, edge: Edge, hold: Hold, then_end: bool) -> Stick {
    Stick::Row {
        row,
        key: Some(row),
        edge,
        margin: 6.0,
        hold,
        then_end,
    }
}

fn hundred(page: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(page, 300, 100, 1.0).unwrap();
    s.settle().unwrap();
    s
}

fn simple(list: ListState) -> Scenario {
    hundred(move || {
        virtual_each(&list, || 100, |i| i, |_| div().height(20.0))
            .height(100.0)
            .into_element()
    })
}

#[test]
fn class1_panicking_owner_leaves_a_complete_publication() {
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    let seen = Rc::new(Cell::new(0.0));
    let out = seen.clone();
    let bad = watch(move || list.view().top, |_, _| panic!("owner failed"));
    let good = Effect::new(move || out.set(list.view().top));
    scene.act("jump", || list.scroll_to_row(30));
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scene.settle().unwrap()));
    bad.dispose();
    assert!(failed.is_err());
    assert_eq!(seen.get(), 600.0);
    assert!(list.rows().iter().any(|r| r.row == 30 && r.top == 0.0));
    scene.act("again", || list.scroll_to_row(10));
    scene.settle().unwrap();
    assert_eq!(seen.get(), 200.0);
    good.dispose();
}

#[test]
fn class2_owner_can_replace_stick_in_the_same_frame() {
    let list = ListState::new(20.0);
    let focus = crate::FocusHandle::new();
    let mut scene = hundred(move || {
        virtual_each(&list, || 100, |i| i, |_| div().height(20.0))
            .height(100.0)
            .track_focus(focus)
            .on_key_down(move |event| {
                if event.is(crate::events::NamedKey::Home) {
                    list.scroll_to_row(0);
                    return true;
                }
                false
            })
            .into_element()
    });
    let owner = watch(
        move || list.view().top,
        move |top, _| {
            if *top == 20.0 {
                list.set_stick(Stick::End);
                list.scroll_to_end();
            }
        },
    );
    scene.act("one row", || list.scroll_to_row(1));
    scene.frame("feedback").unwrap();
    assert_eq!(frame_anchor(&scene, 100, |_| 20.0).row, 95);
    assert_eq!(list.stick(), Stick::End);
    assert_eq!(list.view().top, 1900.0);
    owner.dispose();

    scene.hover(10.0, 10.0);
    scene.wheel(10.0);
    scene.frame("show thumb").unwrap();
    let thumb = scene
        .last()
        .walk()
        .find(|n| n.name == Some("virtual-list-thumb"))
        .unwrap()
        .bounds(OUTSIDE);
    let x = thumb.x + thumb.width * 0.5;
    let y = thumb.y + thumb.height * 0.5;
    scene.drag((x, y), (x, y - 35.0));
    scene.frame("drag away").unwrap();
    assert_eq!(list.stick(), Stick::Free);
    let anchor = frame_anchor(&scene, 100, |_| 20.0);
    assert!(anchor.row < 95);
    assert_eq!(list.anchor(), anchor);

    scene.act("follow again", || {
        focus.focus();
        list.set_stick(Stick::End);
        list.scroll_to_end();
    });
    scene.frame("at end").unwrap();
    assert_eq!(list.stick(), Stick::End);
    scene.press(crate::events::NamedKey::Home, crate::events::Modifiers::default());
    scene.frame("keyboard scroll").unwrap();
    assert_eq!(list.stick(), Stick::Free);
    assert_eq!(frame_anchor(&scene, 100, |_| 20.0).row, 0);
}

#[test]
fn class3_dispose_a_queued_owner() {
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    let scope = Scope::new();
    let first = watch(move || list.view().top, move |_, _| scope.dispose());
    let calls = Rc::new(Cell::new(0_u32));
    let out = calls.clone();
    scope.run(|| watch(move || list.rows(), move |_, _| out.set(out.get().saturating_add(1))));
    for i in [40, 50] {
        scene.act("replace window", || list.scroll_to_row(i));
        scene.settle().unwrap();
        assert!(!scope.is_alive());
        assert_eq!(calls.get(), 0);
    }
    first.dispose();
}

fn sibling_requests(row: u64, room: f32, cold: bool) {
    let [a, b, c] = std::array::from_fn(|_| ListState::new(20.0));
    let mut scene = scenario(move || {
        let list = |state: ListState| virtual_each(&state, || 8, |i| i, |_| div().height(20.0)).height(100.0);
        div()
            .width(300.0)
            .child(list(a))
            .child(list(b))
            .child(list(c))
            .into_element()
    });
    scene.check_cold(cold);
    let writes = Rc::new(RefCell::new(Vec::new()));
    let observed = Rc::new(RefCell::new(Vec::new()));
    let scope = Scope::new();
    scope.run(|| {
        for (sender, value) in [(a, room), (c, 0.0)] {
            let log = writes.clone();
            watch(
                move || sender.view().top,
                move |_, _| {
                    log.borrow_mut().push(value);
                    b.set_end_space(value);
                },
            );
        }
        let log = observed.clone();
        Effect::new(move || log.borrow_mut().push(b.view().end_space));
    });
    // A requests and C cancels during one walk of an already laid-out
    // frame. B never builds a spacer, even though its hook runs between them.
    scene.act("sibling requests", || {
        a.scroll_to_row(row);
        c.scroll_to_row(row);
    });
    scene.frame("walk siblings").unwrap();
    assert_eq!(*writes.borrow(), [room, 0.0]);
    let middle = scene
        .last()
        .walk()
        .filter(|n| n.name == Some("virtual-list-viewport"))
        .nth(1)
        .unwrap();
    assert_eq!(middle.scroll(OUTSIDE).unwrap().max.1, 60.0);
    assert_eq!(*observed.borrow(), [0.0]);
    scope.dispose();
}

#[test]
fn publish_only_the_room_that_was_laid_out() {
    sibling_requests(1, 40.0, crate::app::cold_check_asked());
}

// The virtual scrollbar in primitives/tests/structure.rs uses a 140 px
// track and an 18 px minimum thumb, even in a rebased million-row list.
fn distant_window() -> (Scenario, ListState) {
    let list = ListState::new(28.0);
    list.set_prefetch(12.0 * 28.0);
    list.hide_scrollbar(true);
    let mut scene = Scenario::measuring(
        move || {
            virtual_each(&list, || 1_000_000, |i| i, |_| div().height(28.0))
                .height(140.0)
                .into_element()
        },
        200,
        140,
        1.0,
    )
    .unwrap();
    scene.settle().unwrap();
    scene.act("far", || list.scroll_to_row(700_000));
    scene.settle().unwrap();
    (scene, list)
}

fn frame_max(scene: &Scenario) -> f64 {
    let viewport = scene
        .last()
        .walk()
        .find(|n| n.name == Some("virtual-list-viewport"))
        .unwrap();
    f64::from(viewport.scroll(OUTSIDE).unwrap().max.1)
}

#[test]
fn published_manual_room_matches_the_change_to_the_settled_range() {
    let (mut scene, list) = distant_window();
    let before = frame_max(&scene);
    scene.act("beyond the spacer limit", || list.set_end_space(134_217_728.0));
    scene.frame("settled range").unwrap();
    let view = list.view();
    let delta = frame_max(&scene) - before;
    assert_eq!(view.top, 19_600_000.0);
    assert!(
        (view.end_space - delta).abs() < 16.0,
        "published={} range_delta={delta}",
        view.end_space
    );
    assert_eq!(view.end_space, 67_108_864.0 - 1.0 / 64.0);
}

#[test]
fn class9_34_57_derived_thumb_follows_end_space_alone() {
    let (mut scene, list) = distant_window();
    let thumb = list.derive(move |view, _| {
        let total = view.extent + view.end_space;
        let track = f64::from(view.viewport);
        let length = (track * track / total).max(18.0);
        (track - length) * view.top / (total - track)
    });
    let observed = Rc::new(Cell::new(0.0));
    let out = observed.clone();
    let owner = Effect::new(move || out.set(thumb.get()));
    let before = observed.get();
    assert!((before - 85.40043).abs() < 0.001, "{before}");
    scene.act("extend just the end", || list.set_end_space(28_000_000.0));
    scene.frame("same-frame thumb").unwrap();
    let after = observed.get();
    assert!((after - 42.70011).abs() < 0.001, "thumb offset {before} -> {after}");
    owner.dispose();
}

#[test]
fn class9_57_end_space_reads_the_settled_publication() {
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    let scope = Scope::new();
    let runs = scope.run(|| counter(move || list.end_space()));
    scene.act("request space", || {
        list.set_end_space(40.0);
        assert_eq!(list.end_space(), 0.0);
    });
    scene.frame("applied").unwrap();
    assert_eq!((list.end_space(), runs.get()), (40.0, 2));
    scene.act("same settled space", || {
        list.set_end_space(20.0);
        list.set_end_space(40.0);
    });
    scene.frame("unchanged").unwrap();
    assert_eq!((list.end_space(), runs.get()), (40.0, 2));
    scene.act("remove space", || list.set_end_space(0.0));
    scene.frame("natural end").unwrap();
    assert_eq!((list.end_space(), runs.get()), (0.0, 3));
    scope.dispose();
}

#[test]
fn class9_57_metadata_changes_without_geometry() {
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    let marked = Signal::new(0);
    let evaluations = Rc::new(Cell::new(0_u32));
    let count = evaluations.clone();
    let visible = list.derive(move |view, rows| {
        count.set(count.get().saturating_add(1));
        let key = marked.get();
        rows.iter()
            .any(|r| r.row == key && r.top < view.viewport && r.top + r.height > 0.0)
    });
    let broken = list.derive(move |view, rows| {
        let key = marked.get_untracked();
        rows.iter()
            .any(|r| r.row == key && r.top < view.viewport && r.top + r.height > 0.0)
    });
    assert_eq!(evaluations.get(), 0);
    let values = Rc::new(Cell::new((false, false)));
    let out = values.clone();
    let owner = Effect::new(move || out.set((visible.get(), broken.get())));
    assert_eq!(values.get(), (true, true));
    scene.act("metadata alone", || marked.set(40));
    scene.settle().unwrap();
    assert_eq!(values.get(), (false, true), "the opaque variant missed the edit");
    scene.act("now scroll", || list.scroll_to_row(40));
    scene.settle().unwrap();
    assert!(values.get().0);
    assert_eq!(evaluations.get(), 3);
    owner.dispose();
}

#[test]
fn class37_hold_growing_row_until_the_reply_outgrows_the_room() {
    let list = ListState::new(20.0);
    let reply = Signal::new(20.0);
    let mut scene = hundred(move || {
        virtual_each(
            &list,
            || 8,
            |i| i,
            move |r| div().height(move || if r.key() == 7 { reply.get() } else { 20.0 }),
        )
        .height(100.0)
        .into_element()
    });
    let turn = at(6, Edge::Start, Hold::WhileGrowing, true);
    scene.act("anchor", || list.set_stick(turn));
    let retired_without_placement = list.anchor();
    for (h, top, space, stick) in [
        (20.0, 114.0, 54.0, turn),
        (50.0, 114.0, 24.0, turn),
        (100.0, 140.0, 0.0, Stick::End),
        (120.0, 160.0, 0.0, Stick::End),
    ] {
        scene.act("reply", || reply.set(h));
        scene.frame("grow").unwrap();
        let anchor = frame_anchor(&scene, 8, |i| if i == 7 { h } else { 20.0 });
        assert_ne!(anchor, retired_without_placement);
        assert_eq!(anchor, list.anchor());
        assert_eq!(
            20.0 * f32::from(u16::try_from(anchor.row).unwrap()) + anchor.offset,
            top
        );
        assert_eq!(list.end_space(), space);
        assert_eq!(list.stick(), stick);
    }
    // A jump to the followed end and a jump that wrongly clears follow
    // look the same until the next append. Inspect the presented anchor.
    for (broken, height) in [(false, 140.0), (true, 160.0)] {
        scene.act("programmatic end", || {
            if broken {
                list.set_stick(Stick::Free);
            }
            list.scroll_to_end();
        });
        scene.frame("jump").unwrap();
        scene.act("more reply", || reply.set(height));
        scene.frame("after jump").unwrap();
        let seen = frame_anchor(&scene, 8, |i| if i == 7 { height } else { 20.0 });
        assert_eq!(seen.row, 7);
        assert_eq!(seen.offset == height - 100.0, !broken);
    }
}

fn hold_start(row: u64, hold: Hold, then_end: bool) -> Stick {
    Stick::Row {
        row,
        key: Some(row),
        edge: Edge::Start,
        margin: 0.0,
        hold,
        then_end,
    }
}

fn wheel(list: ListState, delta: f32) {
    list.scroll()
        .unwrap()
        .wheel((0, crate::compositor::motion::units(delta)));
}

#[test]
fn class37_free_keeps_the_presented_anchor() {
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    scene.act("last row", || list.set_stick(hold_start(99, Hold::WhileGrowing, false)));
    scene.frame("hold").unwrap();
    let before = frame_anchor(&scene, 100, |_| 20.0);
    assert_eq!((before.row, before.offset, list.end_space()), (99, 0.0, 80.0));
    scene.act("let go", || list.set_stick(Stick::Free));
    scene.frame("released").unwrap();
    assert_eq!(frame_anchor(&scene, 100, |_| 20.0), before);
    assert_eq!(
        (list.view().top, list.end_space(), list.stick()),
        (1980.0, 80.0, Stick::Free)
    );
    scene.act("part way back", || wheel(list, -20.0));
    scene.frame("moved").unwrap();
    assert_eq!((list.view().top, list.end_space()), (1960.0, 60.0));
}

#[test]
fn class37_exact_fit_then_shrink_keeps_the_growing_hold() {
    let list = ListState::new(20.0);
    let reply = Signal::new(20.0);
    let mut scene = hundred(move || {
        virtual_each(
            &list,
            || 8,
            |i| i,
            move |r| div().height(move || if r.key() == 7 { reply.get() } else { 20.0 }),
        )
        .height(100.0)
        .into_element()
    });
    let hold = hold_start(6, Hold::WhileGrowing, true);
    scene.act("start turn", || list.set_stick(hold));
    scene.frame("turn").unwrap();
    scene.act("exact fit", || reply.set(80.0));
    scene.frame("fit").unwrap();
    let at_fit = list.stick();
    scene.act("shrink", || reply.set(40.0));
    scene.frame("shorter").unwrap();
    let anchor = frame_anchor(&scene, 8, |i| if i == 7 { 40.0 } else { 20.0 });
    assert_eq!(
        (at_fit, anchor.row, list.view().top, list.end_space()),
        (hold, 6, 120.0, 40.0)
    );
    assert_eq!(list.stick(), hold);
}

#[test]
fn class2_scroll_outputs_defer_the_final_permitted_pass() {
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    let log = Rc::new(RefCell::new(Vec::new()));
    let seen = log.clone();
    let steps = watch(
        move || list.view().top,
        move |top, _| {
            seen.borrow_mut().push(*top);
            match *top {
                20.0 => list.scroll_to_row(2),
                40.0 => list.scroll_to_row(3),
                60.0 => list.scroll_to_row(4),
                _ => {}
            }
        },
    );
    scene.act("start", || list.scroll_to_row(1));
    scene.frame("settled on fourth pass").unwrap();
    assert_eq!(frame_anchor(&scene, 100, |_| 20.0).row, 4);
    assert_eq!(*log.borrow(), [20.0, 40.0, 60.0]);
    scene.frame("first feedback after the cap").unwrap();
    assert_eq!(*log.borrow(), [20.0, 40.0, 60.0, 80.0]);
    // The rows were right in the first frame; the scrollbar's thumb was not.
    assert_eq!(scene.left_over(), &[(LeftOver::Output, Some(steps.created_at()))]);
    steps.dispose();
}

fn feedback_with_telemetry(row: u64, cold: bool) {
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    scene.check_cold(cold);
    let telemetry = Signal::new(0.0);
    let passive = watch(move || list.view().top, move |top, _| telemetry.set(*top));
    let cycle = watch(
        move || list.view().top,
        move |top, _| list.scroll_to_row(if *top > 0.0 { 0 } else { row }),
    );
    scene.act("start cycle", || list.scroll_to_row(row));
    scene.frame("bounded").unwrap();
    scene.frame("told a frame late").unwrap();
    let faults: Vec<_> = scene.left_over().iter().filter_map(|&(_, site)| site).collect();
    cycle.dispose();
    passive.dispose();
    assert_ne!(passive.created_at(), cycle.created_at());
    assert!(faults.contains(&cycle.created_at()), "{faults:?}");
    assert!(faults.contains(&passive.created_at()), "{faults:?}");
    assert_eq!(faults.len(), 2);
}

#[test]
fn class2_feedback_names_the_cycle_after_a_passive_writer() {
    feedback_with_telemetry(1, crate::app::cold_check_asked());
}

fn return_and_append(manual: bool) {
    let list = ListState::new(20.0);
    let count = Signal::new(100);
    let mut scene = hundred(move || {
        virtual_each(&list, move || count.get(), |i| i, |_| div().height(20.0))
            .height(100.0)
            .into_element()
    });
    let space = if manual { 40.0 } else { 0.0 };
    scene.act("enable follow", || {
        list.follow_tail(true);
        list.set_end_space(space);
        list.scroll_to_end();
    });
    scene.frame("tail").unwrap();
    assert_eq!(list.view().top, 1900.0 + f64::from(space));
    scene.act("leave", || {
        if manual {
            wheel(list, -40.0);
        } else {
            list.set_stick(hold_start(93, Hold::UntilPlaced, false));
        }
    });
    scene.frame("away").unwrap();
    assert_eq!(list.stick(), Stick::Free);
    scene.act("return", || wheel(list, 200.0));
    scene.frame("back").unwrap();
    assert_eq!(list.view().top, 1900.0 + f64::from(space));
    let on_return = list.stick();
    scene.act("append", || count.set(105));
    scene.frame("longer").unwrap();
    assert_eq!((on_return, list.view().top), (Stick::End, 2000.0 + f64::from(space)));
    assert_eq!(list.anchor(), frame_anchor(&scene, 105, |_| 20.0));
}

#[test]
fn class37_one_shot_preserves_follow_permission() {
    return_and_append(false);
}

#[test]
fn class37_manual_end_space_rearms_follow_on_return() {
    return_and_append(true);
}

#[test]
fn class37_plain_scroll_follows_releases_and_rearms() {
    let h = crate::scroll::ScrollHandle::new();
    let height = Signal::new(300.0);
    h.follow_end(true);
    h.scroll_to_end();
    let mut scene = hundred(move || {
        div()
            .height(100.0)
            .overflow_y(Overflow::Scroll)
            .track_scroll(&h)
            .child(div().height(move || height.get()))
            .into_element()
    });
    scene.hover(10.0, 10.0);
    for (wheel, size, y) in [
        (0.0, 320.0, 220.0),
        (-20.0, 340.0, 200.0),
        (60.0, 340.0, 240.0),
        (0.0, 400.0, 300.0),
    ] {
        if wheel != 0.0 {
            scene.wheel(wheel);
        }
        scene.act("grow", || height.set(size));
        scene.settle().unwrap();
        assert_eq!(h.offset().1, y);
    }
    scene.act("disable", || {
        h.follow_end(false);
        height.set(480.0);
    });
    scene.settle().unwrap();
    assert_eq!(h.offset().1, 300.0);
}

// Keep equality independent of ListView's publication guard.
#[derive(Debug, PartialEq, Clone)]
struct Geometry {
    width: f32,
    viewport: f32,
    top: f64,
    extent: f64,
    end_space: f64,
}

#[derive(Debug, PartialEq, Clone)]
struct Snapshot {
    view: Geometry,
    rows: Rc<[RowLayout]>,
    focus: Option<u64>,
    stick: Stick,
    wheels: u64,
}

fn read(list: ListState) -> Snapshot {
    let view = list.view();
    Snapshot {
        view: Geometry {
            width: view.width,
            viewport: view.viewport,
            top: view.top,
            extent: view.extent,
            end_space: view.end_space,
        },
        rows: list.rows(),
        focus: list.focused_row(),
        stick: list.stick(),
        wheels: list.wheels(),
    }
}

// The fixture prints the source index, including on the second occurrence.
// Its 24px row pitch is independent of the engine's height tree and pivot.
#[derive(Debug, PartialEq)]
struct PresentedRow {
    row: u64,
    key: u64,
    y: f32,
    height: f32,
    focus: Option<crate::focus::FocusId>,
}

fn presented(frame: &crate::layout::Frame) -> (Vec<PresentedRow>, Anchor) {
    let (vp, node) = frame
        .entries()
        .find(|(_, n)| n.name == Some("virtual-list-viewport"))
        .unwrap();
    let bounds = node.content_box(OUTSIDE);
    let offset = node.scroll(OUTSIDE).unwrap().offset.1;
    let mut names = frame.walk().filter_map(|n| match &n.content {
        Content::Text { content, .. } => content.strip_prefix("row ")?.parse::<u64>().ok(),
        _ => None,
    });
    let mut anchor = None;
    let mut rows = Vec::new();
    for (slot, child) in frame.children(vp) {
        if child.name == Some("virtual-list-end") {
            continue;
        }
        let row = names.next().unwrap();
        let key = child.seg.element_key().unwrap();
        let rect = child.bounds(OUTSIDE);
        let y = rect.y - bounds.y - offset;
        if y + rect.height > 0.0 && y < bounds.height {
            anchor.get_or_insert(Anchor {
                row,
                key: Some(key),
                offset: -y,
            });
        }
        let focus = frame
            .children(slot)
            .find_map(|(i, _)| frame.behaviour(i).and_then(|b| b.focus).map(|f| f.id()));
        rows.push(PresentedRow {
            row,
            key,
            y,
            height: rect.height,
            focus,
        });
    }
    assert!(names.next().is_none());
    (rows, anchor.unwrap())
}

fn expected(scene: &mut Scenario, model: &Model) -> (Snapshot, Anchor) {
    let focused = scene.read(crate::focus::focused);
    let frame = scene.last();
    let (boxes, anchor) = presented(frame);
    if let Some(active) = model.active {
        assert!(
            boxes.iter().any(|b| b.row == active),
            "missing requested active row {active}"
        );
    }
    let bounds = frame
        .walk()
        .find(|n| n.name == Some("virtual-list-viewport"))
        .unwrap()
        .content_box(OUTSIDE);
    let mut focus = None;
    let mut rows = Vec::new();
    for b in boxes {
        let row = b.row;
        let key = if model.duplicate == Some(row) {
            row.saturating_sub(1)
        } else {
            row
        };
        assert_eq!(b.key, key);
        let height = model.height(row);
        assert_eq!(b.height, height);
        let top = model.prefix(row) - model.top;
        if b.y + b.height > 0.0 && b.y < bounds.height {
            assert_eq!(b.y, top, "presented row {row}");
        }
        if focused.is_some() && b.focus == focused {
            focus = Some(row);
        }
        rows.push(RowLayout { row, top, height });
    }
    assert!(
        rows.windows(2)
            .all(|pair| pair.first().unwrap().row < pair.last().unwrap().row)
    );
    assert_eq!(focused.is_some(), focus.is_some());
    assert_eq!(bounds.height, model.viewport);
    let view = Geometry {
        width: bounds.width,
        viewport: bounds.height,
        top: f64::from(model.top),
        extent: f64::from(model.extent()),
        end_space: model.end_space(),
    };
    (
        Snapshot {
            view,
            rows: rows.into(),
            focus,
            stick: model.stick,
            wheels: model.wheels,
        },
        anchor,
    )
}

fn px(row: u64) -> f32 {
    24.0 * f32::from(u16::try_from(row).unwrap())
}

struct Model {
    active: Option<u64>,
    pitch: f32,
    last_height: f32,
    manual_space: f64,
    viewport: f32,
    top: f32,
    count: u64,
    duplicate: Option<u64>,
    stick: Stick,
    wheels: u64,
}

impl Model {
    fn height(&self, row: u64) -> f32 {
        if row == self.count.saturating_sub(1) {
            self.last_height
        } else {
            self.pitch
        }
    }

    fn prefix(&self, row: u64) -> f32 {
        self.pitch * f32::from(u16::try_from(row).unwrap())
    }

    fn end_space(&self) -> f64 {
        self.manual_space
            .max(f64::from(self.top + self.viewport - self.extent()))
    }

    fn extent(&self) -> f32 {
        self.prefix(self.count.saturating_sub(1)) + self.last_height
    }
}

#[test]
fn empty_tail_splice_keeps_height_reader_asleep() {
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    scene.check_cold(crate::app::cold_check_asked());
    let scope = Scope::new();
    let runs = scope.run(|| counter(move || list.row_height(0)));
    scene.act("empty tail splice", || list.splice(list.len(), 0, 0));
    scene.frame("unchanged heights").unwrap();
    assert_eq!(list.row_height(0), 20.0);
    assert_eq!(runs.get(), 1);
    scope.dispose();
}

#[test]
fn ten_edits_after_laid_out_frames_allocate_nothing() {
    let list = ListState::new(20.0);
    list.set_prefetch(460.0);
    let height = Signal::new(20.0);
    let mut scene = hundred(move || {
        virtual_each(
            &list,
            || 10_000,
            |i| i,
            move |r| {
                div().height(move || match r.key() {
                    2 => height.get(),
                    r if r % 2 == 0 => 20.0,
                    _ => 21.0,
                })
            },
        )
        .height(100.0)
        .into_element()
    });
    scene.check_cold(crate::app::cold_check_asked());
    for row in (150..=9_000).step_by(150) {
        scene.act("measure a new window", || list.scroll_to_row(row));
        scene.frame("laid out").unwrap();
    }
    scene.act("return to start", || list.scroll_to_row(0));
    scene.settle().unwrap();
    assert!(list.runs() > 2_000, "the jumps built a multi-level index");
    let mut counts = Vec::new();
    for step in 0..10 {
        let next = if step % 2 == 0 { 24.0 } else { 25.0 };
        let delta = next - list.row_height(2);
        scene.act("edit measured row", || {
            // Schedule the window notification separately. The first height write still
            // encounters exactly the tree retained by the preceding frame.
            list.bump();
            counts.push(crate::heap::allocations(|| list.adjust_row_height(2, delta)).1);
            height.set(next);
        });
        scene.frame("present new height").unwrap();
        assert_eq!(list.row_height(2), next);
        assert_eq!(
            scene
                .last()
                .walk()
                .find(|n| n.seg.element_key() == Some(2))
                .unwrap()
                .bounds(OUTSIDE)
                .height,
            next
        );
    }
    assert_eq!(counts, [0; 10], "allocations in each first edit after a frame");
}

#[test]
fn class9_57_scroll_outputs_track_list_heights_when_the_extent_stays_equal() {
    let list = ListState::new(20.0);
    let shift = Signal::new(0.0);
    list.set_prefetch(400.0);
    let mut scene = hundred(move || {
        virtual_each(
            &list,
            || 8,
            |i| i,
            move |r| {
                div().height(move || match r.key() {
                    0 => 20.0 + shift.get(),
                    1 => 20.0 - shift.get(),
                    _ => 20.0,
                })
            },
        )
        .height(100.0)
        .into_element()
    });
    let scope = Scope::new();
    let (heights, prefixes) = scope.run(|| (counter(move || list.row_height(0)), counter(move || list.offset_of(1))));
    scene.act("move the boundary between two rows", || shift.set(4.0));
    scene.frame("constant extent").unwrap();
    assert_eq!(list.extent(), 160.0);
    assert_eq!((list.row_height(0), list.offset_of(1)), (24.0, 24.0));
    assert_eq!((heights.get(), prefixes.get()), (2, 2));
    scope.dispose();
}

#[test]
fn class2_59_scroll_outputs_publish_the_applied_list_anchor() {
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let reader = watch(
        move || list.anchor(),
        move |anchor, _| log.borrow_mut().push(anchor.row),
    );
    scene.act("overshoot the end", || list.scroll_to_row(99));
    scene.frame("applied anchor").unwrap();
    assert_eq!(frame_anchor(&scene, 100, |_| 20.0).row, 95);
    assert_eq!(*seen.borrow(), [95]);
    reader.dispose();
}

// D428/D429. A scroll container and a list have the same feedback
// boundary. Each case starts from an independently priced 100 px viewport.
fn replay_scroll_outputs(seed: u64, cold: bool) {
    let mut rng = crate::testing::Rng::new(seed);
    for step in 0..3 {
        let label = format!("seed {seed} edit {step}");
        match seed.wrapping_add(step) % 3 {
            0 => {
                let h = crate::ScrollHandle::new();
                let height = Signal::new(300.0);
                let mut scene = hundred(move || {
                    div()
                        .height(100.0)
                        .width(100.0)
                        .overflow_y(crate::Overflow::Scroll)
                        .track_scroll(&h)
                        .child(div().height(move || height.get()))
                        .into_element()
                });
                scene.check_cold(cold);
                let scope = Scope::new();
                let target = px(1_u64.saturating_add(rng.below(6)));
                let (geometry, offset, both) = scope.run(|| {
                    watch(
                        move || h.layout(),
                        move |layout, _| {
                            if layout.as_ref().is_some_and(|l| l.max.1 > 200.0 && l.offset.1 == 0.0) {
                                h.scroll_to((0.0, target));
                            }
                        },
                    );
                    (
                        counter(move || h.layout()),
                        counter(move || h.offset()),
                        counter(move || (h.layout(), h.offset())),
                    )
                });
                scene.act("new extent", || height.set(300.0 + target));
                scene.frame(&label).unwrap();
                let scroll = scene.last().walk().find_map(|n| n.scroll(OUTSIDE)).unwrap();
                assert_eq!((scroll.max.1, scroll.offset.1), (200.0 + target, target), "{label}");
                assert_eq!(scene.presented().scroll.first().unwrap().offset.1, target, "{label}");
                // Growth publishes once, and the correction publishes once.
                assert_eq!((geometry.get(), offset.get(), both.get()), (3, 2, 3), "{label}");
                scope.dispose();
            }
            1 => {
                let h = crate::ScrollHandle::new();
                let mut scene = hundred(move || {
                    div()
                        .width(100.0)
                        .height(100.0)
                        .overflow_y(crate::Overflow::Scroll)
                        .track_scroll(&h)
                        .child(div().height(300.0))
                        .into_element()
                });
                scene.check_cold(cold);
                let scope = Scope::new();
                let (wheels, geometry) = scope.run(|| (counter(move || h.wheels()), counter(move || h.layout())));
                let mut expected = 0_u64;
                for edit in 0..5 {
                    let steps = if edit < 3 {
                        1_u64.saturating_add(rng.below(4))
                    } else {
                        0
                    };
                    scene.act("clamped steps or rest", || {
                        for _ in 0..steps {
                            assert!(!h.wheel((0, -64)));
                        }
                    });
                    expected = expected.saturating_add(steps);
                    scene.frame(&label).unwrap();
                    assert_eq!(scene.presented().scroll.first().unwrap().offset.1, 0.0, "{label}");
                    assert_eq!(h.wheels(), expected, "{label}");
                    assert_eq!(
                        (wheels.get(), geometry.get()),
                        (2_u32.saturating_add(edit.min(2)), 1),
                        "{label}"
                    );
                }
                scope.dispose();
            }
            _ => {
                let list = ListState::new(20.0);
                let row = 500_u64.saturating_add(rng.below(200));
                let pitch = Signal::new(20.0);
                let mut scene = hundred(move || {
                    virtual_each(
                        &list,
                        || 1_000,
                        |i| i,
                        move |r| div().height(move || if r.key() == row { pitch.get() } else { 20.0 }),
                    )
                    .height(100.0)
                    .into_element()
                });
                scene.check_cold(cold);
                let scope = Scope::new();
                let measured = scope.run(|| counter(move || list.is_measured(row)));
                assert!(!list.is_measured(row));
                scene.act("measure a distant row", || list.scroll_to_row(row));
                scene.frame(&label).unwrap();
                assert_eq!(frame_anchor(&scene, 1_000, |_| 20.0).row, row, "{label}");
                assert!(list.is_measured(row));
                assert_eq!(measured.get(), 2, "{label}");
                for op in 0..3 {
                    let before = measured.get();
                    scene.act("unchanged heights", || match op {
                        0 => list.splice(rng.below(1_001), 0, 0),
                        1 => list.sync_len(1_000),
                        _ => {
                            let mut loan = list.lend_heights();
                            assert!(!loan.reorder_until(1_000, |i| 999_u64.checked_sub(i), &|| true));
                            assert!(list.reorder_with(loan, 1_000, Some).is_ok());
                        }
                    });
                    scene.frame(&label).unwrap();
                    assert_eq!(measured.get(), before, "{label}, unchanged op {op}");
                }
                for _ in 0..3 {
                    let old = pitch.get();
                    let next = f32::from(21u16.saturating_add(u16::try_from(rng.below(25)).unwrap()));
                    scene.act("read the published height after a live adjustment", || {
                        list.adjust_row_height(row, 3.0);
                        list.adjust_row_height(row.saturating_add(1), 5.0);
                        pitch.set(next);
                        assert_eq!(list.row_height(row.saturating_add(1)), 20.0);
                        assert_eq!(list.row_height(row), old);
                    });
                    scene.frame(&label).unwrap();
                    let bounds = scene
                        .last()
                        .walk()
                        .find(|node| node.seg.element_key() == Some(row))
                        .expect("the measured row is in the frame")
                        .bounds(OUTSIDE);
                    assert_eq!(bounds.height, next, "{label}");
                    assert_eq!(list.row_height(row), bounds.height, "{label}");
                    assert_eq!(
                        list.offset_of(row.saturating_add(1)) - list.offset_of(row),
                        f64::from(next),
                        "{label}"
                    );
                }
                scope.dispose();
            }
        }
    }
}

#[test]
fn class2_9_11_13_57_59_seeded_scroll_outputs() {
    crate::testing::run_seeded(6, &[1113, 1114, 1122], |seed| {
        worklist::generated(seed);
        tolerance::generated(seed, crate::app::cold_check_asked());
        replay_scroll_outputs(seed, crate::app::cold_check_asked())
    });
}

fn counter<T: 'static>(read: impl Fn() -> T + 'static) -> Rc<Cell<u32>> {
    let runs = Rc::new(Cell::new(0_u32));
    let count = runs.clone();
    Effect::new(move || {
        let _ = read();
        count.set(count.get().saturating_add(1));
    });
    runs
}

fn check_rebuilds(scene: &mut Scenario, cold: bool) {
    scene.check_cold(cold);
    // Compare *every* focus identity by source index, including the pin,
    // and the visible anchor on the actual cold frame before it is dropped.
    #[cfg(debug_assertions)]
    {
        scene.pipeline_mut().cold_referee = Some(|live, rebuilt| assert_eq!(presented(live), presented(rebuilt)));
    }
}

fn replay(seed: u64, cold: bool) -> Vec<(Anchor, Option<u64>)> {
    let mut rng = crate::testing::Rng::new(seed);
    let list = ListState::new(24.0);
    let handles = Handles::default();
    let count = Signal::new(1000);
    let duplicate = Signal::new(None);
    let key = move |i: u64| {
        if duplicate.get() == Some(i) {
            i.saturating_sub(1)
        } else {
            i
        }
    };
    let mut scene = scenario(focusable(list, count, key, &handles));
    check_rebuilds(&mut scene, cold);
    let scope = Scope::new();
    let metadata = Signal::new(None::<u64>);
    let mut mark = None;
    let flags = scope.run(|| {
        list.derive(move |view, rows| {
            let key = metadata.get();
            (
                view.top > 0.0,
                view.top + f64::from(view.viewport) < view.extent,
                rows.iter()
                    .any(|r| Some(r.row) == key && r.top < view.viewport && r.top + r.height > 0.0),
            )
        })
    });
    let range = scope.run(|| list.derive(move |view, _| view.extent + view.end_space - f64::from(view.viewport)));
    let counters = scope.run(|| {
        [
            counter(move || list.view()),
            counter(move || list.rows()),
            counter(move || list.focused_row()),
            counter(move || list.stick()),
            counter(move || list.wheels()),
            counter(move || read(list)),
            counter(move || flags.get()),
            counter(move || range.get()),
        ]
    });
    let mut runs = [1_u32; 8];
    let mut last_flags = None;
    let mut last_range = None;
    let mut model = Model {
        active: None,
        pitch: 24.0,
        last_height: 24.0,
        manual_space: 0.0,
        viewport: 400.0,
        top: 0.0,
        count: 1000,
        duplicate: None,
        stick: Stick::Free,
        wheels: 0,
    };
    let mut trace = Vec::new();
    let later = 3_u64.saturating_add(rng.below(8));
    let mut last: Option<Snapshot> = None;
    let extra = px(later);
    // Independent expectations in logical pixels. The nearest f32 at
    // the limit is 2^26, one 1/64 px step beyond the largest spacer.
    let limit = 67_108_864.0 - 1.0 / 64.0;
    let mut unpadded = 0.0;
    for step in 0..40 {
        let label = format!("seed {seed} step {step}");
        scene.act(&label, || match step {
            0 => (),
            1 => {
                model.duplicate = Some(later);
                duplicate.set(model.duplicate);
            }
            2 => handle(&handles, later).focus(),
            3 => {
                model.top = px(500);
                // Keep just the later occurrence in the tree even if the
                // duplicate loses focus when its predecessor leaves.
                if seed == 35 {
                    model.active = Some(later);
                    list.set_active(model.active);
                }
                list.scroll_to_row(500);
            }
            4 => {
                model.active = None;
                list.set_active(model.active);
                model.duplicate = None;
                duplicate.set(None);
            }
            31 => {
                model.stick = Stick::Free;
                model.top = px(500);
                list.scroll_to_row(500);
            }
            32..=39 => {
                // Two distinct oversize requests must count as a single change.
                let (request, applied) = match step {
                    32 | 33 => (extra, f64::from(extra)),
                    35 => (67_108_860.0, 67_108_860.0),
                    36 => (67_108_864.0, limit),
                    37 => (134_217_728.0 + extra, limit),
                    38 => (0.01, 1.0 / 64.0),
                    _ => (0.0, 0.0),
                };
                model.manual_space = applied;
                list.set_end_space(request);
            }
            10 | 20 => {
                mark = (step == 10).then(|| model.count.saturating_sub(1));
                metadata.set(mark);
            }
            _ => match step % 10 {
                5 => {
                    model.stick = Stick::End;
                    model.top = px(model.count) - 400.0;
                    list.set_stick(Stick::End);
                    list.scroll_to_end();
                }
                6 | 8 => {
                    model.count = model.count.saturating_add(1).saturating_add(rng.below(3));
                    if model.stick == Stick::End {
                        model.top = px(model.count) - 400.0;
                    }
                    if step % 10 == 6 {
                        // A programmatic jump to the followed end keeps it armed.
                        list.scroll_to_end();
                    }
                    count.set(model.count);
                }
                7 | 9 | 0 => {
                    let delta = if step % 10 == 7 { -48.0 } else { 160.0 };
                    model.wheels = model.wheels.saturating_add(1);
                    model.top = (model.top + delta).min(px(model.count) - 400.0);
                    model.stick = if model.top == px(model.count) - 400.0 {
                        Stick::End
                    } else {
                        Stick::Free
                    };
                    list.scroll()
                        .unwrap()
                        .wheel((0, crate::compositor::motion::units(delta)));
                }
                1 | 2 => {
                    let row = 60_u64.saturating_add(rng.below(800));
                    let (edge, dy) = match rng.below(3) {
                        0 => (Edge::Start, -6.0),
                        1 => (Edge::Center, -194.0),
                        _ => (Edge::End, -370.0),
                    };
                    let one_shot = step % 10 == 2;
                    let value = at(
                        row,
                        edge,
                        if one_shot {
                            Hold::UntilPlaced
                        } else {
                            Hold::WhileGrowing
                        },
                        false,
                    );
                    model.top = px(row) + dy;
                    model.stick = if one_shot { Stick::Free } else { value };
                    list.set_stick(value);
                }
                _ => {
                    model.active = (step % 10 == 3).then_some(5);
                    list.set_active(model.active);
                }
            },
        });
        scene.frame(&label).unwrap();
        if step == 1 && cfg!(debug_assertions) {
            let reports = duplicates(&mut scene);
            let key = later.saturating_sub(1).to_string();
            assert!(
                reports
                    .iter()
                    .any(|d| d.count == 2 && (d.key == key || d.key == format!("Some({key})"))),
                "{reports:?}"
            );
        }
        let (want, anchor) = expected(&mut scene, &model);
        if step == 2 {
            assert_eq!(want.focus, Some(later));
        }
        if step == 3 && seed == 35 {
            assert!(want.rows.iter().any(|r| r.row == later && r.top < 0.0));
            assert!(!want.rows.iter().any(|r| r.row == later.saturating_sub(1)));
        }
        let want_flags = (
            model.top > 0.0,
            model.top + 400.0 < px(model.count),
            mark.is_some_and(|row| px(row) < model.top + 400.0 && px(row) + 24.0 > model.top),
        );
        assert_eq!(flags.get(), want_flags, "{label}");
        if step == 31 {
            unpadded = frame_max(&scene);
        } else if step > 31 {
            let delta = frame_max(&scene) - unpadded;
            assert!((delta - model.end_space()).abs() < 8.0, "{label} frame delta {delta}");
        }
        let want_range = f64::from(model.extent() - model.viewport) + model.end_space();
        assert_eq!(range.get(), want_range, "{label}");
        if let Some(prev) = last.as_ref() {
            let changed = [
                prev.view != want.view,
                prev.rows != want.rows,
                prev.focus != want.focus,
                prev.stick != want.stick,
                prev.wheels != want.wheels,
                *prev != want,
                last_flags != Some(want_flags),
                last_range != Some(want_range),
            ];
            for (n, change) in runs.iter_mut().zip(changed) {
                *n = n.saturating_add(u32::from(change));
            }
        }
        assert_eq!(list.anchor(), anchor, "{label}");
        assert_eq!(read(list), want, "{label}");
        assert_eq!(counters.each_ref().map(|n| n.get()), runs, "{label}");
        trace.push((anchor, want.focus));
        last_flags = Some(want_flags);
        last_range = Some(want_range);
        last = Some(want);
        assert_eq!(worklist::visits(&mut scene), 0, "idle after {label}");
    }
    scope.dispose();
    trace
}

#[test]
fn class9_11_13_seeded_list_window_outputs_and_duplicate_focus() {
    crate::testing::run_seeded(4, &[35], |seed| {
        let cold = crate::app::cold_check_asked();
        if seed % 2 == 1 {
            let mut rng = crate::testing::Rng::new(seed);
            let row = 1_u64.saturating_add(rng.below(3));
            let room = px(1_u64.saturating_add(rng.below(10)));
            sibling_requests(row, room, cold);
        }
        let live = replay(seed, cold);
        assert_eq!(live, replay(seed, true), "focus and anchor replay for {seed}");
    });
}

// A short window measures every row. This lets the referee price the whole
// source without borrowing the engine's estimate for unmeasured rows.
fn replay_tail(seed: u64, cold: bool, grow: bool) {
    let mut rng = crate::testing::Rng::new(seed);
    let count = 8_u64.saturating_add(rng.below(4));
    let pitch = 24.0 + f32::from(u16::try_from(rng.below(6)).unwrap());
    let last = count.saturating_sub(1);
    let reply = Signal::new(pitch);
    let list = ListState::new(17.0);
    list.set_prefetch(400.0);
    let mut scene = hundred(move || {
        virtual_each(
            &list,
            move || count,
            |i| i,
            move |r| {
                div()
                    .height(move || if r.key() == last { reply.get() } else { pitch })
                    .child(text_bound(move || format!("row {}", r.index())))
            },
        )
        .height(100.0)
        .into_element()
    });
    check_rebuilds(&mut scene, cold);
    let mut model = Model {
        count,
        pitch,
        last_height: pitch,
        manual_space: 0.0,
        viewport: 100.0,
        top: 0.0,
        duplicate: None,
        active: None,
        stick: Stick::Free,
        wheels: 0,
    };
    let scope = Scope::new();
    let runs = scope.run(|| counter(move || read(list)));
    let mut changes = 0_u32;
    let mut previous = None;
    let row = if grow { last.saturating_sub(1) } else { last };
    let hold = hold_start(row, Hold::WhileGrowing, grow);
    let fit = model.viewport - pitch;
    let shrink = fit - 10.0 - f32::from(u16::try_from(rng.below(15)).unwrap());
    let target = model.prefix(row);
    for step in 0..=5 {
        let label = format!("seed {seed} growing={grow} tail step {step}");
        scene.act(&label, || match step {
            0 => (),
            1 => {
                model.stick = hold;
                model.top = target;
                list.set_stick(hold);
            }
            2 if !grow => {
                model.stick = Stick::Free;
                list.set_stick(Stick::Free);
            }
            3 if !grow => {
                // Growth uses some of the released anchor's room.
                model.last_height = pitch + 10.0;
                reply.set(model.last_height);
            }
            4 if !grow => {
                model.stick = hold;
                list.set_stick(hold);
            }
            5 if !grow => {
                model.top -= 12.0;
                model.wheels = model.wheels.saturating_add(1);
                model.stick = Stick::Free;
                wheel(list, -12.0);
            }
            _ => {
                model.last_height = match step {
                    2 => fit,
                    3 => shrink,
                    4 => fit + 1.0,
                    _ => fit + 20.0,
                };
                if step >= 4 {
                    model.stick = Stick::End;
                    model.top = model.extent() - model.viewport;
                }
                reply.set(model.last_height);
            }
        });
        scene.frame(&label).unwrap();
        let (want, anchor) = expected(&mut scene, &model);
        let space = model.end_space();
        let spacer = scene
            .last()
            .walk()
            .find(|n| n.name == Some("virtual-list-end"))
            .map_or(0.0, |n| n.bounds(OUTSIDE).height);
        assert_eq!(f64::from(spacer), space, "{label}");
        assert_eq!(f64::from(list.end_space()), space, "{label}");
        assert_eq!(list.anchor(), anchor, "{label}");
        assert_eq!(read(list), want, "{label}");
        changes = changes.saturating_add(u32::from(previous.as_ref() != Some(&want)));
        assert_eq!(runs.get(), changes, "{label}");
        previous = Some(want);
        assert_eq!(worklist::visits(&mut scene), 0, "idle after {label}");
    }
    scope.dispose();
}

#[test]
fn class2_11_37_seeded_tail_and_feedback() {
    crate::testing::run_seeded(4, &[35], |seed| {
        let cold = crate::app::cold_check_asked();
        // Rotate the first case so each failure can be replayed in isolation.
        for i in 0..3 {
            match seed.wrapping_add(i) % 3 {
                0 => replay_tail(seed, cold, false),
                1 => replay_tail(seed, cold, true),
                _ => feedback_with_telemetry(1_u64.saturating_add(crate::testing::Rng::new(seed).below(4)), cold),
            }
        }
    });
}

#[test]
fn class11_13_57_referee_rejects_forced_publication_and_missed_wheel() {
    for n in [1_000, 100_000] {
        let list = ListState::new(20.0);
        let mut scene = scenario(move || {
            virtual_each(&list, move || n, |i| i, |_| div().height(20.0))
                .height(100.0)
                .into_element()
        });
        let scope = Scope::new();
        let runs = scope.run(|| counter(move || read(list)));
        let before_visits = crate::app::HANDLE_VISITS.with(Cell::get);
        let before_steps = LIST_STEPS.with(Cell::get);
        for _ in 0..4 {
            scene.frame("idle").unwrap();
        }
        let steady = runs.get().saturating_sub(1);
        let visits = crate::app::HANDLE_VISITS.with(Cell::get).saturating_sub(before_visits);
        let steps = LIST_STEPS.with(Cell::get).saturating_sub(before_steps);
        assert_eq!((steady, visits, steps), (0, 0, 0));
        let before = list.view();
        // A reader scheduled only by changes in geometry misses edge intent.
        let missed = scope.run(|| counter(move || (list.view(), crate::reactive::untracked(|| list.wheels()))));
        scene.act("edge wheel", || {
            list.scroll().unwrap().wheel((0, -64));
        });
        scene.frame("intent alone").unwrap();
        assert_eq!(runs.get(), 2);
        assert_eq!(list.wheels(), 1);
        assert_eq!(missed.get(), 1);
        // Broken publication bypasses structural equality.
        crate::reactive::trigger(|| {
            assert_eq!(list.view(), before);
        });
        assert_ne!(runs.get(), 2);
        scope.dispose();
        eprintln!("STEADY_LIST-MEASURE rows_{n}: owner_runs {steady} handle_visits {visits} list_steps {steps}");
    }
}
