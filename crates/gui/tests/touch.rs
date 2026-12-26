//! What a finger does as on a phone: a page glides on after a flick and
//! stops where it is touched, a slanted swipe is the page's, and a control
//! keeps its press while nothing scrolls under the finger.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]
#![expect(clippy::arithmetic_side_effects, reason = "places on a small page")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gui::prelude::*;
use gui::style::Axis;
use gui::window::Input;
use gui::{
    DragPhase, Element, Interaction, PointerKind, Scenario, ScrollHandle, Side, Signal, TouchEvent, TouchPhase,
    deferred, div, text,
};

type Clicks = Rc<Cell<u32>>;

struct Page {
    s: Scenario,
    page: ScrollHandle,
    wide: ScrollHandle,
    clicks: Clicks,
    other: Clicks,
    longs: Clicks,
    dragged: Clicks,
    look: Interaction,
}

fn count(n: &Clicks) -> impl Fn() + 'static {
    let n = Rc::clone(n);
    move || n.set(n.get() + 1)
}

/// A page 300×400 over 4,000 px: a button at 0..40, another at 40..80, one
/// that also takes a long press at 80..120, a box 300×100 over 900 px of
/// width at 120..220, a box dragged sideways at 220..260.
fn page() -> Page {
    let made: Rc<RefCell<Option<(ScrollHandle, ScrollHandle, Interaction)>>> = Rc::default();
    let (clicks, other, longs, dragged) = (
        Clicks::default(),
        Clicks::default(),
        Clicks::default(),
        Clicks::default(),
    );
    let give = Rc::clone(&made);
    let view = {
        let all = (clicks.clone(), other.clone(), longs.clone(), dragged.clone());
        move || -> Element {
            let (give, (clicks, other, longs, dragged)) = (Rc::clone(&give), all.clone());
            gui::component::once::component(move || {
                let (page, wide, look) = (ScrollHandle::new(), ScrollHandle::new(), Interaction::new());
                *give.borrow_mut() = Some((page, wide, look));
                let (c, o, l, d) = (count(&clicks), count(&other), count(&longs), count(&dragged));
                let button = |name: &'static str| div().width(200.0).height(40.0).child(text(name));
                div()
                    .width(300.0)
                    .height(400.0)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&page)
                    .child(button("one").interaction(look).on_click(move |_| c()))
                    .child(button("two").on_click(move |_| o()))
                    .child(button("held").on_click(|_| {}).on_long_press(move |_| l()))
                    .child(
                        div()
                            .height(100.0)
                            .overflow_x(Overflow::Scroll)
                            .track_scroll(&wide)
                            .child(div().width(900.0).height(80.0)),
                    )
                    .child(div().height(40.0).drag_along(|| Axis::Horizontal).on_drag(move |e| {
                        if e.phase == DragPhase::Start {
                            d();
                        }
                    }))
                    .child(div().height(3740.0))
            })
            .into_element()
        }
    };
    let mut s = Scenario::measuring(view, 300, 400, 1.0).expect("a scenario");
    s.check_cold(true);
    s.settle().expect("a first frame");
    let (page, wide, look) = made.borrow().expect("made");
    Page {
        s,
        page,
        wide,
        clicks,
        other,
        longs,
        dragged,
        look,
    }
}

impl Page {
    fn contact(&mut self, id: u64, phase: TouchPhase, at: (f32, f32)) {
        self.s.send(Input::Touch(TouchEvent::for_test(
            id,
            PointerKind::Touch,
            phase,
            at.0,
            at.1,
        )));
        self.s.settle().expect("settled");
    }

    fn finger(&mut self, phase: TouchPhase, at: (f32, f32)) {
        self.contact(1, phase, at);
    }

    fn wait(&mut self, ms: u64) {
        self.s.wait(Duration::from_millis(ms));
        self.s.settle().expect("settled");
    }

    /// A finger from `from` by `step` each 10 ms, ten times; still down.
    fn swipe(&mut self, from: (f32, f32), step: (f32, f32)) -> (f32, f32) {
        let mut at = from;
        self.finger(TouchPhase::Started, at);
        for _ in 0..10 {
            self.wait(10);
            at = (at.0 + step.0, at.1 + step.1);
            self.finger(TouchPhase::Moved, at);
        }
        at
    }

    fn flick(&mut self, from: (f32, f32), step: (f32, f32)) {
        let at = self.swipe(from, step);
        self.finger(TouchPhase::Ended, at);
    }

    fn offsets(&mut self) -> (f32, f32) {
        let (page, wide) = (self.page, self.wide);
        self.s.read(|| (page.offset().1, wide.offset().0))
    }

    /// The app scrolls the page to `to`.
    fn jump(&mut self, to: f32) {
        let page = self.page;
        self.s.act("jump", move || page.scroll_to((0.0, to)));
        self.s.settle().expect("settled");
        assert_eq!(self.offsets().0, to);
    }

    fn tap(&mut self, at: (f32, f32)) {
        self.finger(TouchPhase::Started, at);
        self.finger(TouchPhase::Ended, at);
    }
}

/// Below what else is on the page.
const BLANK: (f32, f32) = (150.0, 380.0);

#[test]
fn a_flick_glides_on_slower_and_slower() {
    let mut p = page();
    p.flick(BLANK, (0.0, -10.0));
    let lifted = p.offsets().0;
    assert_eq!(lifted, 100.0, "where the finger put it");
    p.wait(100);
    let first = p.offsets().0 - lifted;
    p.wait(100);
    let second = p.offsets().0 - lifted - first;
    assert!(first > 60.0 && second > 40.0 && second < first, "{first} then {second}");
    p.wait(4000);
    let rest = p.offsets().0;
    // Its speed, 1000 px/s, times half a second.
    assert!((440.0..=520.0).contains(&(rest - lifted)), "{rest}");
    p.wait(500);
    assert_eq!(p.offsets().0, rest, "at rest");
}

#[test]
fn a_finger_that_rests_first_leaves_it_where_it_is() {
    let mut p = page();
    let at = p.swipe(BLANK, (0.0, -10.0));
    p.wait(150);
    p.finger(TouchPhase::Ended, at);
    p.wait(500);
    assert_eq!(p.offsets().0, 100.0);
}

#[test]
fn a_touch_stops_a_glide_and_is_no_tap() {
    let mut p = page();
    // Pulled back towards the top, until the second button is at 20.
    p.jump(100.0);
    p.flick((150.0, 320.0), (0.0, 5.0));
    assert_eq!(p.offsets().0, 50.0);
    p.wait(50);
    p.finger(TouchPhase::Started, (100.0, 20.0));
    let stopped = p.offsets().0;
    assert!((21.0..45.0).contains(&stopped), "it glided: {stopped}");
    p.wait(300);
    assert_eq!(p.offsets().0, stopped, "under the finger");
    p.finger(TouchPhase::Ended, (100.0, 20.0));
    p.wait(300);
    assert_eq!(p.offsets().0, stopped);
    assert_eq!((p.clicks.get(), p.other.get()), (0, 0));
    p.tap((100.0, 20.0));
    assert_eq!((p.clicks.get(), p.other.get()), (0, 1), "the next one is a tap");
}

#[test]
fn a_glide_ends_at_the_edge_and_where_the_app_jumps() {
    let mut p = page();
    p.flick((150.0, 200.0), (0.0, 15.0));
    p.wait(300);
    assert_eq!(p.offsets().0, 0.0, "already at the top");
    p.flick(BLANK, (0.0, -10.0));
    p.wait(50);
    assert!(p.offsets().0 > 110.0, "gliding");
    p.jump(2000.0);
    p.wait(500);
    assert_eq!(p.offsets().0, 2000.0, "the app's place stays");
}

#[test]
fn a_swipe_goes_to_what_scrolls_the_way_it_mostly_goes() {
    for (step, page_moves, wide_moves) in [
        ((0.0, -12.0), true, false),
        ((-1.0, -12.0), true, false),
        ((-6.0, -12.0), true, false),
        ((-12.0, -5.0), false, true),
    ] {
        let mut p = page();
        p.swipe((200.0, 200.0), step);
        let (page, wide) = p.offsets();
        assert_eq!(
            (page > 50.0, wide > 50.0),
            (page_moves, wide_moves),
            "{step:?}: {page} {wide}"
        );
        assert!(!page_moves || wide == 0.0, "{step:?}: the box keeps still");
    }
}

#[test]
fn a_drag_along_one_axis_leaves_the_other_to_the_page() {
    let mut p = page();
    p.swipe((150.0, 240.0), (2.0, -12.0));
    assert_eq!((p.dragged.get(), p.offsets().0 > 50.0), (0, true));
    let mut p = page();
    p.swipe((50.0, 240.0), (12.0, -2.0));
    assert_eq!((p.dragged.get(), p.offsets().0), (1, 0.0));
}

#[test]
fn a_pull_that_brings_a_list_to_its_top_goes_on_to_drag_what_holds_it() {
    let made: Rc<RefCell<Option<ScrollHandle>>> = Rc::default();
    let told: Rc<RefCell<Vec<(DragPhase, f32)>>> = Rc::default();
    let view = {
        let (made, told) = (Rc::clone(&made), Rc::clone(&told));
        move || {
            let made = Rc::clone(&made);
            let told = Rc::clone(&told);
            gui::component::once::component(move || {
                let list = ScrollHandle::new();
                *made.borrow_mut() = Some(list);
                let told = Rc::clone(&told);
                div()
                    .width(300.0)
                    .height(400.0)
                    .on_drag(move |e| told.borrow_mut().push((e.phase, e.window_position.1)))
                    .takes_pan_past(Side::Bottom)
                    .child(
                        div()
                            .height(300.0)
                            .overflow_y(Overflow::Scroll)
                            .track_scroll(&list)
                            .child(div().height(900.0)),
                    )
            })
            .into_element()
        }
    };
    let mut s = Scenario::measuring(view, 300, 400, 1.0).expect("a scenario");
    s.check_cold(true);
    s.settle().expect("a first frame");
    let list = made.borrow().expect("made");
    s.act("scroll", move || list.scroll_to((0.0, 50.0)));
    s.settle().expect("settled");
    let mut finger = |phase, y| {
        s.wait(Duration::from_millis(10));
        s.send(Input::Touch(TouchEvent::for_test(
            1,
            PointerKind::Touch,
            phase,
            150.0,
            y,
        )));
        s.settle().expect("settled");
        s.read(|| list.offset().1)
    };
    finger(TouchPhase::Started, 100.0);
    assert_eq!(finger(TouchPhase::Moved, 130.0), 20.0, "the list's first");
    assert_eq!(finger(TouchPhase::Moved, 170.0), 0.0, "to its top");
    assert!(told.borrow().is_empty(), "nothing dragged yet");
    finger(TouchPhase::Moved, 200.0);
    finger(TouchPhase::Moved, 230.0);
    // Back up: it stays with what took it.
    assert_eq!(finger(TouchPhase::Moved, 190.0), 0.0);
    finger(TouchPhase::Ended, 190.0);
    let phases: Vec<(DragPhase, f32)> = told.borrow().clone();
    assert_eq!(
        phases,
        [
            (DragPhase::Start, 170.0),
            (DragPhase::Move, 200.0),
            (DragPhase::Move, 230.0),
            (DragPhase::Move, 190.0),
            (DragPhase::End, 190.0),
        ]
    );
    // Pushed up past the list's end, the finger stays the list's.
    finger(TouchPhase::Started, 290.0);
    finger(TouchPhase::Moved, 0.0);
    finger(TouchPhase::Moved, -400.0);
    assert_eq!(finger(TouchPhase::Moved, -500.0), 600.0, "its end");
    assert_eq!(finger(TouchPhase::Moved, -470.0), 570.0, "and back");
    finger(TouchPhase::Ended, -470.0);
    assert_eq!(told.borrow().len(), phases.len(), "nothing more dragged");
}

#[test]
fn a_button_held_long_is_still_clicked_and_one_with_a_long_press_is_not() {
    let mut p = page();
    p.finger(TouchPhase::Started, (100.0, 20.0));
    p.wait(1200);
    assert!(p.s.read({
        let look = p.look;
        move || look.pressed()
    }));
    p.finger(TouchPhase::Ended, (100.0, 20.0));
    assert_eq!(p.clicks.get(), 1);
    p.finger(TouchPhase::Started, (100.0, 100.0));
    p.wait(600);
    p.finger(TouchPhase::Ended, (100.0, 100.0));
    assert_eq!(p.longs.get(), 1);
}

#[test]
fn a_finger_that_slides_on_a_button_presses_it_while_it_is_near() {
    let mut p = page();
    let pressed = |p: &mut Page| {
        let look = p.look;
        p.s.read(move || look.pressed())
    };
    // Sideways, where the page does not scroll.
    p.finger(TouchPhase::Started, (150.0, 20.0));
    p.finger(TouchPhase::Moved, (175.0, 22.0));
    assert!(pressed(&mut p));
    p.finger(TouchPhase::Moved, (260.0, 24.0));
    assert!(pressed(&mut p), "60 px outside is near");
    p.finger(TouchPhase::Moved, (290.0, 24.0));
    assert!(!pressed(&mut p), "90 px is not");
    p.finger(TouchPhase::Ended, (290.0, 24.0));
    assert_eq!(p.clicks.get(), 0, "let go away from it");

    p.finger(TouchPhase::Started, (150.0, 20.0));
    p.finger(TouchPhase::Moved, (290.0, 24.0));
    p.finger(TouchPhase::Moved, (170.0, 24.0));
    assert!(pressed(&mut p), "back on it");
    p.finger(TouchPhase::Ended, (170.0, 24.0));
    assert_eq!(p.clicks.get(), 1);
    p.s.wait(gui::gesture::PRESS_STAYS);

    // Onto the next one it presses neither.
    p.finger(TouchPhase::Started, (100.0, 35.0));
    p.finger(TouchPhase::Moved, (115.0, 38.0));
    assert!(pressed(&mut p));
    p.finger(TouchPhase::Moved, (118.0, 45.0));
    assert!(!pressed(&mut p), "10 px below it is the next");
    p.finger(TouchPhase::Ended, (118.0, 45.0));
    assert_eq!((p.clicks.get(), p.other.get()), (1, 0));

    // The way the page scrolls it is a scroll, also once it turns.
    p.finger(TouchPhase::Started, (100.0, 30.0));
    p.finger(TouchPhase::Moved, (115.0, 30.0));
    p.finger(TouchPhase::Moved, (115.0, 0.0));
    assert!(!pressed(&mut p));
    p.finger(TouchPhase::Ended, (115.0, 0.0));
    assert_eq!((p.clicks.get(), p.offsets().0), (1, 30.0));
}

#[test]
fn two_fingers_press_two_buttons_and_no_one_button_twice() {
    let mut p = page();
    p.contact(1, TouchPhase::Started, (100.0, 20.0));
    p.contact(2, TouchPhase::Started, (100.0, 60.0));
    p.contact(1, TouchPhase::Ended, (100.0, 20.0));
    p.contact(2, TouchPhase::Ended, (100.0, 60.0));
    assert_eq!((p.clicks.get(), p.other.get()), (1, 1));
    p.contact(1, TouchPhase::Started, (100.0, 20.0));
    p.contact(2, TouchPhase::Started, (120.0, 20.0));
    p.contact(1, TouchPhase::Ended, (100.0, 20.0));
    p.contact(2, TouchPhase::Ended, (120.0, 20.0));
    assert_eq!(p.clicks.get(), 1);
}

/// A box that opens two items under a held finger, the first right there.
fn held_menu() -> (Scenario, Rc<RefCell<Vec<&'static str>>>) {
    let picked: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let out = Rc::clone(&picked);
    let mut s = Scenario::measuring(
        move || {
            let out = Rc::clone(&out);
            gui::component::once::component(move || {
                let open = gui::Signal::new(false);
                let item = move |name: &'static str| {
                    let (over, out) = (Rc::clone(&out), Rc::clone(&out));
                    div()
                        .height(40.0)
                        .on_pointer_move(move |_| {
                            if over.borrow().last() != Some(&"over") {
                                over.borrow_mut().push("over");
                            }
                        })
                        .on_release(move |_| out.borrow_mut().push(name))
                        .child(text(name))
                };
                div()
                    .size(pct(100.0))
                    .on_long_press(move |_| open.set(true))
                    .child(gui::component::show(
                        move || open.get(),
                        move || {
                            deferred(
                                gui::Positioning::At { x: 50.0, y: 80.0 },
                                div().width(200.0).child(item("first")).child(item("second")),
                            )
                        },
                    ))
            })
            .into_element()
        },
        300,
        400,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("a first frame");
    (s, picked)
}

#[test]
fn a_hold_that_opens_a_menu_under_the_finger_picks_nothing_until_it_slides() {
    let touch = |s: &mut Scenario, phase, x, y| {
        s.send(Input::Touch(TouchEvent::for_test(1, PointerKind::Touch, phase, x, y)));
        s.settle().expect("settled");
    };
    for drift in [0.0, 5.0, 9.0] {
        let (mut s, picked) = held_menu();
        touch(&mut s, TouchPhase::Started, 100.0, 100.0);
        s.wait(Duration::from_millis(600));
        s.settle().expect("settled");
        touch(&mut s, TouchPhase::Moved, 100.0, 100.0 + drift);
        touch(&mut s, TouchPhase::Ended, 100.0, 100.0 + drift);
        assert!(picked.borrow().is_empty(), "{drift}: {:?}", picked.borrow());
    }
    let (mut s, picked) = held_menu();
    touch(&mut s, TouchPhase::Started, 100.0, 100.0);
    s.wait(Duration::from_millis(600));
    s.settle().expect("settled");
    let _held = s.take_haptic();
    touch(&mut s, TouchPhase::Moved, 100.0, 140.0);
    assert_eq!(*picked.borrow(), ["over"], "the item under it is told");
    assert!(s.take_haptic(), "with a tick");
    touch(&mut s, TouchPhase::Moved, 100.0, 142.0);
    assert!(!s.take_haptic(), "one an item");
    touch(&mut s, TouchPhase::Ended, 100.0, 142.0);
    assert_eq!(*picked.borrow(), ["over", "second"]);
}

type Told = Rc<RefCell<Vec<(DragPhase, u32)>>>;

/// Text an app selects itself, by a drag a finger starts by holding: what its
/// drag was told.
fn held_text() -> (Scenario, Told, Clicks) {
    let (told, clicks) = (Told::default(), Clicks::default());
    let (tell, click) = (Rc::clone(&told), clicks.clone());
    let view = move || -> Element {
        let (tell, c) = (Rc::clone(&tell), count(&click));
        div()
            .size(pct(100.0))
            .drag_after_long_press()
            .on_drag(move |e| tell.borrow_mut().push((e.phase, e.count)))
            .on_click(move |_| c())
            .child(text("some words"))
            .into_element()
    };
    let mut s = Scenario::measuring(view, 300, 400, 1.0).expect("a scenario");
    s.check_cold(true);
    s.settle().expect("a first frame");
    (s, told, clicks)
}

#[test]
fn a_tap_is_no_drag_where_a_finger_drags_by_holding() {
    let (mut s, told, clicks) = held_text();
    let at = (20.0, 10.0);
    let finger = |s: &mut Scenario, phase| {
        s.send(Input::Touch(TouchEvent::for_test(
            1,
            PointerKind::Touch,
            phase,
            at.0,
            at.1,
        )));
        s.settle().expect("settled");
    };
    // One tap, then two more at once: clicks, and nothing dragged.
    for _ in 0..3 {
        finger(&mut s, TouchPhase::Started);
        finger(&mut s, TouchPhase::Ended);
    }
    assert_eq!(told.borrow().as_slice(), &[], "a tap drags nothing");
    assert_eq!(clicks.get(), 3);
    // Held, it drags until it lifts, and is no click.
    finger(&mut s, TouchPhase::Started);
    s.wait(Duration::from_millis(600));
    s.settle().expect("held");
    finger(&mut s, TouchPhase::Ended);
    let phases: Vec<_> = told.take().into_iter().map(|(phase, _)| phase).collect();
    assert_eq!(phases.first(), Some(&DragPhase::Start));
    assert_eq!(phases.last(), Some(&DragPhase::End));
    assert_eq!(clicks.get(), 3);
    // A mouse drags as it presses.
    s.send(Input::PointerMoved { x: at.0, y: at.1 });
    s.send(Input::MouseDown { x: at.0, y: at.1 });
    assert_eq!(told.borrow().as_slice(), &[(DragPhase::Start, 1)]);
}

/// A page 300×400 over a text of 2,000 px made again at each `grow`, as an
/// answer still being written is.
fn written() -> (Scenario, ScrollHandle, Signal<u32>) {
    type Made = Option<(ScrollHandle, Signal<u32>)>;
    let made: Rc<Cell<Made>> = Rc::default();
    let give = Rc::clone(&made);
    let view = move || -> Element {
        let give = Rc::clone(&give);
        gui::component::once::component(move || {
            let (page, pieces) = (ScrollHandle::new(), Signal::new(0));
            give.set(Some((page, pieces)));
            div()
                .width(300.0)
                .height(400.0)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&page)
                .child(gui::component::redraw(
                    move || pieces.get(),
                    |n| div().height(2000.0).child(text(format!("some words {n}"))),
                ))
        })
        .into_element()
    };
    let mut s = Scenario::measuring(view, 300, 400, 1.0).expect("a scenario");
    s.check_cold(true);
    s.settle().expect("a first frame");
    let (page, pieces) = made.get().expect("made");
    (s, page, pieces)
}

#[test]
fn a_finger_scrolls_on_while_what_it_went_down_on_is_made_again() {
    let (mut s, page, pieces) = written();
    let finger = |s: &mut Scenario, phase, y| {
        s.send(Input::Touch(TouchEvent::for_test(
            1,
            PointerKind::Touch,
            phase,
            20.0,
            y,
        )));
        s.settle().expect("settled");
    };
    let grow = |s: &mut Scenario| {
        s.act("grow", move || pieces.update(|n| *n += 1));
        s.settle().expect("grown");
    };
    // On the words. They are made again before it has gone far enough to
    // scroll, and again as it scrolls.
    finger(&mut s, TouchPhase::Started, 10.0);
    grow(&mut s);
    finger(&mut s, TouchPhase::Moved, -30.0);
    assert_eq!(s.read(|| page.offset().1), 40.0, "made again before it scrolled");
    grow(&mut s);
    finger(&mut s, TouchPhase::Moved, -90.0);
    assert_eq!(s.read(|| page.offset().1), 100.0, "made again as it scrolls");
}
