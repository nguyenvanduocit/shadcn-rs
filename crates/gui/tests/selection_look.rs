//! What is selected looks as the system's own text does (ADR-0059): lines it
//! goes on past are filled to the edge, so are blank lines and the space
//! between paragraphs, and it is grey in a window without the keyboard. Read
//! off the pixels, of text in an area and of an input alike.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;

use gui::prelude::*;
use gui::{Color, Element, Scenario, SelectionArea, SelectionGroup, Signal, TextField, div, text, text_input};

const WIDTH: u32 = 300;
/// Beside every line's text, inside its box.
const EDGE: u32 = 290;
const LINE: f32 = 20.0;
const LINES: &str = "one\n\ntwo words";

/// What is painted at a place.
#[derive(Debug, PartialEq)]
enum Seen {
    Nothing,
    Blue,
    Grey,
}

fn seen(s: &mut Scenario, x: u32, y: u32) -> Seen {
    s.settle().expect("settled");
    let [r, _, b, _] = s.shot(false).expect("a shot").pixel(x, y).expect("in the window");
    match (r, b) {
        (255, 255) => Seen::Nothing,
        (r, b) if b.abs_diff(r) < 4 => Seen::Grey,
        _ => Seen::Blue,
    }
}

fn scenario(page: impl Fn() -> Element + 'static) -> Scenario {
    let page = Rc::new(page);
    let mut s = Scenario::measuring(
        move || {
            let page = Rc::clone(&page);
            gui::component::once::component(move || {
                div()
                    .size(pct(100.0))
                    .background(Color::WHITE)
                    .text_color(Color::BLACK)
                    .text_size(14.0)
                    .line_height(LINE)
                    .child(page())
            })
            .into_element()
        },
        WIDTH,
        200,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.settle().expect("a first frame");
    s
}

/// The same lines in an area and in an input.
fn both() -> [Scenario; 2] {
    [
        scenario(|| {
            let area = SelectionArea::new();
            div().selection_area(&area).child(text(LINES)).into_element()
        }),
        scenario(|| {
            text_input(&TextField::new(LINES))
                .multiline()
                .width(pct(100.0))
                .height(100.0)
                .into_element()
        }),
    ]
}

#[test]
fn lines_it_goes_on_past_are_filled_to_the_edge() {
    for mut s in both() {
        // From inside the first line to inside the third.
        s.drag((12.0, 10.0), (20.0, 50.0));
        assert_eq!(seen(&mut s, EDGE, 10), Seen::Blue, "the first line");
        assert_eq!(seen(&mut s, 2, 30), Seen::Blue, "the blank line");
        assert_eq!(seen(&mut s, EDGE, 30), Seen::Blue, "all of it");
        assert_eq!(seen(&mut s, 2, 42), Seen::Blue, "the third line's start");
        assert_eq!(seen(&mut s, EDGE, 50), Seen::Nothing, "it ends in the third");
        // Within one line, only what is selected.
        s.drag((2.0, 50.0), (40.0, 50.0));
        assert_eq!(seen(&mut s, 2, 42), Seen::Blue);
        assert_eq!(seen(&mut s, EDGE, 50), Seen::Nothing);
    }
}

#[test]
fn a_line_break_alone_shows() {
    for mut s in both() {
        // From the end of the first line to the blank one.
        s.drag((200.0, 10.0), (2.0, 30.0));
        assert_eq!(seen(&mut s, EDGE, 10), Seen::Blue, "the line break");
        assert_eq!(seen(&mut s, 2, 2), Seen::Nothing, "none of its text");
        assert_eq!(seen(&mut s, EDGE, 30), Seen::Nothing, "not the break after");
    }
}

#[test]
fn it_is_grey_in_a_window_without_the_keyboard() {
    for mut s in both() {
        s.drag((12.0, 10.0), (20.0, 50.0));
        assert_eq!(seen(&mut s, EDGE, 10), Seen::Blue);
        s.set_window_active(false);
        assert_eq!(seen(&mut s, EDGE, 10), Seen::Grey);
        s.set_window_active(true);
        assert_eq!(seen(&mut s, EDGE, 10), Seen::Blue);
    }
}

#[test]
fn an_input_draws_no_caret_beside_what_is_selected() {
    let mut s = scenario(|| {
        text_input(&TextField::new("xx xx"))
            .width(pct(100.0))
            .height(LINE)
            .into_element()
    });
    // A letter this low has no stem as tall as the caret.
    let caret = |s: &mut Scenario| {
        s.settle().expect("settled");
        let shot = s.shot(false).expect("a shot");
        let dark = |x, y| {
            shot.pixel(x, y)
                .is_some_and(|[r, _, b, _]| b < 200 && b.abs_diff(r) < 40)
        };
        (0..WIDTH).any(|x| (5..15).all(|y| dark(x, y)))
    };
    s.click(200.0, 10.0);
    assert!(caret(&mut s));
    s.drag((200.0, 10.0), (2.0, 10.0));
    assert!(!caret(&mut s));
    // Elsewhere: no second press of a double click.
    s.click(100.0, 10.0);
    assert!(caret(&mut s), "and back");
}

#[test]
fn an_input_and_an_area_have_one_colour_and_one_selection_at_a_time() {
    let mut s = scenario(|| {
        let area = SelectionArea::new();
        div()
            .size(pct(100.0))
            .background(Color::BLACK)
            .text_color(Color::WHITE)
            .child(div().selection_area(&area).child(text(LINES)))
            .child(
                text_input(&TextField::new(LINES))
                    .multiline()
                    .width(pct(100.0))
                    .height(100.0),
            )
            .into_element()
    });
    let pixel = |s: &mut Scenario, y| {
        s.settle().expect("settled");
        let shot = s.shot(false).expect("a shot");
        shot.pixel(EDGE, y).expect("in the window")
    };
    let black = pixel(&mut s, 10);
    s.drag((12.0, 10.0), (20.0, 50.0));
    let (area, input) = (pixel(&mut s, 10), pixel(&mut s, 70));
    assert_ne!(area, black);
    assert_eq!(input, black);
    s.drag((12.0, 70.0), (20.0, 110.0));
    assert_eq!(pixel(&mut s, 10), black, "a press in an input ends the area's");
    assert_eq!(pixel(&mut s, 70), area, "in the colour the area had");
    s.drag((12.0, 10.0), (20.0, 50.0));
    assert_eq!(pixel(&mut s, 70), black, "and the other way");
    assert_eq!(pixel(&mut s, 10), area);
    s.secondary_click(12.0, 70.0);
    assert_eq!(pixel(&mut s, 10), black, "a right click too");
}

/// Two paragraphs of one group with a space of `gap` between them, and one
/// of another group as far below.
fn paragraphs(gap: &Rc<Cell<Option<Signal<f32>>>>) -> Scenario {
    let give = Rc::clone(gap);
    scenario(move || {
        let area = SelectionArea::new();
        let gap = Signal::new(20.0);
        give.set(Some(gap));
        let space = || div().height(move || px(gap.get()));
        div()
            .selection_area(&area)
            .height(100.0)
            .overflow_y(Overflow::Scroll)
            .child(
                div()
                    .selection_group(SelectionGroup::new(1_u64))
                    .child(text("first paragraph"))
                    .child(space())
                    .child(text("second paragraph")),
            )
            .child(space())
            .child(
                div()
                    .selection_group(SelectionGroup::new(2_u64))
                    .child(text("another message")),
            )
            .child(div().height(200.0))
            .into_element()
    })
}

#[test]
fn the_space_between_paragraphs_of_one_group_is_filled() {
    let gap = Rc::default();
    let mut s = paragraphs(&gap);
    s.drag((12.0, 10.0), (20.0, 90.0));
    assert_eq!(seen(&mut s, EDGE, 30), Seen::Blue, "between two paragraphs");
    assert_eq!(seen(&mut s, EDGE, 21), Seen::Blue, "from the first");
    assert_eq!(seen(&mut s, EDGE, 39), Seen::Blue, "to the second");
    assert_eq!(seen(&mut s, EDGE, 50), Seen::Blue, "the second");
    assert_eq!(seen(&mut s, EDGE, 70), Seen::Nothing, "between two groups");
    // It is filled still once the paragraphs lie further apart.
    let gap = gap.take().expect("made");
    s.act("apart", || gap.set(40.0));
    assert_eq!(seen(&mut s, EDGE, 55), Seen::Blue);
    assert_eq!(seen(&mut s, EDGE, 90), Seen::Nothing);
}

#[test]
fn the_space_shows_with_the_paragraph_above_it_scrolled_away() {
    let gap = Rc::default();
    let mut s = paragraphs(&gap);
    s.drag((12.0, 10.0), (20.0, 50.0));
    assert!(s.wheel(28.0), "it scrolled");
    assert_eq!(seen(&mut s, EDGE, 6), Seen::Blue);
}
