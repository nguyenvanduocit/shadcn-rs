//! A finger that misses a small control by a little presses it (D533): its
//! box reaches 44 points each way it is smaller, for a finger's tap alone.
//!
//! - The seeded generator builds boxes with clicks, disabled ones, unseen
//!   ones, boxes that clip and a layer, and taps them all over. Its referee
//!   decides who gets each tap from the test's own description of the boxes,
//!   by looking at every one; each broken variant of the rule is shown to
//!   disagree with it.
//! - Class 1: a click that panics. Class 3, 8, 9: the control is gone, made
//!   again, moved or disabled between the finger's down and its lift.
//!   Class 7: a control in a control, a layer, a clip, a scaled group.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gui::prelude::*;
use gui::window::Input;
use gui::{
    Calc, Dismiss, DismissPolicy, Div, Element, Interaction, Layer, Origin, PointerKind, Positioning, Scenario,
    SelectionArea, Signal, TextField, TouchEvent, TouchPhase, deferred, div, span, text, text_input,
};

type Taps = Rc<RefCell<Vec<&'static str>>>;

fn at(x: f32, y: f32, w: f32, h: f32) -> Div {
    div().position(Position::Absolute).left(x).top(y).width(w).height(h)
}

struct Page {
    s: Scenario,
    taps: Taps,
}

/// A page of 400×300 holding what `view` adds to it; `view`'s second
/// argument makes a control that says its name when clicked.
fn page(view: impl Fn(Div, &dyn Fn(Div, &'static str) -> Div) -> Div + 'static) -> Page {
    let taps = Taps::default();
    let told = Rc::clone(&taps);
    let view = Rc::new(view);
    let mut s = Scenario::measuring(
        move || -> Element {
            let (told, view) = (Rc::clone(&told), Rc::clone(&view));
            gui::component::once::component(move || {
                let tell = |d: Div, name: &'static str| {
                    let told = Rc::clone(&told);
                    d.named(name).on_click(move |_| told.borrow_mut().push(name))
                };
                view(div().position(Position::Relative).width(400.0).height(300.0), &tell)
            })
            .into_element()
        },
        400,
        300,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.settle().expect("a first frame");
    Page { s, taps }
}

impl Page {
    fn contact(&mut self, kind: PointerKind, phase: TouchPhase, (x, y): (f32, f32)) {
        self.s.send(Input::Touch(TouchEvent::for_test(1, kind, phase, x, y)));
        self.s.settle().expect("settled");
    }

    fn finger(&mut self, phase: TouchPhase, at: (f32, f32)) {
        self.contact(PointerKind::Touch, phase, at);
    }

    /// Time for the next tap to be no second one of a double tap.
    fn rest(&mut self) {
        self.s.wait(Duration::from_millis(600));
        self.s.settle().expect("settled");
    }

    /// What a finger's tap at `(x, y)` clicked.
    fn tap(&mut self, x: f32, y: f32) -> Vec<&'static str> {
        self.finger(TouchPhase::Started, (x, y));
        self.finger(TouchPhase::Ended, (x, y));
        self.rest();
        self.taps.take()
    }
}

#[test]
fn a_tap_beside_a_small_control_presses_it() {
    let mut p = page(|d, tell| d.child(tell(at(100.0, 100.0, 24.0, 24.0), "icon")));
    // 24 grows by 10 on each side.
    for (x, y) in [
        (91.0, 112.0),
        (133.0, 112.0),
        (112.0, 91.0),
        (112.0, 133.0),
        (91.0, 91.0),
    ] {
        assert_eq!(p.tap(x, y), ["icon"], "at {x},{y}");
    }
    for (x, y) in [(89.0, 112.0), (135.0, 112.0), (112.0, 89.0), (112.0, 135.0)] {
        assert!(p.tap(x, y).is_empty(), "at {x},{y}");
    }
    assert_eq!(p.tap(112.0, 112.0), ["icon"], "on it");
}

#[test]
fn a_mouse_and_a_pen_stay_exact() {
    let mut p = page(|d, tell| d.child(tell(at(100.0, 100.0, 24.0, 24.0), "icon")));
    p.s.click(95.0, 112.0);
    p.contact(PointerKind::Pen, TouchPhase::Started, (95.0, 112.0));
    p.contact(PointerKind::Pen, TouchPhase::Ended, (95.0, 112.0));
    assert!(p.taps.take().is_empty());
}

#[test]
fn of_two_small_controls_the_nearer_is_pressed() {
    let mut p = page(|d, tell| {
        d.child(tell(at(100.0, 100.0, 24.0, 24.0), "left"))
            .child(tell(at(136.0, 100.0, 24.0, 24.0), "right"))
    });
    // Across both and the gap between them: no point of it is dead.
    for step in 0_u8..34 {
        let x = 91.25 + f32::from(step) * 2.0;
        let want = if x < 130.0 { "left" } else { "right" };
        assert_eq!(p.tap(x, 112.0), [want], "at {x}");
    }
}

/// Who it is for is settled as the finger goes down.
#[test]
fn a_finger_that_rolls_a_little_keeps_its_control() {
    let mut p = page(|d, tell| {
        d.child(tell(at(100.0, 100.0, 24.0, 24.0), "left"))
            .child(tell(at(136.0, 100.0, 24.0, 24.0), "right"))
    });
    p.finger(TouchPhase::Started, (128.0, 112.0));
    p.finger(TouchPhase::Moved, (133.0, 112.0));
    p.finger(TouchPhase::Ended, (137.0, 112.0));
    assert_eq!(p.taps.take(), ["left"]);
    p.rest();
    // Off what it reaches, and still within what a tap may move.
    p.finger(TouchPhase::Started, (92.0, 112.0));
    p.finger(TouchPhase::Moved, (85.0, 112.0));
    p.finger(TouchPhase::Ended, (85.0, 112.0));
    assert_eq!(p.taps.take(), ["left"]);
}

#[test]
fn a_side_of_44_or_more_does_not_grow() {
    let mut p = page(|d, tell| d.child(tell(at(100.0, 100.0, 44.0, 20.0), "wide")));
    assert!(p.tap(98.0, 110.0).is_empty(), "beside it");
    assert!(p.tap(146.0, 110.0).is_empty(), "on the other side");
    assert_eq!(p.tap(120.0, 90.0), ["wide"], "above it");
}

/// Two rows of 34 without a gap between them, each a control with a 24
/// action at its end.
#[test]
fn an_action_in_a_row_comes_before_its_row_and_no_other() {
    let mut p = page(|d, tell| {
        d.child(tell(at(0.0, 100.0, 300.0, 34.0), "row one").child(tell(at(260.0, 5.0, 24.0, 24.0), "one's action")))
            .child(tell(at(0.0, 134.0, 300.0, 34.0), "row two").child(tell(at(260.0, 5.0, 24.0, 24.0), "two's action")))
    });
    let first = |t: Vec<&'static str>| t.first().copied();
    assert_eq!(first(p.tap(100.0, 117.0)), Some("row one"));
    assert_eq!(first(p.tap(252.0, 117.0)), Some("one's action"), "beside it");
    assert_eq!(first(p.tap(292.0, 117.0)), Some("one's action"), "at the row's end");
    assert_eq!(first(p.tap(272.0, 101.0)), Some("one's action"), "above it, in its row");
    assert_eq!(first(p.tap(248.0, 117.0)), Some("row one"), "12 beside it");
    // 6 below the first row's action and 4 above the second's: its own row's.
    assert_eq!(first(p.tap(272.0, 135.0)), Some("two's action"));
    // The second row's, though the first's reaches here too.
    assert_eq!(first(p.tap(100.0, 135.0)), Some("row two"));
}

/// What is in a control does not reach out of it: outside the row the tap is
/// the row's, where it is small enough to have a reach, and it goes to what
/// lies in the middle of the row there.
#[test]
fn an_action_does_not_reach_out_of_its_row() {
    let mut p = page(|d, tell| {
        d.child(tell(at(0.0, 100.0, 300.0, 60.0), "tall row").child(tell(at(260.0, 2.0, 24.0, 24.0), "its action")))
            .child(tell(at(0.0, 200.0, 300.0, 34.0), "row").child(tell(at(260.0, 5.0, 24.0, 24.0), "action")))
    });
    let first = |t: Vec<&'static str>| t.first().copied();
    assert_eq!(first(p.tap(272.0, 97.0)), None, "5 above the action, out of its row");
    assert_eq!(first(p.tap(100.0, 197.0)), Some("row"));
    assert_eq!(first(p.tap(272.0, 197.0)), Some("action"), "in line with the action");
}

/// A row's action nobody can see takes no tap beside it: the row does.
#[test]
fn a_control_that_does_not_show_gets_no_tap_beside_it() {
    let show: Rc<Cell<Option<Signal<bool>>>> = Rc::default();
    let give = Rc::clone(&show);
    let mut p = page(move |d, tell| {
        let on = Signal::new(false);
        give.set(Some(on));
        let faded = move || if on.get() { 1.0 } else { 0.0 };
        d.child(
            tell(at(0.0, 100.0, 300.0, 34.0), "row")
                .child(tell(at(260.0, 5.0, 24.0, 24.0), "faded").opacity(faded))
                .child(
                    at(160.0, 0.0, 60.0, 34.0)
                        .opacity(faded)
                        .child(tell(at(20.0, 5.0, 24.0, 24.0), "in a faded box")),
                )
                .child(tell(at(60.0, 5.0, 24.0, 24.0), "invisible").invisible(move || !on.get())),
        )
    });
    let show = show.take().expect("made");
    let first = |t: Vec<&'static str>| t.first().copied();
    for x in [252.0, 174.0, 54.0] {
        assert_eq!(first(p.tap(x, 117.0)), Some("row"), "unseen, at {x}");
    }
    assert_eq!(first(p.tap(272.0, 117.0)), Some("faded"), "on it, as before");
    p.s.act("show", || show.set(true));
    p.rest();
    for (x, name) in [(252.0, "faded"), (174.0, "in a faded box"), (54.0, "invisible")] {
        assert_eq!(first(p.tap(x, 117.0)), Some(name), "shown, at {x}");
    }
}

/// The same with the look a row has under a mouse: what shows as the row is
/// hovered is not there for a finger.
#[test]
fn a_tap_beside_an_action_shown_on_hover_is_the_rows() {
    let mut p = page(|d, tell| {
        let row = Interaction::new();
        let action = tell(at(260.0, 5.0, 24.0, 24.0), "action");
        let action = action.opacity(move || if row.hovered() { 1.0 } else { 0.0 });
        d.child(tell(at(0.0, 100.0, 300.0, 34.0), "row").interaction(row).child(action))
    });
    assert_eq!(p.tap(252.0, 117.0), ["row"]);
}

#[test]
fn a_link_in_a_text_keeps_its_own_taps() {
    let taps = Taps::default();
    let told = Rc::clone(&taps);
    let mut p = page(move |d, tell| {
        let told = Rc::clone(&told);
        d.child(
            at(0.0, 100.0, 300.0, 20.0).line_height(20.0).child(
                text("")
                    .span(span("linklinklink").on_click(move |_| told.borrow_mut().push("link")))
                    .span(span(" and words that go on")),
            ),
        )
        .child(tell(at(20.0, 126.0, 24.0, 24.0), "below the link"))
        .child(tell(at(150.0, 126.0, 24.0, 24.0), "below the words"))
    });
    assert!(p.tap(32.0, 114.0).is_empty(), "12 from the button, on the link");
    assert_eq!(taps.take(), ["link"]);
    assert!(p.tap(32.0, 118.0).is_empty(), "8 from it, on the link");
    assert_eq!(taps.take(), ["link"]);
    assert_eq!(p.tap(162.0, 118.0), ["below the words"]);
    assert!(taps.take().is_empty());
}

#[test]
fn a_row_beside_a_small_control_keeps_its_own_taps() {
    let mut p = page(|d, tell| {
        d.child(tell(at(0.0, 100.0, 100.0, 24.0), "one"))
            .child(tell(at(0.0, 124.0, 100.0, 24.0), "two"))
            .child(tell(at(100.0, 124.0, 24.0, 24.0), "icon"))
    });
    assert_eq!(p.tap(50.0, 123.0), ["one"]);
    assert_eq!(p.tap(50.0, 125.0), ["two"]);
    assert_eq!(p.tap(99.0, 136.0), ["two"], "a point on it, not the icon's");
}

#[test]
fn it_does_not_reach_out_of_what_clips_it() {
    let mut p = page(|d, tell| {
        d.child(
            at(0.0, 0.0, 200.0, 100.0)
                .overflow(Overflow::Hidden)
                .child(tell(at(20.0, 74.0, 24.0, 24.0), "clipped"))
                // Its middle is out of the box.
                .child(tell(at(120.0, 90.0, 24.0, 24.0), "cut")),
        )
        .child(tell(at(20.0, 200.0, 24.0, 24.0), "free"))
    });
    assert_eq!(p.tap(32.0, 70.0), ["clipped"], "in the box");
    assert!(p.tap(32.0, 103.0).is_empty(), "past the box's edge");
    assert!(p.tap(132.0, 86.0).is_empty(), "near what shows of the other");
    assert_eq!(p.tap(132.0, 95.0), ["cut"], "on what shows of it");
    assert_eq!(p.tap(32.0, 195.0), ["free"]);
}

#[test]
fn it_does_not_reach_through_a_layer_or_what_covers_it() {
    let mut p = page(|d, tell| {
        d.child(tell(at(100.0, 100.0, 24.0, 24.0), "under"))
            .child(tell(at(200.0, 200.0, 24.0, 24.0), "covered"))
            // Over the middle of it, and past it.
            .child(at(208.0, 190.0, 60.0, 60.0))
            .child(deferred(
                Positioning::At { x: 126.0, y: 90.0 },
                div()
                    .width(60.0)
                    .height(60.0)
                    .layer(Layer::new().modal(false).dismiss(DismissPolicy::NONE))
                    .child(tell(div().width(24.0).height(24.0), "over")),
            ))
    });
    assert_eq!(p.tap(95.0, 112.0), ["under"]);
    assert!(p.tap(130.0, 130.0).is_empty(), "on the layer, 6 from what is under it");
    assert_eq!(p.tap(155.0, 100.0), ["over"], "in the layer");
    assert!(p.tap(138.0, 85.0).is_empty(), "above the layer, 5 from what is in it");
    assert!(p.tap(195.0, 212.0).is_empty(), "beside what is covered");
}

/// As a dialog is made: one deferred box that fills the window holds the
/// backdrop and, over it, the panel, which is the layer.
#[test]
fn a_tap_on_the_backdrop_dismisses_beside_the_close_button_too() {
    let asked: Rc<Cell<u32>> = Rc::default();
    let count = Rc::clone(&asked);
    let mut p = page(move |d, tell| {
        let count = Rc::clone(&count);
        let layer = move || {
            let count = Rc::clone(&count);
            Layer::new()
                .modal(true)
                .dismiss(DismissPolicy::NONE.pointer_outside(true))
                .on_dismiss(move |_| {
                    count.set(count.get().saturating_add(1));
                    Dismiss::Veto
                })
        };
        d.child(deferred(
            Positioning::Fill,
            div()
                .position(Position::Relative)
                .size(gui::pct(100.0))
                .child(at(0.0, 0.0, 400.0, 300.0))
                .child(tell(at(20.0, 20.0, 24.0, 24.0), "on the backdrop"))
                .child(
                    at(100.0, 100.0, 200.0, 100.0)
                        .layer(layer)
                        .child(tell(at(174.0, 2.0, 24.0, 24.0), "close")),
                ),
        ))
    });
    assert_eq!(p.tap(270.0, 114.0), ["close"], "beside it, in the panel");
    assert_eq!(asked.take(), 0);
    assert!(p.tap(304.0, 114.0).is_empty(), "6 from it, on the backdrop");
    assert_eq!(asked.take(), 1);
    assert!(p.tap(286.0, 97.0).is_empty(), "5 above it, on the backdrop");
    assert_eq!(asked.take(), 1);
    // On the backdrop's own side the rule holds as anywhere.
    assert_eq!(p.tap(50.0, 32.0), ["on the backdrop"]);
}

#[test]
fn a_disabled_control_keeps_its_place() {
    let mut p = page(|d, tell| {
        d.child(tell(at(100.0, 100.0, 24.0, 24.0), "off").disabled(true))
            .child(tell(at(130.0, 100.0, 24.0, 24.0), "on"))
    });
    assert!(p.tap(122.0, 112.0).is_empty(), "on it, 8 from the other");
    assert!(p.tap(125.0, 112.0).is_empty(), "nearer to it");
    assert_eq!(p.tap(129.0, 112.0), ["on"]);
}

/// 44 is what the finger sees: a group drawn twice as large.
#[test]
fn it_is_measured_on_the_screen() {
    let mut p = page(|d, tell| {
        d.child(
            at(0.0, 0.0, 100.0, 100.0)
                .origin(Origin::At([Calc::px(0.0); 2]))
                .scale(2.0)
                .child(tell(at(20.0, 20.0, 22.0, 10.0), "drawn 44 by 20")),
        )
    });
    assert_eq!(p.tap(60.0, 30.0), ["drawn 44 by 20"], "10 above it");
    assert!(p.tap(60.0, 26.0).is_empty(), "14 above it");
    assert!(p.tap(37.0, 50.0).is_empty(), "beside it");
}

/// Along the sides of a turned control, not of the box around it: `(1, 1)`
/// away from a 100 by 10 one at 45 degrees is 1.4 off its middle line.
#[test]
fn a_turned_control_reaches_along_its_own_sides() {
    let mut p = page(|d, tell| d.child(tell(at(100.0, 145.0, 100.0, 10.0).rotate(45.0), "turned")));
    // 20 off its middle line, 15 off its side; then 24 and 19.
    assert_eq!(p.tap(150.0 - 14.1, 150.0 + 14.1), ["turned"]);
    assert!(p.tap(150.0 - 17.0, 150.0 + 17.0).is_empty());
    assert!(p.tap(115.0, 185.0).is_empty(), "in the box around it, 44 off its side");
}

/// The corners a round control does not fill are beside it too.
#[test]
fn the_corner_of_a_round_control_is_its() {
    let mut p = page(|d, tell| d.child(tell(at(100.0, 100.0, 24.0, 24.0).radius(12.0), "round")));
    assert_eq!(p.tap(101.0, 101.0), ["round"]);
}

#[test]
fn a_tap_just_outside_an_input_goes_into_it() {
    let field = Rc::new(Cell::new(None));
    let give = Rc::clone(&field);
    let mut p = page(move |d, _| {
        let made = TextField::new("words");
        give.set(Some(made));
        d.child(at(50.0, 100.0, 200.0, 24.0).child(text_input(&made).width(200.0).height(24.0)))
    });
    let field = field.take().expect("made");
    p.tap(60.0, 94.0);
    assert!(p.s.read(|| field.focus.is_focused()));
}

#[test]
fn what_it_is_told_lies_in_the_control() {
    let told: Rc<Cell<Option<(f32, f32)>>> = Rc::default();
    let give = Rc::clone(&told);
    let mut p = page(move |d, _| {
        let give = Rc::clone(&give);
        d.child(at(100.0, 100.0, 60.0, 24.0).on_click(move |e| {
            give.set(Some((e.x - e.bounds.x, e.y - e.bounds.y)));
        }))
    });
    p.tap(120.0, 95.0);
    assert_eq!(told.take(), Some((20.0, 12.0)));
}

/// A tap on text beside a small button is the button's; held there, it
/// selects the text.
#[test]
fn holding_beside_a_control_is_what_lies_there() {
    let area = Rc::new(Cell::new(None));
    let give = Rc::clone(&area);
    let mut p = page(move |d, tell| {
        let made = SelectionArea::new();
        give.set(Some(made));
        d.child(
            at(0.0, 100.0, 300.0, 100.0)
                .selection_area(&made)
                .child(at(0.0, 0.0, 200.0, 24.0).child(text("wordswordswordswordswords")))
                .child(tell(at(60.0, 26.0, 24.0, 24.0), "copy")),
        )
    });
    let area = area.take().expect("made");
    assert_eq!(p.tap(70.0, 118.0), ["copy"]);
    p.finger(TouchPhase::Started, (70.0, 118.0));
    p.s.wait(Duration::from_millis(700));
    p.s.settle().expect("settled");
    p.finger(TouchPhase::Ended, (70.0, 118.0));
    assert!(p.taps.take().is_empty(), "held, it is no tap");
    assert!(p.s.read(|| area.selected().is_some()));
}

#[test]
fn a_pan_that_starts_beside_a_control_is_a_pan() {
    let scroll: Rc<Cell<Option<gui::ScrollHandle>>> = Rc::default();
    let give = Rc::clone(&scroll);
    let mut p = page(move |d, tell| {
        let made = gui::ScrollHandle::new();
        give.set(Some(made));
        d.overflow_y(Overflow::Scroll)
            .track_scroll(&made)
            .child(tell(at(100.0, 200.0, 24.0, 24.0), "icon"))
            .child(div().height(2000.0))
    });
    let scroll = scroll.take().expect("made");
    p.finger(TouchPhase::Started, (95.0, 212.0));
    p.finger(TouchPhase::Moved, (95.0, 192.0));
    p.finger(TouchPhase::Moved, (95.0, 172.0));
    p.finger(TouchPhase::Ended, (95.0, 172.0));
    assert!(p.taps.take().is_empty());
    assert!(p.s.read(|| scroll.offset().1) > 0.0);
}

/// Classes 3, 8 and 9: what the finger went down beside is not there, not
/// itself, elsewhere or disabled as it lifts; and a row it is in does not
/// get the tap in its place.
#[test]
fn a_control_that_changes_under_the_finger_is_not_pressed() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Now {
        There,
        Gone,
        Replaced,
        Moved,
        Disabled,
    }
    let now: Rc<Cell<Option<Signal<Now>>>> = Rc::default();
    let give = Rc::clone(&now);
    let taps = Taps::default();
    let told = Rc::clone(&taps);
    let mut p = page(move |d, tell| {
        let now = Signal::new(Now::There);
        give.set(Some(now));
        let told = Rc::clone(&told);
        let icon = move |key: u64, name: &'static str| {
            let told = Rc::clone(&told);
            at(100.0, 5.0, 24.0, 24.0)
                .key(key)
                .left(move || if now.get() == Now::Moved { 160.0 } else { 100.0 })
                .disabled(move || now.get() == Now::Disabled)
                .on_click(move |_| told.borrow_mut().push(name))
        };
        let second = icon.clone();
        d.child(
            tell(at(0.0, 100.0, 300.0, 34.0), "row")
                .child(gui::component::show(
                    move || matches!(now.get(), Now::There | Now::Moved | Now::Disabled),
                    move || icon(1, "first"),
                ))
                .child(gui::component::show(
                    move || now.get() == Now::Replaced,
                    move || second(2, "second"),
                )),
        )
    });
    let now = now.take().expect("made");
    for (then, want) in [
        (Now::There, &["first"][..]),
        (Now::Gone, &[]),
        (Now::Replaced, &[]),
        (Now::Moved, &[]),
        (Now::Disabled, &[]),
        (Now::There, &["first"]),
    ] {
        p.finger(TouchPhase::Started, (95.0, 117.0));
        p.s.act("change", || now.set(then));
        p.s.settle().expect("settled");
        p.finger(TouchPhase::Ended, (95.0, 117.0));
        assert_eq!(taps.take(), want, "{then:?}");
        if then != Now::There {
            assert!(p.taps.take().is_empty(), "{then:?}: the row");
        }
        p.taps.take();
        p.s.act("back", || now.set(Now::There));
        p.rest();
    }
}

/// Class 9: a layer that comes over the finger, not over the control, takes
/// the tap from it, as from what the finger is on.
#[test]
fn a_layer_that_comes_under_the_finger_ends_the_tap() {
    let open: Rc<Cell<Option<Signal<bool>>>> = Rc::default();
    let give = Rc::clone(&open);
    let mut p = page(move |d, tell| {
        let on = Signal::new(false);
        give.set(Some(on));
        d.child(tell(at(100.0, 100.0, 24.0, 24.0), "icon"))
            .child(gui::component::show(
                move || on.get(),
                || {
                    deferred(
                        Positioning::At { x: 60.0, y: 90.0 },
                        div()
                            .width(38.0)
                            .height(50.0)
                            .layer(Layer::new().modal(false).dismiss(DismissPolicy::NONE)),
                    )
                },
            ))
    });
    let open = open.take().expect("made");
    p.finger(TouchPhase::Started, (95.0, 112.0));
    p.s.act("open", || open.set(true));
    p.s.settle().expect("settled");
    p.finger(TouchPhase::Ended, (95.0, 112.0));
    assert!(p.taps.take().is_empty());
}

#[test]
fn it_looks_pressed_while_the_finger_is_beside_it() {
    let look: Rc<Cell<Option<Interaction>>> = Rc::default();
    let give = Rc::clone(&look);
    let mut p = page(move |d, tell| {
        let i = Interaction::new();
        give.set(Some(i));
        d.child(tell(at(100.0, 100.0, 24.0, 24.0), "icon").interaction(i))
    });
    let look = look.take().expect("made");
    p.finger(TouchPhase::Started, (95.0, 112.0));
    assert!(p.s.read(|| look.pressed()));
    p.finger(TouchPhase::Ended, (95.0, 112.0));
    assert_eq!(p.taps.take(), ["icon"]);
    p.s.wait(gui::gesture::PRESS_STAYS);
    p.s.settle().expect("settled");
    assert!(!p.s.read(|| look.pressed()));
}

/// Two thumbs, each beside a control of its own, press both.
#[test]
fn two_fingers_beside_two_controls_press_both() {
    let mut p = page(|d, tell| {
        d.child(tell(at(100.0, 100.0, 24.0, 24.0), "left"))
            .child(tell(at(200.0, 100.0, 24.0, 24.0), "right"))
    });
    let phases = [TouchPhase::Started, TouchPhase::Ended];
    for phase in phases {
        for (id, x) in [(1, 95.0), (2, 230.0)] {
            let finger = TouchEvent::for_test(id, PointerKind::Touch, phase, x, 112.0);
            p.s.send(Input::Touch(finger));
        }
    }
    p.s.settle().expect("settled");
    assert_eq!(p.taps.take(), ["left", "right"]);
}

/// A second finger elsewhere ends the first one's press, slid or not.
#[test]
fn a_second_finger_ends_a_press_that_slid() {
    let mut p = page(|d, tell| d.child(tell(at(100.0, 100.0, 24.0, 24.0), "icon")));
    for from in [112.0, 95.0] {
        p.finger(TouchPhase::Started, (from, 112.0));
        p.finger(TouchPhase::Moved, (80.0, 112.0));
        let other = |phase| Input::Touch(TouchEvent::for_test(2, PointerKind::Touch, phase, 300.0, 200.0));
        p.s.send(other(TouchPhase::Started));
        p.finger(TouchPhase::Ended, (80.0, 112.0));
        p.s.send(other(TouchPhase::Ended));
        assert!(p.taps.take().is_empty(), "from {from}");
        p.rest();
    }
}

/// Class 1: the taps after one whose handler panicked land as before.
#[test]
fn a_handler_that_panics_leaves_the_next_tap_right() {
    fn fails(_: &gui::ClickEvent) {
        panic!("a handler's own")
    }
    for down in [false, true] {
        let mut p = page(move |d, tell| {
            let bad = at(100.0, 100.0, 24.0, 24.0);
            let bad = if down {
                bad.on_mouse_down(fails)
            } else {
                bad.on_click(fails)
            };
            d.child(bad).child(tell(at(200.0, 100.0, 24.0, 24.0), "other"))
        });
        let finger = |phase| Input::Touch(TouchEvent::for_test(1, PointerKind::Touch, phase, 95.0, 112.0));
        p.s.send(finger(TouchPhase::Started));
        let sent = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            p.s.send(finger(TouchPhase::Ended));
            p.s.settle()
        }));
        assert!(sent.is_err(), "the panic is the app's to see");
        p.rest();
        assert_eq!(p.tap(195.0, 112.0), ["other"], "mouse down {down}");
    }
}

// The generator.

const WIDTH: u16 = 320;
const HEIGHT: u16 = 240;

/// splitmix64: the test's own seeded source.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ z.wrapping_shr(30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ z.wrapping_shr(27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ z.wrapping_shr(31)
    }

    /// A number in `0..n` (0 when `n` is 0).
    fn below(&mut self, n: u16) -> u16 {
        let r = self.next().checked_rem(u64::from(n)).unwrap_or(0);
        u16::try_from(r).unwrap_or(0)
    }

    fn chance(&mut self, in_hundred: u16) -> bool {
        self.below(100) < in_hundred
    }
}

#[derive(Clone)]
struct Bx {
    parent: Option<usize>,
    /// `[x, y, width, height]` in the window.
    rect: [u16; 4],
    click: bool,
    off: Signal<bool>,
    clips: bool,
    /// It is drawn at no opacity while this is on.
    unseen: Option<Signal<bool>>,
    /// The root of the layer, modal while this is on.
    layer: Option<Signal<bool>>,
}

#[derive(Clone)]
struct Model {
    boxes: Vec<Bx>,
    /// Paint order, bottom first: the page, then the layer.
    order: Vec<usize>,
}

/// A side: small as often as not.
fn side(rng: &mut Rng, room: u16) -> u16 {
    let most = if rng.chance(60) { room.min(40) } else { room };
    8_u16.saturating_add(rng.below(most.saturating_sub(7)))
}

fn inside(rng: &mut Rng, [px, py, pw, ph]: [u16; 4]) -> Option<[u16; 4]> {
    if pw < 9 || ph < 9 {
        return None;
    }
    let (w, h) = (side(rng, pw), side(rng, ph));
    let x = px.saturating_add(rng.below(pw.saturating_sub(w).saturating_add(1)));
    let y = py.saturating_add(rng.below(ph.saturating_sub(h).saturating_add(1)));
    Some([x, y, w, h])
}

impl Model {
    fn generate(rng: &mut Rng) -> Self {
        let plain = |parent, rect| Bx {
            parent,
            rect,
            click: false,
            off: Signal::new(false),
            clips: false,
            unseen: None,
            layer: None,
        };
        let mut boxes = vec![plain(None, [0, 0, WIDTH, HEIGHT])];
        let count = 8_u16.saturating_add(rng.below(10));
        let layer_at = rng.chance(60).then(|| 1_u16.saturating_add(rng.below(4)));
        for n in 1..=count {
            let made = u16::try_from(boxes.len()).unwrap_or(1);
            if Some(n) == layer_at {
                let mut long = |more| 60_u16.saturating_add(rng.below(more));
                let (w, h) = (long(100), long(80));
                // A layer keeps 8 off the window's edges.
                let within = |rng: &mut Rng, room: u16| 8_u16.saturating_add(rng.below(room.saturating_sub(16)));
                let (x, y) = (
                    within(rng, WIDTH.saturating_sub(w)),
                    within(rng, HEIGHT.saturating_sub(h)),
                );
                boxes.push(Bx {
                    layer: Some(Signal::new(rng.chance(30))),
                    ..plain(Some(0), [x, y, w, h])
                });
                continue;
            }
            let parent = usize::from(rng.below(made));
            let Some(rect) = boxes.get(parent).and_then(|p| inside(rng, p.rect)) else {
                continue;
            };
            // As often as not another beside it, a few pixels away.
            let [x, y, w, h] = rect;
            let beside = [x.saturating_add(w).saturating_add(rng.below(16)), y, w, h];
            let fits = boxes
                .get(parent)
                .is_some_and(|p| beside[0].saturating_add(w) <= p.rect[0].saturating_add(p.rect[2]));
            let second = (fits && rng.chance(50)).then_some(beside);
            for rect in [Some(rect), second].into_iter().flatten() {
                let click = rng.chance(60);
                boxes.push(Bx {
                    click,
                    off: Signal::new(click && rng.chance(20)),
                    // Out of one that takes clicks nothing in it reaches.
                    clips: rng.chance(if click { 10 } else { 50 }),
                    unseen: rng.chance(25).then(|| Signal::new(rng.chance(60))),
                    ..plain(Some(parent), rect)
                });
            }
        }
        let mut m = Self {
            boxes,
            order: Vec::new(),
        };
        let layer = m.boxes.iter().position(|b| b.layer.is_some());
        let mut order = Vec::new();
        m.walk(0, &mut order);
        if let Some(l) = layer {
            m.walk(l, &mut order);
        }
        m.order = order;
        m
    }

    fn walk(&self, i: usize, out: &mut Vec<usize>) {
        out.push(i);
        for (c, b) in self.boxes.iter().enumerate() {
            if b.parent == Some(i) && b.layer.is_none() {
                self.walk(c, out);
            }
        }
    }

    /// A place to tap: within 16 of a box as often as not, else anywhere.
    /// Never on an edge, nor half way between two.
    fn place(&self, rng: &mut Rng) -> (f32, f32) {
        let k = usize::from(rng.below(u16::try_from(self.boxes.len()).unwrap_or(1)));
        let near = self.boxes.get(k).filter(|_| rng.chance(50)).map(|b| b.rect);
        let [x, y, w, h] = near.unwrap_or([0, 0, WIDTH, HEIGHT]);
        let mut along = |from: u16, side: u16, all: u16| {
            let past = rng.below(side.saturating_add(32));
            let at = from.saturating_add(past).saturating_sub(16);
            f32::from(at.min(all.saturating_sub(1)))
        };
        (along(x, w, WIDTH) + 0.3, along(y, h, HEIGHT) + 0.2)
    }

    /// Box `i` and those it is in, up to its layer's root or the page.
    fn up(&self, i: usize) -> Vec<usize> {
        let mut out = vec![i];
        let mut at = i;
        while let Some(b) = self.boxes.get(at)
            && b.layer.is_none()
            && let Some(p) = b.parent
        {
            out.push(p);
            at = p;
        }
        out
    }

    fn build(&self, i: usize, clicked: &Rc<RefCell<Vec<usize>>>) -> Element {
        let Some(b) = self.boxes.get(i) else {
            return div().into_element();
        };
        let [x, y, w, h] = b.rect.map(f32::from);
        let from = b.parent.and_then(|p| self.boxes.get(p)).filter(|_| b.layer.is_none());
        let [px, py] = from.map_or([0.0; 2], |p| [f32::from(p.rect[0]), f32::from(p.rect[1])]);
        let mut n = if b.parent.is_none() || b.layer.is_some() {
            div().position(Position::Relative).width(w).height(h)
        } else {
            at(x - px, y - py, w, h)
        };
        if b.click {
            let (told, off) = (Rc::clone(clicked), b.off);
            n = n
                .on_click(move |_| told.borrow_mut().push(i))
                .disabled(move || off.get());
        }
        if b.clips {
            n = n.overflow(Overflow::Hidden);
        }
        if let Some(unseen) = b.unseen {
            n = n.opacity(move || if unseen.get() { 0.0 } else { 1.0 });
        }
        if let Some(modal) = b.layer {
            n = n.layer(move || Layer::new().modal(modal.get()).dismiss(DismissPolicy::NONE));
        }
        for (c, child) in self.boxes.iter().enumerate().filter(|(_, c)| c.parent == Some(i)) {
            let made = self.build(c, clicked);
            n = if child.layer.is_some() {
                let [x, y, ..] = child.rect.map(f32::from);
                n.child(deferred(Positioning::At { x, y }, made))
            } else {
                n.child(made)
            };
        }
        n.into_element()
    }

    fn rect(&self, i: usize) -> [f32; 4] {
        self.boxes.get(i).map_or([0.0; 4], |b| b.rect.map(f32::from))
    }

    fn inside_of(&self, i: usize, (x, y): (f32, f32)) -> bool {
        let [bx, by, w, h] = self.rect(i);
        x > bx && x < bx + w && y > by && y < by + h
    }

    /// Whether what clips box `i` lets anything of it show at `p`.
    fn open_at(&self, i: usize, p: (f32, f32)) -> bool {
        self.up(i)
            .into_iter()
            .skip(1)
            .filter(|&k| self.boxes.get(k).is_some_and(|b| b.clips))
            .all(|k| self.inside_of(k, p))
    }

    fn holds(&self, i: usize, p: (f32, f32)) -> bool {
        self.inside_of(i, p) && self.open_at(i, p)
    }

    fn top(&self, p: (f32, f32)) -> Option<usize> {
        self.order.iter().rev().copied().find(|&i| self.holds(i, p))
    }

    /// The nearest box from `i` up that a click is for, disabled or not.
    fn owner(&self, i: usize) -> Option<usize> {
        self.up(i)
            .into_iter()
            .find(|&i| self.boxes.get(i).is_some_and(|b| b.click))
    }

    fn any_up(&self, i: usize, is: impl Fn(&Bx) -> bool) -> bool {
        self.up(i).into_iter().any(|i| self.boxes.get(i).is_some_and(&is))
    }

    fn is_off(&self, i: usize) -> bool {
        self.any_up(i, |b| b.click && b.off.get_untracked())
    }

    fn is_unseen(&self, i: usize) -> bool {
        self.any_up(i, |b| b.unseen.is_some_and(|u| u.get_untracked()))
    }
}

/// A way the rule could be wrong, each made a variant of the referee that
/// must disagree with it somewhere the generator reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Break {
    None,
    /// Only what the finger is on.
    Exact,
    /// A control reaches into another it is not in.
    IntoOthers,
    /// A control reaches out of the one it is in.
    OutOfItsOwn,
    /// A row keeps the taps beside its own action.
    RowFirst,
    PastClips,
    ThroughLayers,
    ThroughCovers,
    /// The first painted, not the nearest.
    AnyOfThem,
    /// A disabled one is not there.
    PastDisabled,
    /// What does not show is there.
    Unseen,
    /// Each side grows, as small or not.
    GrowsAlways,
}

const BREAKS: [Break; 11] = [
    Break::Exact,
    Break::IntoOthers,
    Break::OutOfItsOwn,
    Break::RowFirst,
    Break::PastClips,
    Break::ThroughLayers,
    Break::ThroughCovers,
    Break::AnyOfThem,
    Break::PastDisabled,
    Break::Unseen,
    Break::GrowsAlways,
];

/// Who a tap at `p` clicks, from the model alone.
fn decide(m: &Model, p: (f32, f32), brk: Break) -> Option<usize> {
    let top = m.top(p)?;
    let root = *m.up(top).last()?;
    let modal = m
        .boxes
        .iter()
        .any(|b| b.layer.is_some_and(|modal| modal.get_untracked()));
    if modal && root == 0 {
        return None;
    }
    let owner = m.owner(top);
    let live = |i: usize| (!m.is_off(i)).then_some(i);
    let exact = owner.and_then(live);
    if brk == Break::Exact || owner.is_some_and(|o| m.is_off(o)) || (brk == Break::RowFirst && owner.is_some()) {
        return exact;
    }
    let mut best: Option<(f32, usize)> = None;
    for &c in &m.order {
        if !m.boxes.get(c).is_some_and(|b| b.click) || m.holds(c, p) {
            continue;
        }
        let its = m.up(c);
        if (brk != Break::ThroughLayers && its.last() != Some(&root))
            || (brk == Break::ThroughLayers && modal && its.last() == Some(&0))
            || (brk != Break::PastClips && !m.open_at(c, p))
            || (brk == Break::PastDisabled && m.is_off(c))
            || (brk != Break::Unseen && m.is_unseen(c))
            || (brk != Break::IntoOthers && owner.is_some_and(|o| !its.contains(&o)))
        {
            continue;
        }
        // The control it lies in, if any, is the one the finger is on.
        let around = its.get(1).and_then(|&i| m.owner(i));
        if around != owner && !matches!(brk, Break::IntoOthers | Break::OutOfItsOwn) {
            continue;
        }
        let [x, y, w, h] = m.rect(c);
        let reach = |side: f32| {
            if brk == Break::GrowsAlways {
                10.0
            } else {
                ((44.0 - side) / 2.0).max(0.0)
            }
        };
        let near = |at: f32, from: f32, side: f32| at - at.clamp(from, from + side);
        let (dx, dy) = (near(p.0, x, w), near(p.1, y, h));
        if dx.abs() > reach(w) || dy.abs() > reach(h) {
            continue;
        }
        let r = w.min(h) / 2.0;
        let middle = (p.0.clamp(x + r, x + w - r), p.1.clamp(y + r, y + h - r));
        // Shown there: it, or a control in it, which then takes the tap.
        let there = m.top(middle).and_then(|t| m.owner(t));
        let there = there.filter(|&t| m.up(t).contains(&c) && (brk == Break::Unseen || !m.is_unseen(t)));
        let Some(takes) = there.or((brk == Break::ThroughCovers).then_some(c)) else {
            continue;
        };
        let far = dx * dx + dy * dy;
        if best.is_none_or(|(b, _)| brk != Break::AnyOfThem && far <= b) {
            best = Some((far, takes));
        }
    }
    match best {
        Some((_, c)) => live(c),
        None => exact,
    }
}

#[test]
fn seeded_taps_click_what_a_scan_of_every_box_says() {
    let runs = [0..10_u64, 10..20, 20..30, 30..40].map(|seeds| std::thread::spawn(|| seeded(seeds)));
    let mut caught = [0_u32; BREAKS.len()];
    let mut aimed = 0_u32;
    for run in runs {
        let (a, c) = run.join().expect("every tap as the scan says");
        aimed = aimed.saturating_add(a);
        for (all, n) in caught.iter_mut().zip(c) {
            *all = all.saturating_add(n);
        }
    }
    println!("{aimed} taps for a control beside them; told apart: {caught:?}");
    assert!(aimed > 100, "{aimed} taps reached a control beside them");
    for (brk, n) in BREAKS.iter().zip(caught) {
        assert!(n > 0, "{brk:?}: no tap tells it from the rule");
    }
}

/// The taps of `seeds`: how many a control beside them took, and how many
/// tell each of [`BREAKS`] from the rule.
fn seeded(seeds: std::ops::Range<u64>) -> (u32, [u32; BREAKS.len()]) {
    let mut caught = [0_u32; BREAKS.len()];
    let mut aimed = 0_u32;
    for seed in seeds {
        let mut rng = Rng(seed.wrapping_mul(6007).wrapping_add(29));
        let model = Model::generate(&mut rng);
        let clicked = Rc::new(RefCell::new(Vec::new()));
        let (m, c) = (model.clone(), Rc::clone(&clicked));
        let mut s =
            Scenario::measuring(move || m.build(0, &c), u32::from(WIDTH), u32::from(HEIGHT), 1.0).expect("scenario");
        s.settle().expect("first frame");
        for step in 0..4 {
            for _ in 0..16 {
                let p = model.place(&mut rng);
                let want = decide(&model, p, Break::None);
                for phase in [TouchPhase::Started, TouchPhase::Ended] {
                    let finger = TouchEvent::for_test(1, PointerKind::Touch, phase, p.0, p.1);
                    s.send(Input::Touch(finger));
                }
                s.settle().expect("settled");
                assert_eq!(
                    clicked.take().first().copied(),
                    want,
                    "seed {seed} step {step}: a tap at {p:?} on {:?}",
                    model.top(p)
                );
                s.wait(Duration::from_millis(400));
                aimed = aimed.saturating_add(u32::from(want != decide(&model, p, Break::Exact)));
                for (brk, n) in BREAKS.iter().zip(&mut caught) {
                    *n = n.saturating_add(u32::from(decide(&model, p, *brk) != want));
                }
            }
            // One edit: a control goes off or on, a box shows or fades, or
            // the layer turns modal.
            let k = usize::from(rng.below(u16::try_from(model.boxes.len()).unwrap_or(1)));
            let flag = model.boxes.get(k).and_then(|b| {
                let off = b.click.then_some(b.off);
                b.unseen.filter(|_| rng.chance(50)).or(off)
            });
            if let Some(flag) = flag.or_else(|| model.boxes.iter().find_map(|b| b.layer)) {
                flag.set(!flag.get_untracked());
            }
            s.settle().expect("frame after an edit");
        }
    }
    (aimed, caught)
}
