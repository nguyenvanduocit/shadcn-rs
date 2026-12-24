//! A finger moves the ends of what it selected by their handles (ADR-0059), in
//! an area and in an input alike.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gui::prelude::*;
use gui::window::Input;
use gui::{
    Color, PointerKind, Scenario, ScrollHandle, SelectionArea, Signal, TextField, TouchEvent, TouchPhase, div, text,
    text_input, text_menu,
};

const ONE: &str = "alpha beta gamma";
/// On "beta".
const BETA: (f32, f32) = (50.0, 30.0);
/// How far a page's text starts from its top.
const TOP: f32 = 20.0;

/// Where a page's text is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum In {
    Area,
    Field,
}

const BOTH: [In; 2] = [In::Area, In::Field];

#[derive(Clone, Copy)]
struct Made {
    area: SelectionArea,
    field: TextField,
    scroll: ScrollHandle,
    /// Words after the first text's own, and whether a modal box is open.
    more: Signal<&'static str>,
    modal: Signal<bool>,
}

struct Page {
    s: Scenario,
    made: Made,
    within: In,
}

/// A page 300×200 over `first`, [`TOP`] below its top, and thirty lines after
/// it: each a text of an area that scrolls, or all in one input that does.
fn page(within: In, first: &'static str) -> Page {
    let got: Rc<Cell<Option<Made>>> = Rc::default();
    let give = Rc::clone(&got);
    let line = |n: usize| format!("line {n}");
    let view = move || {
        let give = Rc::clone(&give);
        gui::component::once::component(move || {
            let lines: Vec<String> = (0..30).map(line).collect();
            let made = Made {
                area: SelectionArea::new(),
                field: TextField::new(format!("{first}\n{}", lines.join("\n"))),
                scroll: ScrollHandle::new(),
                more: Signal::new(""),
                modal: Signal::new(false),
            };
            give.set(Some(made));
            let content = match within {
                In::Area => div()
                    .padding_top(TOP)
                    .selection_area(&made.area)
                    .child(gui::text_bound(move || format!("{first}{}", made.more.get())))
                    .children(lines.into_iter().map(|line| text(line).into_element())),
                In::Field => div()
                    .padding_top(TOP)
                    .child(text_input(&made.field).multiline().width(300.0).height(120.0)),
            };
            div()
                .width(300.0)
                .height(200.0)
                .background(Color::WHITE)
                .text_color(Color::BLACK)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&made.scroll)
                .text_size(14.0)
                .line_height(20.0)
                .child(content)
                .child(gui::component::dynamic_view(
                    move || made.modal.get(),
                    |open| match open {
                        true => gui::deferred(
                            gui::Positioning::At { x: 0.0, y: 0.0 },
                            div()
                                .layer(gui::layer::Layer::new().modal(true))
                                .width(300.0)
                                .height(200.0),
                        )
                        .into_element(),
                        false => div().into_element(),
                    },
                ))
        })
        .into_element()
    };
    let mut s = Scenario::measuring(view, 300, 200, 1.0).expect("a scenario");
    s.check_cold(true);
    s.settle().expect("a first frame");
    let made = got.get().expect("made");
    Page { s, made, within }
}

impl Page {
    fn touch(&mut self, id: u64, phase: TouchPhase, at: (f32, f32)) {
        let ev = TouchEvent::for_test(id, PointerKind::Touch, phase, at.0, at.1);
        self.s.send(Input::Touch(ev));
        self.s.settle().expect("settled");
    }

    fn down(&mut self, at: (f32, f32)) {
        self.touch(1, TouchPhase::Started, at);
    }

    fn to(&mut self, at: (f32, f32)) {
        self.touch(1, TouchPhase::Moved, at);
    }

    fn up(&mut self, at: (f32, f32)) {
        self.touch(1, TouchPhase::Ended, at);
    }

    fn wait(&mut self, ms: u64) {
        self.s.wait(Duration::from_millis(ms));
        self.s.settle().expect("settled");
    }

    /// Select the word at `at` by two taps.
    fn select(&mut self, at: (f32, f32)) {
        for _ in 0..2 {
            self.down(at);
            self.up(at);
        }
        self.wait(400);
    }

    fn selected(&mut self) -> String {
        let (within, Made { area, field, .. }) = (self.within, self.made);
        self.s.read(|| match within {
            In::Area => area.selected().map(|s| s.text).unwrap_or_default(),
            In::Field => field.edit.with(|e| e.selected_text().to_owned()),
        })
    }

    fn has_bar(&mut self) -> bool {
        self.s.read(text_menu).is_some()
    }

    /// The knobs of the two handles, of what is selected on one line: 14
    /// across, inside what the bar is put beside.
    fn knobs(&mut self) -> ((f32, f32), (f32, f32)) {
        let b = self.s.read(text_menu).expect("a bar").bounds();
        assert!(b.height > 40.0, "a line and two knobs: {b:?}");
        ((b.x, b.y + 7.0), (b.x + b.width, b.y + b.height - 7.0))
    }

    /// Whether a knob, whose middle is at `at`, is painted there.
    fn painted(&mut self, at: (f32, f32)) -> bool {
        let shot = self.s.shot(false).expect("a shot");
        let pixel = |v: f32| (0..300_u16).rfind(|&n| f32::from(n) <= v).map_or(0, u32::from);
        let [r, _, b, _] = shot.pixel(pixel(at.0), pixel(at.1)).expect("in the window");
        b > r.saturating_add(60)
    }
}

#[test]
fn a_handle_moves_its_end_by_the_character_and_the_bar_waits() {
    for within in BOTH {
        let mut p = page(within, ONE);
        p.select(BETA);
        let (first, last) = p.knobs();
        assert!(p.painted(first) && p.painted(last), "{within:?}");
        let _ticked = p.s.take_haptic();
        p.down(last);
        p.to((last.0 + 4.0, last.1));
        assert_eq!(
            (p.selected().as_str(), p.has_bar()),
            ("beta", true),
            "a finger's jitter"
        );
        // Past the middle of the next word: no word snaps to it.
        p.to((last.0 + 22.0, last.1));
        let grown = p.selected();
        assert!(
            grown.starts_with("beta ga") && grown != "beta gamma",
            "{within:?} {grown:?}"
        );
        assert!(p.s.take_haptic(), "the phone ticks");
        assert!(!p.has_bar());
        assert!(!p.painted(last) && p.painted(first), "it went along, {within:?}");
        p.up((last.0 + 22.0, last.1));
        assert_eq!((p.selected(), p.has_bar()), (grown.clone(), true));
        // The first the same way, and the end moved before stays.
        p.down(first);
        p.to((first.0 - 60.0, first.1));
        p.up((first.0 - 60.0, first.1));
        assert_eq!(p.selected(), format!("alpha {grown}"));
    }
}

#[test]
fn an_end_passes_the_other_and_leaves_something_selected() {
    for within in BOTH {
        let mut p = page(within, ONE);
        p.select(BETA);
        let (first, last) = p.knobs();
        p.down(last);
        p.to((first.0 + 1.0, last.1));
        let left = p.selected();
        assert!(!left.is_empty(), "never nothing");
        p.to((0.0, last.1));
        assert_eq!(p.selected(), "alpha ", "past the other end");
        p.to(last);
        p.up(last);
        assert_eq!(p.selected(), "beta", "and back");
    }
}

#[test]
fn a_tap_on_a_knob_turns_the_bar_on_and_off_and_selects_the_same() {
    for within in BOTH {
        let mut p = page(within, ONE);
        p.select(BETA);
        let (first, last) = p.knobs();
        for (at, bar) in [(first, false), (last, true), (last, false)] {
            p.down(at);
            p.up(at);
            p.wait(400);
            assert_eq!((p.selected().as_str(), p.has_bar()), ("beta", bar), "{within:?}");
        }
    }
}

#[test]
fn a_handle_held_still_takes_the_end_too() {
    for within in BOTH {
        let mut p = page(within, ONE);
        p.select(BETA);
        let (_, last) = p.knobs();
        p.down(last);
        p.wait(550);
        assert!(!p.has_bar());
        // No slop left to pass.
        p.to((last.0 + 5.0, last.1));
        p.to((last.0 + 9.0, last.1));
        let grown = p.selected();
        assert!(grown.starts_with("beta") && grown != "beta", "{within:?} {grown:?}");
        p.up((last.0 + 9.0, last.1));
        assert!(p.has_bar());
    }
}

#[test]
fn an_end_goes_to_the_lines_below_and_scrolls_past_the_edge() {
    for (within, between) in [(In::Area, "\n\n"), (In::Field, "\n")] {
        let mut p = page(within, ONE);
        p.select(BETA);
        let (first, last) = p.knobs();
        p.down(last);
        p.to((20.0, 100.0));
        let lines = ["beta gamma", "line 0", ""].join(between);
        assert!(p.selected().starts_with(&lines), "{:?}", p.selected());
        p.to((20.0, 230.0));
        for _ in 0..20 {
            p.wait(50);
        }
        assert!(p.selected().contains("line 12"), "{within:?} {:?}", p.selected());
        assert!(!p.painted(first), "scrolled away, {within:?}");
        p.up((20.0, 230.0));
        assert!(p.has_bar());
    }
}

#[test]
fn an_end_scrolled_out_of_an_input_has_no_handle_until_it_is_back() {
    let mut p = page(In::Field, ONE);
    p.select(BETA);
    let (first, last) = p.knobs();
    let (x, y) = BETA;
    p.s.send(Input::PointerMoved { x, y });
    // The most of its line is above the input.
    p.s.send(Input::Wheel { dx: 0.0, dy: 15.0 });
    p.s.settle().expect("scrolled");
    let now = (last.0, last.1 - 15.0);
    assert!(!p.painted(last) && !p.painted(now));
    p.down(now);
    p.to((now.0 + 60.0, now.1));
    p.up((now.0 + 60.0, now.1));
    assert_eq!(p.selected(), "beta");
    p.s.send(Input::Wheel { dx: 0.0, dy: -15.0 });
    p.s.settle().expect("scrolled back");
    assert!(p.painted(first) && p.painted(last));
}

#[test]
fn what_a_mouse_or_a_key_selects_has_no_handles() {
    for within in BOTH {
        let mut p = page(within, ONE);
        p.select(BETA);
        let (first, last) = p.knobs();
        let (x, y) = BETA;
        p.s.send(Input::PointerMoved { x, y });
        for _ in 0..2 {
            p.s.send(Input::MouseDown { x, y });
            p.s.send(Input::MouseUp { x, y });
        }
        p.s.settle().expect("settled");
        assert_eq!(p.selected(), "beta");
        assert!(!p.painted(first) && !p.painted(last), "{within:?}");
        // Where one was, a finger scrolls.
        p.down(last);
        p.to((last.0, last.1 - 40.0));
        p.up((last.0, last.1 - 40.0));
        assert_eq!(p.selected(), "beta", "{within:?}");
    }
}

#[test]
fn a_bar_that_selects_all_leaves_handles() {
    let mut p = page(In::Field, ONE);
    let field = p.made.field;
    p.s.act("short", move || field.set_text(ONE));
    p.select(BETA);
    let menu = p.s.read(text_menu).expect("a bar");
    p.s.act("all", move || menu.select_all());
    p.s.settle().expect("settled");
    let (first, last) = p.knobs();
    assert!(p.painted((first.0 + 2.0, first.1)) && p.painted(last));
    p.down(last);
    p.to((last.0 - 60.0, last.1));
    p.up((last.0 - 60.0, last.1));
    let left = p.selected();
    assert!(ONE.starts_with(&left) && left != ONE && !left.is_empty(), "{left:?}");
}

#[test]
fn a_modal_box_over_the_text_keeps_its_handles_from_the_finger() {
    for within in BOTH {
        let mut p = page(within, ONE);
        p.select(BETA);
        let (_, last) = p.knobs();
        let modal = p.made.modal;
        p.s.act("open", move || modal.set(true));
        p.s.settle().expect("open");
        p.down(last);
        p.to((last.0 + 40.0, last.1));
        p.up((last.0 + 40.0, last.1));
        assert_eq!(p.selected(), "beta", "{within:?}");
    }
}

#[test]
fn a_second_finger_a_cancel_and_a_cleared_selection_leave_it_whole() {
    for within in BOTH {
        let mut p = page(within, ONE);
        p.select(BETA);
        let (first, last) = p.knobs();
        // The other handle under a second finger: the first goes on alone.
        p.touch(1, TouchPhase::Started, last);
        p.touch(2, TouchPhase::Started, first);
        p.touch(1, TouchPhase::Moved, (last.0 + 60.0, last.1));
        p.touch(2, TouchPhase::Moved, (first.0 - 60.0, first.1));
        assert_eq!(p.selected(), "beta gamma", "{within:?}");
        p.touch(2, TouchPhase::Ended, (first.0 - 60.0, first.1));
        // The system takes the finger away: what it selected stays.
        p.touch(1, TouchPhase::Cancelled, (last.0 + 60.0, last.1));
        assert_eq!(p.selected(), "beta gamma", "{within:?}");
        // Cleared under a finger that went down on a handle.
        p.touch(1, TouchPhase::Started, first);
        let Made { area, field, .. } = p.made;
        p.s.act("clear", move || {
            area.clear();
            field.edit.update(|e| e.place(0, false));
        });
        p.s.settle().expect("cleared");
        p.touch(1, TouchPhase::Moved, (first.0 - 30.0, first.1));
        p.touch(1, TouchPhase::Ended, (first.0 - 30.0, first.1));
        assert_eq!(p.selected(), "", "{within:?}");
    }
}

#[test]
fn a_text_that_grows_keeps_its_handles_and_the_drag() {
    let mut p = page(In::Area, ONE);
    p.select(BETA);
    let (_, last) = p.knobs();
    p.down(last);
    p.to((last.0 + 60.0, last.1));
    let more = p.made.more;
    p.s.act("grow", move || more.set(" delta"));
    p.s.settle().expect("grown");
    assert_eq!(p.selected(), "beta gamma");
    p.to((last.0 + 200.0, last.1));
    assert_eq!(p.selected(), "beta gamma delta");
    p.up((last.0 + 200.0, last.1));
    assert!(p.has_bar());
}

#[test]
fn an_input_whose_value_the_app_changes_under_the_finger_ends_the_drag() {
    let mut p = page(In::Field, ONE);
    p.select(BETA);
    let (_, last) = p.knobs();
    p.down(last);
    p.to((last.0 + 60.0, last.1));
    let field = p.made.field;
    p.s.act("change", move || field.set_text("short"));
    p.s.settle().expect("changed");
    p.to((0.0, last.1));
    assert_eq!(p.selected(), "");
    p.up((0.0, last.1));
    assert!(!p.has_bar());
}

#[test]
fn in_text_from_right_to_left_the_first_end_is_the_right_one() {
    for within in BOTH {
        let mut p = page(within, "שלום עולם טוב");
        // Its words run from the right edge, or from the left one laid out so.
        p.select((60.0, 30.0));
        let word = p.selected();
        assert!(!word.is_empty());
        let (left, right) = p.knobs();
        // The last end is at the left, with its knob below.
        let last = (left.0, right.1);
        p.down(last);
        p.to((last.0 - 60.0, last.1));
        p.up((last.0 - 60.0, last.1));
        let grown = p.selected();
        assert!(
            grown.len() > word.len() && grown.starts_with(&word),
            "{within:?} {word:?} {grown:?}"
        );
    }
}
