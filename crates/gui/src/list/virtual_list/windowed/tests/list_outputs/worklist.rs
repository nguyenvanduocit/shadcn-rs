//! D414. Count the handles actually dispatched, including an unchanged answer.
use super::*;
use crate::ScrollHandle;

pub(in crate::list::virtual_list::windowed::tests) fn visits(scene: &mut Scenario) -> usize {
    let before = crate::app::HANDLE_VISITS.with(Cell::get);
    scene.frame("dispatch").unwrap();
    crate::app::HANDLE_VISITS.with(Cell::get).saturating_sub(before)
}

fn group<const N: usize>() -> (Scenario, [ScrollHandle; N]) {
    let handles = std::array::from_fn(|_| ScrollHandle::new());
    let scene = hundred(move || {
        div()
            .children(handles.iter().map(|h| {
                div()
                    .width(100.0)
                    .height(100.0)
                    .flex_shrink(0.0)
                    .overflow_y(crate::Overflow::Scroll)
                    .track_scroll(h)
                    .child(div().height(300.0))
            }))
            .into_element()
    });
    (scene, handles)
}

#[test]
fn class2_a_publication_can_queue_an_earlier_sibling() {
    let (mut scene, [a, b, _]) = group();
    let owner = watch(move || b.wheels(), move |_, _| a.scroll_to((0.0, 41.0)));
    scene.act("edge", || b.wheeled_by(1));
    let seen = visits(&mut scene);
    assert_eq!(a.offset().1, 41.0);
    assert_eq!(seen, 2);
    assert_eq!(visits(&mut scene), 0);
    owner.dispose();
}

#[test]
fn class2_another_window_cannot_drain_the_owners_work() {
    let (mut first, [a]) = group();
    let (mut second, [b]) = group();
    second.act("mark the first window", || a.wheeled_by(1));
    assert_eq!(visits(&mut second), 0);
    assert_eq!((a.wheels(), b.wheels()), (0, 0));
    assert_eq!(visits(&mut first), 1);
    assert_eq!((a.wheels(), b.wheels()), (1, 0));
    assert_eq!(visits(&mut first), 0);
}

#[test]
fn class1_unwinding_a_list_step_keeps_later_subscriptions_pending() {
    let (mut scene, [a, b]) = group();
    // Ordinary watcher panics are contained until the turn ends. Interrupt
    // dispatch itself to exercise the batch's unwind path.
    a.on_layout_built(|_, _| panic!("interrupted feedback"));
    scene.act("mark in reverse paint order", || {
        b.wheeled_by(2);
        a.wheeled_by(1);
    });
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scene.frame("interrupted")));
    a.on_layout_built(|_, _| false);
    assert!(failed.is_err());
    assert_eq!(b.wheels(), 0);
    scene.settle().unwrap();
    assert_eq!((a.wheels(), b.wheels()), (1, 2));
    assert_eq!(visits(&mut scene), 0);
}

#[test]
fn class13_one_scroll_does_constant_work_then_drains() {
    let (mut scene, handles) = group::<64>();
    scene.act("burst", || {
        for y in 1_u16..=100 {
            handles[17].scroll_to((0.0, f32::from(y)));
        }
    });
    assert_eq!(visits(&mut scene), 1);
    assert_eq!(handles[17].offset().1, 100.0);
    for _ in 0..8 {
        assert_eq!(visits(&mut scene), 0);
    }
}

#[test]
fn class37_released_stick_leaves_no_work_behind() {
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    scene.act("follow", || {
        list.set_stick(Stick::End);
        list.scroll_to_end();
    });
    scene.settle().unwrap();
    scene.act("release", || wheel(list, -60.0));
    scene.settle().unwrap();
    assert_eq!((list.stick(), list.view().top), (Stick::Free, 1840.0));
    assert_eq!(visits(&mut scene), 0);
}

#[test]
fn class57_edge_intent_alone_dispatches_its_handle() {
    let (mut scene, [h, _]) = group();
    scene.act("no movement", || h.wheeled_by(3));
    let seen = visits(&mut scene);
    assert_eq!((h.offset().1, h.wheels()), (0.0, 3));
    assert_eq!(seen, 1);
    assert_eq!(visits(&mut scene), 0);
}

#[test]
fn class57_reach_without_input_and_a_policy_without_movement() {
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    let h = list.scroll().unwrap();
    scene.act("look ahead", || h.set_reach((0.0, 800.0)));
    assert!(visits(&mut scene) > 0);
    scene.settle().unwrap();
    scene.act("same reach", || h.set_reach((0.0, 800.0)));
    assert_eq!(visits(&mut scene), 0);
    scene.act("arm", || list.set_stick(Stick::End));
    scene.settle().unwrap();
    assert!(list.follows_tail());
    assert_eq!(list.view().top, 0.0);
    assert_eq!(visits(&mut scene), 0);
}

#[test]
fn class59_coalescing_keeps_the_last_applied_answer_until_feedback() {
    let (mut scene, [h, _]) = group();
    scene.act("replace", || {
        h.scroll_to((0.0, 32.0));
        h.scroll_to((0.0, 90.0));
        assert_eq!(h.offset().1, 0.0);
    });
    let seen = visits(&mut scene);
    assert_eq!(h.offset().1, 90.0);
    assert_eq!(seen, 1);
}

#[test]
fn class60_scheduling_a_command_does_not_subscribe() {
    let (mut scene, [h, _]) = group();
    let scope = Scope::new();
    let runs = scope.run(|| counter(move || h.scroll_to((0.0, 40.0))));
    scene.settle().unwrap();
    scene.act("reader", || h.scroll_to((0.0, 80.0)));
    scene.settle().unwrap();
    assert_eq!((runs.get(), h.offset().1), (1, 80.0));
    assert_eq!(visits(&mut scene), 0);
    scope.dispose();
}

fn pane(h: ScrollHandle, height: Signal<f32>) -> Div {
    div()
        .width(100.0)
        .height(100.0)
        .flex_shrink(0.0)
        .overflow_y(crate::Overflow::Scroll)
        .track_scroll(&h)
        .child(div().height(move || height.get()))
}

fn siblings(a: ScrollHandle, first: bool, other: impl Fn() -> Div + Clone + 'static) -> Scenario {
    let height = Signal::new(300.0);
    let mut scene = Scenario::measuring(
        move || {
            let source = pane(a, height);
            let target = other();
            if first {
                div().child(source).child(target).into_element()
            } else {
                div().child(target).child(source).into_element()
            }
        },
        300,
        220,
        1.0,
    )
    .unwrap();
    scene.settle().unwrap();
    scene.settle().unwrap();
    scene
}

fn edge_input(scene: &mut Scenario, first: bool) {
    scene.hover(25.0, if first { 25.0 } else { 125.0 });
    assert!(scene.send(Input::Wheel { dx: 0.0, dy: -20.0 }).redraw);
    scene.frame("reaction").unwrap();
}

fn fit_sibling(first: bool, fit: f32) {
    let a = ScrollHandle::new();
    let list = ListState::new(20.0);
    list.fit_rows(Some(100.0));
    let mut scene = siblings(a, first, move || {
        virtual_each(&list, || 8, |i| i, |_| div().height(20.0))
    });
    assert_eq!(list.viewport_height(), 100.0);
    let owner = watch(move || a.wheels(), move |_, _| list.fit_rows(Some(fit)));
    edge_input(&mut scene, first);
    assert_eq!(a.wheels(), 1);
    let height = scene
        .last()
        .walk()
        .find(|n| n.name == Some("virtual-list-viewport"))
        .unwrap()
        .bounds(OUTSIDE)
        .height;
    assert_eq!((height, list.viewport_height()), (fit, fit), "first={first}");
    assert_eq!(visits(&mut scene), 0);
    owner.dispose();
}

#[test]
fn hw_fit_sibling() {
    fit_sibling(true, 60.0);
    fit_sibling(false, 60.0);
}

fn edge_request(first: bool, same_turn: bool) {
    let (a, b) = (ScrollHandle::new(), ScrollHandle::new());
    let height = Signal::new(300.0);
    let mut scene = siblings(a, first, move || pane(b, height).named("reader"));
    scene.act("at the old edge", || b.scroll_to_end());
    scene.settle().unwrap();
    assert_eq!(b.offset().1, 200.0);
    let owner = watch(
        move || a.wheels(),
        move |_, _| {
            b.scroll_to((0.0, 500.0));
            if same_turn {
                height.set(500.0);
            }
        },
    );
    edge_input(&mut scene, first);
    assert_eq!(a.wheels(), 1);
    if !same_turn {
        assert_eq!(b.offset().1, 200.0);
        // No idle frame between the reaction and growth.
        scene.act("grow later", || height.set(500.0));
        scene.frame("larger range").unwrap();
    }
    let placed = scene
        .last()
        .walk()
        .find(|n| n.name == Some("reader"))
        .unwrap()
        .scroll(OUTSIDE)
        .unwrap();
    assert_eq!(b.layout().unwrap().max.1, 400.0);
    assert_eq!(
        (placed.offset.1, b.offset().1),
        (200.0, 200.0),
        "first={first} same_turn={same_turn}"
    );
    assert_eq!(visits(&mut scene), 0);
    owner.dispose();
}

#[test]
fn hw_edge_request() {
    edge_request(true, false);
    edge_request(false, false);
}

#[test]
fn hw_edge_request_same_turn() {
    edge_request(true, true);
    edge_request(false, true);
}

#[test]
fn class2_hw_last_pass_reveal_wakes_the_next_frame_without_a_publication() {
    let (a, b) = (ScrollHandle::new(), ScrollHandle::new());
    let mut scene = siblings(a, true, move || {
        div()
            .height(100.0)
            .width(100.0)
            .overflow_y(crate::Overflow::Scroll)
            .track_scroll(&b)
            .child(div().height(280.0))
            .child(div().key(42).height(20.0))
    });
    let owner = watch(
        move || a.offset().1,
        move |top, _| {
            if *top < 60.0 {
                a.scroll_to((0.0, top + 20.0));
            } else {
                b.reveal_child(42, crate::scroll::Align::Start);
            }
        },
    );
    scene.act("three feedback steps", || a.scroll_to((0.0, 20.0)));
    scene.frame("unchanged B on the last pass").unwrap();
    assert_eq!((a.offset().1, b.offset().1), (60.0, 0.0));
    assert!(
        scene.pipeline_mut().idle().redraw,
        "the pending reveal must wake the window"
    );
    scene.frame("reveal").unwrap();
    assert_eq!(b.offset().1, 200.0);
    assert_eq!(visits(&mut scene), 0);
    owner.dispose();
}

fn duplicate() {
    let h = ScrollHandle::new();
    let height = Signal::new(300.0);
    let visible = Signal::new(true);
    let mut scene = Scenario::measuring(
        move || {
            div()
                .child(pane(h, height))
                .child(crate::component::show(move || visible.get(), move || pane(h, height)))
                .into_element()
        },
        300,
        200,
        1.0,
    )
    .unwrap();
    scene.settle().unwrap();
    scene.act("remove last placement", || visible.set(false));
    scene.settle().unwrap();
    edge_input(&mut scene, true);
    assert_eq!((h.wheels(), h.offset().1), (1, 0.0));
    scene.send(Input::Wheel { dx: 0.0, dy: 20.0 });
    scene.frame("reader moves").unwrap();
    assert_eq!((h.wheels(), h.offset().1), (2, 20.0));
    assert_eq!(visits(&mut scene), 0);
}

#[test]
fn hw_duplicate() {
    duplicate();
}

fn reset_after_overflow() {
    let h = ScrollHandle::new();
    let overflow = Signal::new(crate::Overflow::Scroll);
    let mut scene = hundred(move || {
        div()
            .named("subscribed")
            .height(100.0)
            .width(100.0)
            .overflow(move || overflow.get())
            .track_scroll(&h)
            .child(div().height(300.0))
            .into_element()
    });
    assert!(h.layout().is_some());
    scene.act("remove scroll box", || overflow.set(crate::Overflow::Visible));
    scene.settle().unwrap();
    let node = scene.last().walk().find(|n| n.name == Some("subscribed")).unwrap();
    assert!(node.scroll(OUTSIDE).is_none());
    scene.act("reset", || h.reset());
    scene.frame("empty geometry").unwrap();
    assert!(h.layout().is_none());
    assert_eq!(visits(&mut scene), 0);
}

#[test]
fn hw_reset_after_overflow() {
    reset_after_overflow();
}

fn thumb_start(row: u64) {
    let list = ListState::new(20.0);
    let mut scene = hundred(move || {
        virtual_each(&list, || 8, |i| i, |_| div().height(20.0))
            .height(100.0)
            .into_element()
    });
    scene.hover(25.0, 25.0);
    scene.send(Input::Wheel { dx: 0.0, dy: 20.0 });
    scene.frame("show thumb").unwrap();
    let hold = Stick::Row {
        row,
        key: Some(row),
        edge: Edge::Start,
        margin: 0.0,
        hold: Hold::WhileGrowing,
        then_end: false,
    };
    scene.act("hold", || list.set_stick(hold));
    scene.settle().unwrap();
    scene.settle().unwrap();
    assert_eq!(list.stick(), hold);
    let thumb = scene
        .last()
        .walk()
        .find(|n| n.name == Some("virtual-list-thumb"))
        .unwrap()
        .bounds(OUTSIDE);
    let x = thumb.x + thumb.width * 0.5;
    let y = thumb.y + thumb.height * 0.5;
    scene.hover(x, y);
    scene.send(Input::MouseDown { x, y });
    scene.frame("stationary press").unwrap();
    assert_eq!(list.stick(), Stick::Free);
    assert_eq!(visits(&mut scene), 0);
}

#[test]
fn hw_thumb_start() {
    thumb_start(6);
}

pub(super) fn generated(seed: u64) {
    let mut rng = crate::testing::Rng::new(seed);
    let first = rng.below(2) == 0;
    fit_sibling(first, 40.0 + f32::from(u16::try_from(rng.below(40)).unwrap()));
    edge_request(first, rng.below(2) == 0);
    duplicate();
    reset_after_overflow();
    thumb_start(5_u64.saturating_add(rng.below(2)));
    let list = ListState::new(20.0);
    let mut scene = simple(list);
    scene.check_cold(crate::app::cold_check_asked());
    let scope = Scope::new();
    let runs = scope.run(|| counter(move || (list.wheels(), list.view().top)));
    let mut expected = 1_u32;
    let mut top = 0.0_f64;
    let mut wheels = 0_u64;
    for step in 0..24 {
        let before = (wheels, top);
        let edit = if step == 0 { 0 } else { rng.below(5) };
        scene.act("generated work", || match edit {
            0 | 1 => {
                let delta = if edit == 0 { -20.0 } else { 20.0 };
                wheel(list, delta);
                wheels = wheels.saturating_add(1);
                top = (top + f64::from(delta)).clamp(0.0, 1900.0);
            }
            2 | 3 => {
                let row = rng.below(96);
                list.scroll_to_row(row);
                top = crate::convert::u64_to_f64(row) * 20.0;
            }
            _ => {}
        });
        expected = expected.saturating_add(u32::from(before != (wheels, top)));
        scene.settle().unwrap();
        let anchor = frame_anchor(&scene, 100, |_| 20.0);
        let actual = crate::convert::u64_to_f64(anchor.row) * 20.0 + f64::from(anchor.offset);
        assert_eq!(
            (actual, list.view().top, list.wheels(), runs.get()),
            (top, top, wheels, expected),
            "seed {seed} step {step}"
        );
        assert_eq!(visits(&mut scene), 0, "idle after seed {seed} step {step}");
    }
    scope.dispose();
}

#[test]
fn class11_13_57_seeded_worklist() {
    crate::testing::run_seeded(4, &[922], generated);
}
