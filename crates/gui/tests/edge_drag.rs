//! `Div::edge_drag`: a finger from a node's edge, away from it, drags that
//! node ahead of the scrollers inside; a tap there, a pan along the edge or
//! a pan that starts inside goes to what is under the finger.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "a scenario that cannot run is a failed test; offsets are small"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gui::app::Scenario;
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
    assert_eq!(down.offset(), (0.0, 60.0), "a pan along the edge scrolls the transcript");
    assert!(drags.borrow().is_empty(), "and drags nothing");

    contact(&mut s, touch, TouchPhase::Started, (10.0, 220.0));
    contact(&mut s, touch, TouchPhase::Ended, (10.0, 220.0));
    assert_eq!(taps.get(), 1, "a tap at the edge lands on the button");
    assert!(drags.borrow().is_empty(), "and drags nothing");

    pan(&mut s, PointerKind::Pen, (10.0, 220.0), (60.0, 0.0));
    pan(&mut s, PointerKind::Pen, (10.0, 220.0), (60.0, 0.0));
    assert!(drags.borrow().is_empty(), "a pen never edge-drags");
}
