//! `Div::edge_drag`: a finger from a node's edge, away from it, drags that
//! node ahead of the scrollers inside; a tap there, a pan along the edge or
//! a pan that starts inside goes to what is under the finger.

#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gui::app::Scenario;
use gui::clock;
use gui::compositor::{Dispatched, Seen, WheelInput, WheelPhase};
use gui::events::DragPhase;
use gui::prelude::*;
use gui::window::Input;
use gui::{PointerKind, ScrollHandle, Side, TouchEvent, TouchPhase, div, text};

fn contact(s: &mut Scenario, kind: PointerKind, phase: TouchPhase, (x, y): (f32, f32)) {
    s.send(Input::Touch(TouchEvent::for_test(3, kind, phase, x, y)));
    s.settle().expect("settled");
}

fn pan(s: &mut Scenario, kind: PointerKind, from: (f32, f32), by: (f32, f32)) {
    let to = (from.0 + by.0, from.1 + by.1);
    let mid = (from.0 + by.0 / 2.0, from.1 + by.1 / 2.0);
    contact(s, kind, TouchPhase::Started, from);
    contact(s, kind, TouchPhase::Moved, mid);
    contact(s, kind, TouchPhase::Moved, to);
    contact(s, kind, TouchPhase::Ended, to);
}

#[test]
fn a_finger_from_the_edge_drags_the_page_ahead_of_what_scrolls_inside() {
    let drags: Rc<RefCell<Vec<DragPhase>>> = Rc::default();
    let taps = Rc::new(Cell::new(0));
    let (across, down) = (ScrollHandle::new(), ScrollHandle::new());
    let (d, t) = (Rc::clone(&drags), Rc::clone(&taps));
    let mut s = Scenario::measuring(
        move || {
            let (d, t) = (Rc::clone(&d), Rc::clone(&t));
            div()
                .width(400.0)
                .height(600.0)
                .edge_drag(Side::Left)
                .on_drag(move |e| d.borrow_mut().push(e.phase))
                // A code block that scrolls sideways, from the page's edge.
                .child(
                    div()
                        .track_scroll(&across)
                        .width(400.0)
                        .height(100.0)
                        .overflow_x(Overflow::Scroll)
                        .child(div().width(2000.0).height(100.0).child(text("Code"))),
                )
                // A button at the edge.
                .child(
                    div()
                        .width(80.0)
                        .height(40.0)
                        .margin_top(100.0)
                        .on_click(move |_| t.set(t.get() + 1))
                        .child(text("Back")),
                )
                // A transcript that scrolls down.
                .child(
                    div()
                        .track_scroll(&down)
                        .width(400.0)
                        .height(300.0)
                        .overflow_y(Overflow::Scroll)
                        .child(div().height(3000.0).child(text("Transcript"))),
                )
                .into_element()
        },
        800,
        600,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("settled");
    let touch = PointerKind::Touch;

    pan(&mut s, touch, (200.0, 50.0), (-60.0, 0.0));
    assert_eq!(across.offset(), (60.0, 0.0), "a pan inside scrolls the code");
    assert!(drags.borrow().is_empty(), "and drags nothing");

    pan(&mut s, touch, (10.0, 50.0), (60.0, 2.0));
    assert_eq!(
        *drags.borrow(),
        [DragPhase::Start, DragPhase::Move, DragPhase::Move, DragPhase::End],
        "from the edge, away from it, the page drags"
    );
    assert_eq!(across.offset(), (60.0, 0.0), "though the code could scroll back");
    drags.borrow_mut().clear();

    pan(&mut s, touch, (10.0, 400.0), (2.0, -60.0));
    assert_eq!(
        down.offset(),
        (0.0, 60.0),
        "a pan along the edge scrolls the transcript"
    );
    assert!(drags.borrow().is_empty(), "and drags nothing");

    contact(&mut s, touch, TouchPhase::Started, (10.0, 220.0));
    contact(&mut s, touch, TouchPhase::Ended, (10.0, 220.0));
    assert_eq!(taps.get(), 1, "a tap at the edge lands on the button");
    assert!(drags.borrow().is_empty(), "and drags nothing");

    pan(&mut s, PointerKind::Pen, (10.0, 220.0), (60.0, 0.0));
    pan(&mut s, PointerKind::Pen, (10.0, 220.0), (60.0, 0.0));
    assert!(drags.borrow().is_empty(), "a pen never edge-drags");
}

/// A trackpad step at `t` seconds, through the compositor as the render
/// thread takes it, and on to the UI when it hands it there.
fn trackpad(s: &mut Scenario, at: (f32, f32), delta: (f32, f32), phase: WheelPhase, t: f32) {
    clock::advance_to(Duration::from_secs_f32(t));
    let seen = s.compositor().presented().frame;
    let w = WheelInput {
        point: at,
        delta,
        time: clock::nanos_of(t),
        precise: true,
        phase,
        seen: Seen::Frame(seen),
    };
    if let Dispatched::Ui(input) = s.compositor().dispatch_wheel(w) {
        s.send(input);
    }
    s.compositor().tick(t);
    s.frame("step").expect("a frame");
}

/// One trackpad gesture: down moving, its moves, the lift, then momentum.
fn gesture(s: &mut Scenario, at: (f32, f32), moves: &[(f32, f32)], t0: f32) -> f32 {
    let mut t = t0;
    for (k, d) in moves.iter().enumerate() {
        let phase = if k == 0 { WheelPhase::Began } else { WheelPhase::Changed };
        trackpad(s, at, *d, phase, t);
        t += 0.016;
    }
    let last = moves.last().copied().unwrap_or_default();
    trackpad(s, at, (0.0, 0.0), WheelPhase::Ended, t);
    for (k, phase) in [
        WheelPhase::MomentumBegan,
        WheelPhase::Momentum,
        WheelPhase::MomentumEnded,
    ]
    .into_iter()
    .enumerate()
    {
        t += 0.016;
        let fade = if k == 2 { 0.0 } else { 0.5 };
        trackpad(s, at, (last.0 * fade, last.1 * fade), phase, t);
    }
    t + 0.5
}

#[test]
fn a_trackpad_pull_past_the_start_drags_the_page_and_every_other_gesture_scrolls() {
    let drags: Rc<RefCell<Vec<(DragPhase, f32)>>> = Rc::default();
    let (across, down) = (ScrollHandle::new(), ScrollHandle::new());
    let d = Rc::clone(&drags);
    let mut s = Scenario::measuring(
        move || {
            let d = Rc::clone(&d);
            div()
                .width(400.0)
                .height(600.0)
                .edge_drag(Side::Left)
                .on_drag(move |e| d.borrow_mut().push((e.phase, e.window_position.0)))
                .child(
                    div()
                        .track_scroll(&across)
                        .width(400.0)
                        .height(100.0)
                        .overflow_x(Overflow::Scroll)
                        .child(div().width(2000.0).height(100.0).child(text("Code"))),
                )
                .child(
                    div()
                        .track_scroll(&down)
                        .width(400.0)
                        .height(500.0)
                        .overflow_y(Overflow::Scroll)
                        .child(div().height(3000.0).child(text("Transcript"))),
                )
                .into_element()
        },
        800,
        600,
        1.0,
    )
    .expect("a scenario");
    s.frame("A").expect("a frame");
    let mut t = clock::current_seconds() + 0.1;

    // Fingers right over the transcript (content pulled past its start
    // sideways, with a little vertical noise): the page drags, its
    // pointer carried by the fingers; the lift ends it, the momentum
    // after drags nothing, and the transcript stays.
    t = gesture(&mut s, (200.0, 400.0), &[(-8.0, 0.3), (-20.0, 0.0), (-30.0, 0.0)], t);
    let phases: Vec<DragPhase> = drags.borrow().iter().map(|(p, _)| *p).collect();
    assert_eq!(
        phases,
        [
            DragPhase::Start,
            DragPhase::Move,
            DragPhase::Move,
            DragPhase::Move,
            DragPhase::End
        ],
        "{:?}",
        drags.borrow()
    );
    let xs: Vec<f32> = drags.borrow().iter().map(|(_, x)| *x).collect();
    assert_eq!(
        xs,
        [200.0, 208.0, 228.0, 258.0, 258.0],
        "the pointer follows the fingers"
    );
    assert_eq!(down.offset(), (0.0, 0.0), "the transcript did not move");
    drags.borrow_mut().clear();

    // Up and down: the transcript scrolls, on the compositor.
    t = gesture(&mut s, (200.0, 400.0), &[(0.0, 20.0), (0.0, 20.0)], t);
    assert!(down.offset().1 > 0.0, "the transcript scrolled: {:?}", down.offset());
    assert!(drags.borrow().is_empty(), "and nothing dragged");

    // Sideways over the code block, which can scroll that way: it scrolls,
    // both ways, and nothing drags.
    t = gesture(&mut s, (200.0, 50.0), &[(30.0, 0.0), (30.0, 0.0)], t);
    let scrolled = across.offset().0;
    assert!(scrolled > 0.0, "the code scrolled on: {:?}", across.offset());
    gesture(&mut s, (200.0, 50.0), &[(-10.0, 0.0), (-10.0, 0.0)], t);
    assert!(across.offset().0 < scrolled, "and back: {:?}", across.offset());
    assert!(drags.borrow().is_empty(), "and nothing dragged");
}
