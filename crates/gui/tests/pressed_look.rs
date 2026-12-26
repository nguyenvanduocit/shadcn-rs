//! How a finger's press shows (D534): [`Interaction::pressed`] and
//! [`Interaction::hovered`] of what it presses hold at once, or, in
//! something that scrolls, once it has rested for 100 ms or lifted; a tap's
//! hold for 130 ms at the least, and a pan or a long press ends them.
//!
//! - The seeded generator puts one or two fingers on boxes in and out of a
//!   list, moves, rests, lifts and cancels them at random times, and turns
//!   boxes off. Its referee works out what shows from the times alone; each
//!   broken variant of the rule is shown to disagree with it.
//! - Class 1: a click that panics while the press shows. Class 3, 8: the
//!   control goes, or is turned off, while it shows. Class 7: a control in a
//!   control.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gui::prelude::*;
use gui::window::Input;
use gui::{Div, DragPhase, Element, Interaction, PointerKind, Scenario, Signal, TouchEvent, TouchPhase, div};

fn at(x: f32, y: f32, w: f32, h: f32) -> Div {
    div().position(Position::Absolute).left(x).top(y).width(w).height(h)
}

/// A finger of `id` at `(x, y)`.
fn touch(id: u64, phase: TouchPhase, (x, y): (f32, f32)) -> Input {
    Input::Touch(TouchEvent::for_test(id, PointerKind::Touch, phase, x, y))
}

/// A page of 400×300: a button on the page, a list below it whose first row
/// holds an action, a slider, and what they are told.
struct Page {
    s: Scenario,
    /// On the page, at `(20, 20)`, 100 by 40.
    still: Interaction,
    /// The row of the list, at `(20, 100)`, 200 by 40.
    row: Interaction,
    /// Its action, at `(170, 105)`, 30 by 30.
    action: Interaction,
    /// Plain content of the row, left of the action, at `(140, 105)`, 30 by
    /// 30.
    word: Interaction,
    /// What is dragged, at `(300, 20)`, 60 by 60.
    slider: Interaction,
    /// The page around them all.
    page: Interaction,
    clicks: Rc<RefCell<Vec<&'static str>>>,
    hovers: Rc<Cell<u32>>,
    off: Signal<bool>,
    there: Signal<bool>,
}

fn page() -> Page {
    let [still, row, action, word, slider, page] = [(); 6].map(|()| Interaction::new());
    let clicks: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let hovers: Rc<Cell<u32>> = Rc::default();
    let given: Rc<Cell<Option<[Signal<bool>; 2]>>> = Rc::default();
    let (told, over, give) = (Rc::clone(&clicks), Rc::clone(&hovers), Rc::clone(&given));
    let view = move || -> Element {
        let (told, over, give) = (Rc::clone(&told), Rc::clone(&over), Rc::clone(&give));
        gui::component::once::component(move || {
            let (off, there) = (Signal::new(false), Signal::new(true));
            give.set(Some([off, there]));
            let tell = |name: &'static str| {
                let told = Rc::clone(&told);
                move |_: &gui::ClickEvent| told.borrow_mut().push(name)
            };
            let on_still = tell("still");
            let still = gui::component::show(
                move || there.get(),
                move || {
                    let over = Rc::clone(&over);
                    at(20.0, 20.0, 100.0, 40.0)
                        .interaction(still)
                        .disabled(move || off.get())
                        .on_hover(move |_| over.set(over.get().saturating_add(1)))
                        .on_click(on_still.clone())
                        .into_element()
                },
            );
            let action = at(150.0, 5.0, 30.0, 30.0).interaction(action).on_click(tell("action"));
            let row = div()
                .position(Position::Relative)
                .width(200.0)
                .height(40.0)
                .interaction(row)
                .on_click(tell("row"))
                .child(at(120.0, 5.0, 30.0, 30.0).interaction(word))
                .child(action);
            let list = at(20.0, 100.0, 200.0, 100.0)
                .overflow_y(Overflow::Scroll)
                .child(row)
                .child(div().width(200.0).height(400.0));
            let told = Rc::clone(&told);
            let slider = at(300.0, 20.0, 60.0, 60.0)
                .interaction(slider)
                .role(gui::Role::Slider)
                .on_drag(move |e| {
                    if e.phase == DragPhase::End {
                        told.borrow_mut().push("slid");
                    }
                });
            div()
                .position(Position::Relative)
                .width(400.0)
                .height(300.0)
                .interaction(page)
                .child(still)
                .child(list)
                .child(slider)
        })
        .into_element()
    };
    let mut s = Scenario::measuring(view, 400, 300, 1.0).expect("a scenario");
    s.check_cold(true);
    s.settle().expect("a first frame");
    let [off, there] = given.take().expect("made");
    Page {
        s,
        still,
        row,
        action,
        word,
        slider,
        page,
        clicks,
        hovers,
        off,
        there,
    }
}

const ON_STILL: (f32, f32) = (60.0, 40.0);
const ON_ROW: (f32, f32) = (60.0, 120.0);

impl Page {
    fn finger(&mut self, phase: TouchPhase, at: (f32, f32)) {
        self.s.send(touch(1, phase, at));
        self.s.settle().expect("settled");
    }

    fn wait(&mut self, ms: u64) {
        self.s.wait(Duration::from_millis(ms));
        self.s.settle().expect("settled");
    }

    /// Whether `i` looks pressed: both flags, which go together for a
    /// finger.
    fn shows(&mut self, i: Interaction) -> bool {
        let (hovered, pressed) = self.s.read(move || (i.hovered(), i.pressed()));
        assert_eq!(hovered, pressed, "one look");
        pressed
    }
}

#[test]
fn a_press_shows_at_once_where_nothing_scrolls() {
    let mut p = page();
    let still = p.still;
    p.finger(TouchPhase::Started, ON_STILL);
    assert!(p.shows(still));
    p.wait(300);
    assert!(p.shows(still), "for as long as it is held");
    p.finger(TouchPhase::Ended, ON_STILL);
    assert!(!p.shows(still), "and not after");
    assert_eq!(p.clicks.take(), ["still"]);
}

#[test]
fn in_a_list_it_shows_once_it_has_rested() {
    let mut p = page();
    let row = p.row;
    p.finger(TouchPhase::Started, ON_ROW);
    assert!(!p.shows(row));
    p.wait(90);
    assert!(!p.shows(row), "after 90 ms");
    p.wait(20);
    assert!(p.shows(row), "after 110 ms");
    p.finger(TouchPhase::Ended, ON_ROW);
    assert!(p.shows(row), "shown for 10 ms so far");
    p.wait(110);
    assert!(p.shows(row), "120 ms");
    p.wait(20);
    assert!(!p.shows(row), "140 ms");
}

/// The click of a quick tap is told as it lifts, and its press shows then.
#[test]
fn a_quick_tap_shows_too_and_clicks_no_later() {
    let mut p = page();
    for (on, i, name) in [(ON_ROW, p.row, "row"), (ON_STILL, p.still, "still")] {
        p.finger(TouchPhase::Started, on);
        p.finger(TouchPhase::Ended, on);
        assert_eq!(p.clicks.take(), [name], "as it lifts");
        assert!(p.shows(i), "{name}");
        p.wait(120);
        assert!(p.shows(i), "{name} after 120 ms");
        p.wait(20);
        assert!(!p.shows(i), "{name} after 140 ms");
        p.wait(600);
    }
}

#[test]
fn a_pan_shows_nothing_and_ends_what_shows() {
    let mut p = page();
    let row = p.row;
    p.finger(TouchPhase::Started, ON_ROW);
    p.finger(TouchPhase::Moved, (60.0, 100.0));
    p.wait(200);
    assert!(!p.shows(row), "it scrolls");
    p.finger(TouchPhase::Ended, (60.0, 100.0));
    assert!(!p.shows(row), "a pan's lift shows nothing");
    p.wait(1000);

    p.finger(TouchPhase::Started, ON_ROW);
    p.wait(110);
    assert!(p.shows(row));
    p.finger(TouchPhase::Moved, (60.0, 100.0));
    assert!(!p.shows(row), "at once, 130 ms or not");
    p.finger(TouchPhase::Ended, (60.0, 100.0));
    assert!(!p.shows(row));
    assert!(p.clicks.take().is_empty());
}

#[test]
fn a_cancel_ends_it_at_once() {
    let mut p = page();
    let still = p.still;
    p.finger(TouchPhase::Started, ON_STILL);
    assert!(p.shows(still));
    p.finger(TouchPhase::Cancelled, ON_STILL);
    assert!(!p.shows(still));
    p.wait(50);
    assert!(!p.shows(still));
}

/// Slid along a row the way nothing scrolls, it is a press and shows.
#[test]
fn a_finger_that_slides_where_nothing_scrolls_shows() {
    let mut p = page();
    let row = p.row;
    p.finger(TouchPhase::Started, ON_ROW);
    p.finger(TouchPhase::Moved, (80.0, 121.0));
    assert!(p.shows(row), "it is no scroll");
}

/// A slider shows for as long as it is dragged.
#[test]
fn what_is_dragged_by_itself_shows_until_it_is_let_go() {
    let mut p = page();
    let slider = p.slider;
    p.finger(TouchPhase::Started, (330.0, 50.0));
    assert!(p.shows(slider));
    p.finger(TouchPhase::Moved, (350.0, 50.0));
    p.finger(TouchPhase::Moved, (380.0, 50.0));
    assert!(p.shows(slider), "dragged, and out of it");
    p.finger(TouchPhase::Ended, (380.0, 50.0));
    assert!(!p.shows(slider));
    assert_eq!(p.clicks.take(), ["slid"]);
}

/// What only a real pointer does stays its own: a finger runs no
/// `on_hover`, and `pointed` is off under it.
#[test]
fn a_finger_is_no_pointer() {
    let mut p = page();
    let still = p.still;
    p.finger(TouchPhase::Started, ON_STILL);
    assert!(p.shows(still));
    assert!(!p.s.read(move || still.pointed()));
    p.finger(TouchPhase::Ended, ON_STILL);
    p.wait(200);
    assert_eq!(p.hovers.get(), 0);

    p.s.hover(ON_STILL.0, ON_STILL.1);
    p.s.settle().expect("settled");
    assert!(p.s.read(move || still.pointed() && still.hovered() && !still.pressed()));
    assert_eq!(p.hovers.get(), 1);
}

/// A finger on plain content lights nothing up around it.
#[test]
fn a_finger_on_no_control_shows_nothing() {
    let mut p = page();
    let page = p.page;
    p.finger(TouchPhase::Started, (300.0, 250.0));
    assert!(!p.s.read(move || page.hovered()));
    p.finger(TouchPhase::Ended, (300.0, 250.0));
    p.wait(20);
    assert!(!p.s.read(move || page.hovered()));
}

/// The press that is beside an action lights that action, not the word the
/// finger is on nor the row around both. The row holds what is pressed, as
/// `:active` has it, so it is `pressed` though not lit.
#[test]
fn only_the_control_beside_the_finger_lights_up() {
    let mut p = page();
    let (action, word, row, page) = (p.action, p.word, p.row, p.page);
    let lit = |p: &mut Page| {
        p.s.read(move || [action, word, row, page].map(|i| (i.hovered(), i.pressed())))
    };
    let only_action = [(true, true), (false, false), (false, true), (false, true)];
    p.finger(TouchPhase::Started, (166.0, 120.0));
    assert_eq!(lit(&mut p), [(false, false); 4], "it may scroll yet");
    p.wait(110);
    assert_eq!(lit(&mut p), only_action, "held");
    p.finger(TouchPhase::Ended, (166.0, 120.0));
    assert_eq!(lit(&mut p), only_action, "and after its tap");
    p.wait(130);
    assert_eq!(lit(&mut p), [(false, false); 4]);
    p.wait(600);

    // On the word away from the action, the press is the row's: what is lit
    // is the row and the word in it, not the action.
    p.finger(TouchPhase::Started, (142.0, 120.0));
    p.wait(110);
    assert_eq!(lit(&mut p), [(false, false), (true, true), (true, true), (false, true)]);
    p.finger(TouchPhase::Cancelled, (142.0, 120.0));
    assert_eq!(lit(&mut p), [(false, false); 4]);
}

/// The tap that is beside an action shows on the action (D533).
#[test]
fn the_control_beside_the_finger_shows() {
    let mut p = page();
    let action = p.action;
    p.finger(TouchPhase::Started, (166.0, 120.0));
    p.wait(110);
    assert!(p.shows(action));
    p.finger(TouchPhase::Ended, (166.0, 120.0));
    assert_eq!(p.clicks.take(), ["action"]);
    assert!(p.shows(action), "still, shown for 10 ms");
    p.wait(130);
    assert!(!p.shows(action));
}

/// Class 3 and 8: gone or turned off while it shows, it shows no more, and
/// what is made in its place starts at rest.
#[test]
fn a_control_that_goes_while_it_shows_leaves_nothing() {
    let mut p = page();
    let (still, off, there) = (p.still, p.off, p.there);
    p.finger(TouchPhase::Started, ON_STILL);
    p.finger(TouchPhase::Ended, ON_STILL);
    assert!(p.shows(still));
    p.s.act("off", || off.set(true));
    p.s.settle().expect("settled");
    assert!(!p.shows(still), "disabled");
    p.s.act("on", || off.set(false));
    p.s.settle().expect("settled");
    assert!(!p.shows(still), "on again, its tap is over");
    p.wait(600);

    p.finger(TouchPhase::Started, ON_STILL);
    p.finger(TouchPhase::Ended, ON_STILL);
    assert!(p.shows(still));
    p.s.act("gone", || there.set(false));
    p.s.settle().expect("settled");
    p.s.act("made again", || there.set(true));
    p.s.settle().expect("settled");
    assert!(!p.shows(still), "another node");
}

/// Two taps in a row each show; the first's end does not end the second's.
#[test]
fn a_second_tap_shows_for_its_own_time() {
    let mut p = page();
    let still = p.still;
    p.finger(TouchPhase::Started, ON_STILL);
    p.finger(TouchPhase::Ended, ON_STILL);
    p.wait(100);
    p.finger(TouchPhase::Started, ON_STILL);
    p.wait(50);
    assert!(p.shows(still), "the first would have ended");
    p.finger(TouchPhase::Ended, ON_STILL);
    p.wait(70);
    assert!(p.shows(still), "120 ms of its own");
    p.wait(20);
    assert!(!p.shows(still));
}

/// Class 1: a click that panics leaves the look to end as any does.
#[test]
fn a_click_that_panics_leaves_no_press_behind() {
    let look = Interaction::new();
    let view = move || {
        let button = at(20.0, 20.0, 60.0, 40.0).interaction(look);
        div()
            .width(200.0)
            .height(100.0)
            .child(button.on_click(|_| panic!("a click's own")))
            .into_element()
    };
    let mut s = Scenario::measuring(view, 200, 100, 1.0).expect("a scenario");
    s.settle().expect("a first frame");
    s.send(touch(1, TouchPhase::Started, (40.0, 40.0)));
    let sent = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        s.send(touch(1, TouchPhase::Ended, (40.0, 40.0)));
        s.settle()
    }));
    assert!(sent.is_err(), "the panic is the app's to see");
    s.wait(Duration::from_millis(200));
    s.settle().expect("settled");
    assert!(!s.read(move || look.pressed() || look.hovered()));
}

/// The look of a press may move what is pressed: a button that goes down by
/// a pixel is clicked at its edge too, by a mouse and by a finger. One that
/// went somewhere else is not.
#[test]
fn what_its_own_look_moves_is_clicked_at_its_edge() {
    let clicks: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let (look, away) = (Interaction::new(), Signal::new(1.0_f32));
    let told = Rc::clone(&clicks);
    let view = move || {
        let tell = |name: &'static str| {
            let told = Rc::clone(&told);
            move |_: &gui::ClickEvent| told.borrow_mut().push(name)
        };
        let button = at(100.0, 100.0, 100.0, 40.0)
            .interaction(look)
            .translate_y(move || Calc::px(if look.pressed() { away.get() } else { 0.0 }))
            .on_click(tell("button"));
        div()
            .position(Position::Relative)
            .width(400.0)
            .height(300.0)
            .on_click(tell("page"))
            .child(button)
            .into_element()
    };
    let mut s = Scenario::measuring(view, 400, 300, 1.0).expect("a scenario");
    s.settle().expect("a first frame");
    let on = (150.0, 100.5);
    let mouse = [
        Input::MouseDown { x: on.0, y: on.1 },
        Input::MouseUp { x: on.0, y: on.1 },
    ];
    let finger = [touch(1, TouchPhase::Started, on), touch(1, TouchPhase::Ended, on)];
    let mut click = |by: [Input; 2]| {
        s.hover(on.0, on.1);
        for input in by {
            s.send(input);
            s.settle().expect("settled");
            s.wait(Duration::from_millis(200));
            s.settle().expect("settled");
        }
        s.wait(Duration::from_millis(600));
        clicks.take()
    };
    assert_eq!(click(mouse.clone()), ["button"], "a mouse");
    assert_eq!(click(finger.clone()), ["button"], "a finger");
    away.set(60.0);
    assert_eq!(click(mouse), ["page"], "gone from under the mouse");
    assert_eq!(click(finger), ["page"], "gone from under the finger");
}

/// Class 3: a tap that is refused, its control having gone out of reach
/// while the finger was down, leaves nothing lit.
#[test]
fn a_tap_that_does_nothing_shows_nothing_after() {
    let (look, clicks, left) = (Interaction::new(), Rc::new(Cell::new(0_u32)), Signal::new(100.0_f32));
    let told = Rc::clone(&clicks);
    let view = move || {
        let told = Rc::clone(&told);
        let action = at(0.0, 100.0, 24.0, 24.0)
            .left(move || left.get())
            .interaction(look)
            .on_click(move |_| told.set(told.get().saturating_add(1)));
        let page = div().position(Position::Relative).width(300.0).height(600.0);
        div()
            .width(300.0)
            .height(200.0)
            .overflow_y(Overflow::Scroll)
            .child(page.child(action))
            .into_element()
    };
    // Beside it, and on it.
    for x in [95.0, 110.0] {
        let mut s = Scenario::measuring(view.clone(), 300, 200, 1.0).expect("a scenario");
        s.act("back", || left.set(100.0));
        s.settle().expect("a first frame");
        s.send(touch(1, TouchPhase::Started, (x, 112.0)));
        s.settle().expect("settled");
        s.act("away", || left.set(200.0));
        s.settle().expect("settled");
        s.send(touch(1, TouchPhase::Ended, (x, 112.0)));
        s.settle().expect("settled");
        assert!(!s.read(move || look.pressed() || look.hovered()), "from {x}");
        assert_eq!(clicks.get(), 0);
    }
}

/// A page that takes a drag from its edge takes the press from the slider
/// that is there.
#[test]
fn a_drag_of_what_is_around_a_slider_ends_its_press() {
    let look = Interaction::new();
    let view = move || {
        let thumb = at(0.0, 40.0, 20.0, 20.0).interaction(look).role(gui::Role::Slider);
        let slider = div().width(200.0).height(100.0).on_drag(|_| {}).child(thumb);
        div()
            .position(Position::Relative)
            .width(300.0)
            .height(200.0)
            .edge_drag(gui::Side::Left)
            .on_drag(|_| {})
            .child(slider)
            .into_element()
    };
    let mut s = Scenario::measuring(view, 300, 200, 1.0).expect("a scenario");
    s.settle().expect("a first frame");
    s.send(touch(1, TouchPhase::Started, (10.0, 50.0)));
    s.settle().expect("settled");
    assert!(s.read(move || look.pressed() && look.hovered()));
    s.send(touch(1, TouchPhase::Moved, (40.0, 50.0)));
    s.settle().expect("settled");
    assert!(!s.read(move || look.pressed() || look.hovered()), "the page is dragged");
}

/// A frame that comes late shows the press late: it still shows for its
/// least time from then.
#[test]
fn a_press_shown_late_shows_no_shorter() {
    let mut p = page();
    let row = p.row;
    p.finger(TouchPhase::Started, ON_ROW);
    p.wait(180);
    assert!(p.shows(row));
    p.wait(10);
    p.finger(TouchPhase::Ended, ON_ROW);
    p.wait(110);
    assert!(p.shows(row), "120 ms since it was seen");
    p.wait(20);
    assert!(!p.shows(row));
}

// The generator.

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
}

/// The boxes: two on the page, one in a list that scrolls, one in a list
/// whose content fits. Each is 80 by 80, at `(10 + 100 k, 10)`.
const BOXES: usize = 4;
const SCROLLS: usize = 2;
const FITS: usize = 3;

fn middle_of(k: usize) -> (f32, f32) {
    let k = u16::try_from(k).unwrap_or(0);
    (50.0 + 100.0 * f32::from(k), 50.0)
}

/// What a finger does, as the test knows it.
#[derive(Clone, Copy, Debug)]
struct Finger {
    on: usize,
    down: u64,
    /// When it slid where nothing scrolls.
    slid: Option<u64>,
    /// The first frame that showed it.
    seen: Option<u64>,
    panned: bool,
    /// Another finger is down with it, on the same box, or one of the two on
    /// a box that is off: neither is a tap.
    shared: bool,
}

/// A way the rule could be wrong, each a variant of the referee.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Break {
    None,
    /// In a list too it shows as the finger goes down.
    AtOnce,
    /// It waits wherever it is.
    WaitsAlways,
    /// A list whose content fits makes it wait.
    WaitsInAnyList,
    /// It goes as the finger lifts.
    NoLeast,
    /// It holds its least time from the lift, not from when it showed.
    LeastFromLift,
    /// It holds it from when it was due, not from the frame that showed it.
    LeastFromDue,
    /// A pan leaves it.
    PanShows,
    /// A second finger elsewhere ends the first's.
    OneFinger,
    /// One turned off still shows.
    Disabled,
    /// A tap's look comes back with a box that was turned off and on.
    ComesBack,
}

const BREAKS: [Break; 10] = [
    Break::AtOnce,
    Break::WaitsAlways,
    Break::WaitsInAnyList,
    Break::NoLeast,
    Break::LeastFromLift,
    Break::LeastFromDue,
    Break::PanShows,
    Break::OneFinger,
    Break::Disabled,
    Break::ComesBack,
];

/// What shows by one version of the rule, from the times alone.
struct Model {
    brk: Break,
    fingers: [Option<Finger>; 2],
    /// Until when each box shows a press that was let go.
    held: [u64; BOXES],
    off: [bool; BOXES],
}

impl Model {
    fn new(brk: Break) -> Self {
        Self {
            brk,
            fingers: [None; 2],
            held: [0; BOXES],
            off: [false; BOXES],
        }
    }

    /// When `f` shows, if it does.
    fn from(&self, f: Finger) -> u64 {
        let waits = match self.brk {
            Break::AtOnce => false,
            Break::WaitsAlways => true,
            Break::WaitsInAnyList => f.on == SCROLLS || f.on == FITS,
            _ => f.on == SCROLLS,
        };
        let from = f.down.saturating_add(if waits { 100 } else { 0 });
        f.slid.map_or(from, |s| s.min(from))
    }

    fn down(&mut self, k: usize, on: usize, now: u64) {
        let mut shared = false;
        let off = self.off;
        let is_off = |k: usize| off.get(k).copied().unwrap_or(false);
        for f in self.fingers.iter_mut().flatten() {
            if f.on == on || is_off(f.on) || is_off(on) {
                (f.shared, shared) = (true, true);
            }
        }
        if let Some(f) = self.fingers.get_mut(k) {
            *f = Some(Finger {
                on,
                down: now,
                slid: None,
                seen: None,
                panned: false,
                shared,
            });
        }
    }

    /// Finger `k` slides on its box: one that is off is pressed no more.
    fn slide(&mut self, k: usize, now: u64) {
        let off = self.off;
        if let Some(f) = self.fingers.get_mut(k).and_then(Option::as_mut) {
            if off.get(f.on).copied().unwrap_or(false) {
                f.panned = true;
            } else {
                f.slid = Some(now);
            }
        }
    }

    fn lift(&mut self, k: usize, now: u64) {
        let Some(f) = self.fingers.get_mut(k).and_then(Option::take) else {
            return;
        };
        let off = self.off.get(f.on).copied().unwrap_or(false);
        let kept_off = matches!(self.brk, Break::Disabled | Break::ComesBack);
        if f.panned || f.shared || off && !(kept_off && f.slid.is_none()) || self.brk == Break::NoLeast {
            return;
        }
        let from = match self.brk {
            Break::LeastFromLift => now,
            Break::LeastFromDue => self.from(f).min(now),
            _ => f.seen.unwrap_or(now),
        };
        if let Some(h) = self.held.get_mut(f.on) {
            *h = (*h).max(from.saturating_add(130));
        }
    }

    /// Box `k` is turned off or on: a tap's look goes with the first.
    fn turn(&mut self, k: usize, off: bool) {
        if let Some(o) = self.off.get_mut(k) {
            *o = off;
        }
        if off
            && !matches!(self.brk, Break::Disabled | Break::ComesBack)
            && let Some(h) = self.held.get_mut(k)
        {
            *h = 0;
        }
    }

    /// A frame at `now` shows the presses that are due.
    fn frame(&mut self, now: u64) {
        for k in 0..self.fingers.len() {
            let due = |f: &Finger| f.seen.is_none() && self.from(*f) <= now;
            let due = self.fingers.get(k).copied().flatten().filter(due);
            if let (Some(_), Some(Some(f))) = (due, self.fingers.get_mut(k)) {
                f.seen = Some(now);
            }
        }
    }

    fn shows(&self, k: usize, now: u64) -> bool {
        let last = self.fingers.iter().flatten().map(|f| f.down).max();
        let pressed = self.fingers.iter().flatten().any(|&f| {
            f.on == k
                && (!f.panned || self.brk == Break::PanShows)
                && (self.brk != Break::OneFinger || Some(f.down) == last)
                && self.from(f) <= now
        });
        let off = self.off.get(k).copied().unwrap_or(false) && self.brk != Break::Disabled;
        !off && (pressed || self.held.get(k).is_some_and(|&h| now < h))
    }
}

fn boxes(looks: [Interaction; BOXES], off: [Signal<bool>; BOXES]) -> Element {
    let mut page = div().position(Position::Relative).width(420.0).height(100.0);
    for (k, (look, off)) in looks.into_iter().zip(off).enumerate() {
        let (x, _) = middle_of(k);
        let button = |h: f32| {
            div()
                .width(80.0)
                .height(h)
                .interaction(look)
                .disabled(move || off.get())
                .on_click(|_| {})
        };
        let place = at(x - 40.0, 10.0, 80.0, 80.0);
        page = page.child(match k {
            SCROLLS => place.overflow_y(Overflow::Scroll).child(button(400.0)),
            FITS => place.overflow_y(Overflow::Scroll).child(button(80.0)),
            _ => place.child(button(80.0)),
        });
    }
    page.into_element()
}

#[test]
fn seeded_presses_show_what_their_times_say() {
    let runs = [0..15_u64, 15..30, 30..45, 45..60].map(|seeds| std::thread::spawn(|| seeded(seeds)));
    let mut caught = [0_u32; BREAKS.len()];
    for run in runs {
        let told = run.join().expect("every press as its times say");
        for (all, n) in caught.iter_mut().zip(told) {
            *all = all.saturating_add(n);
        }
    }
    println!("told apart: {caught:?}");
    for (brk, n) in BREAKS.iter().zip(caught) {
        assert!(n > 0, "{brk:?}: no moment tells it from the rule");
    }
}

/// How many moments of `seeds` tell each of [`BREAKS`] from the rule.
fn seeded(seeds: std::ops::Range<u64>) -> [u32; BREAKS.len()] {
    let mut caught = [0_u32; BREAKS.len()];
    for seed in seeds {
        let mut rng = Rng(seed.wrapping_mul(7919).wrapping_add(3));
        let looks = [(); BOXES].map(|()| Interaction::new());
        let off = [(); BOXES].map(|()| Signal::new(false));
        let mut s = Scenario::measuring(move || boxes(looks, off), 420, 100, 1.0).expect("a scenario");
        s.settle().expect("a first frame");
        // The rule, and each way it could be wrong.
        let mut models = vec![Model::new(Break::None)];
        models.extend(BREAKS.map(Model::new));
        let mut now = 0_u64;
        let mut scrolled = false;
        for step in 0..40 {
            let k = usize::from(rng.below(2));
            let id = u64::try_from(k).unwrap_or(0).saturating_add(1);
            let down = models.first().and_then(|m| m.fingers.get(k).copied().flatten());
            // Times are multiples of 7, so none falls on a limit.
            match (rng.below(6), down) {
                (0 | 1, None) => {
                    let on = usize::from(rng.below(4));
                    s.send(touch(id, TouchPhase::Started, middle_of(on)));
                    models.iter_mut().for_each(|m| m.down(k, on, now));
                }
                (0, Some(f)) if !f.panned => {
                    let (x, y) = middle_of(f.on);
                    let x = if f.slid.is_some() { x + 20.0 } else { x };
                    s.send(touch(id, TouchPhase::Ended, (x, y)));
                    models.iter_mut().for_each(|m| m.lift(k, now));
                }
                (1, Some(f)) if f.slid.is_none() && !f.panned && !f.shared => {
                    let (x, y) = middle_of(f.on);
                    s.send(touch(id, TouchPhase::Moved, (x + 20.0, y)));
                    models.iter_mut().for_each(|m| m.slide(k, now));
                }
                (2, Some(f)) if f.on == SCROLLS && f.slid.is_none() && !f.panned => {
                    let (x, y) = middle_of(f.on);
                    let to = if scrolled { y + 30.0 } else { y - 30.0 };
                    s.send(touch(id, TouchPhase::Moved, (x, to)));
                    scrolled = !scrolled;
                    for f in models.iter_mut().filter_map(|m| m.fingers.get_mut(k)?.as_mut()) {
                        f.panned = true;
                    }
                }
                (3, Some(f)) => {
                    s.send(touch(id, TouchPhase::Cancelled, middle_of(f.on)));
                    for f in models.iter_mut().filter_map(|m| m.fingers.get_mut(k)) {
                        *f = None;
                    }
                }
                (4, _) => {
                    let b = usize::from(rng.below(4));
                    if let Some(flag) = off.get(b) {
                        let on = !flag.get_untracked();
                        s.act("off", || flag.set(on));
                        models.iter_mut().for_each(|m| m.turn(b, on));
                    }
                }
                _ => {
                    let ms = u64::from(rng.below(20)).saturating_add(1).saturating_mul(7);
                    now = now.saturating_add(ms);
                    s.wait(Duration::from_millis(ms));
                }
            }
            s.settle().expect("settled");
            models.iter_mut().for_each(|m| m.frame(now));
            let Some((rule, wrong)) = models.split_first() else {
                break;
            };
            for (b, &look) in looks.iter().enumerate() {
                let want = rule.shows(b, now);
                let got = s.read(move || (look.pressed(), look.hovered()));
                assert_eq!(
                    got,
                    (want, want),
                    "seed {seed} step {step} at {now} ms: box {b}, fingers {:?}, held {:?}, off {:?}",
                    rule.fingers,
                    rule.held,
                    rule.off
                );
                for (m, n) in wrong.iter().zip(&mut caught) {
                    *n = n.saturating_add(u32::from(m.shows(b, now) != want));
                }
            }
        }
    }
    caught
}
