//! Selecting text with a finger as a phone's own text has it (ADR-0059): how
//! long it is held, taps in a run, a tap on what is selected, and the menu
//! while the page scrolls; in an area and in an input alike.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]
#![expect(clippy::arithmetic_side_effects, reason = "places on a small page")]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gui::prelude::*;
use gui::window::Input;
use gui::{
    PointerKind, Scenario, SelectionArea, TextField, TextMenu, TouchEvent, TouchPhase, div, span, text, text_input,
    text_menu,
};

const ONE: &str = "alpha beta gamma";
const TWO: &str = "second line";
const INPUT_TOP: f32 = 100.0;

/// Where a page's text is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum In {
    Area,
    Field,
}

struct Page {
    s: Scenario,
    area: SelectionArea,
    field: TextField,
    within: In,
    links: Rc<Cell<u32>>,
}

/// The same two lines in an area and in an input below it, in a page that
/// scrolls; a link in the area.
fn page(within: In) -> Page {
    let got: Rc<Cell<Option<(SelectionArea, TextField)>>> = Rc::default();
    let links: Rc<Cell<u32>> = Rc::default();
    let (give, opened) = (Rc::clone(&got), Rc::clone(&links));
    let mut s = Scenario::measuring(
        move || {
            let (give, opened) = (Rc::clone(&give), Rc::clone(&opened));
            gui::component::once::component(move || {
                let (area, field) = (SelectionArea::new(), TextField::new(format!("{ONE}\n{TWO}")));
                give.set(Some((area, field)));
                let opened = Rc::clone(&opened);
                let link = span("link").on_click(move |_| opened.set(opened.get() + 1));
                div()
                    .width(300.0)
                    .height(250.0)
                    .overflow_y(Overflow::Scroll)
                    .text_size(14.0)
                    .line_height(20.0)
                    .child(
                        div()
                            .height(INPUT_TOP)
                            .selection_area(&area)
                            .child(text(ONE))
                            .child(text(TWO))
                            .child(text("").span(span("open the ")).span(link)),
                    )
                    .child(text_input(&field).multiline().width(300.0).height(100.0))
                    .child(div().height(400.0))
            })
            .into_element()
        },
        300,
        250,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.settle().expect("a first frame");
    let (area, field) = got.get().expect("made");
    Page {
        s,
        area,
        field,
        within,
        links,
    }
}

impl Page {
    /// `at` of the text, on screen.
    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        match self.within {
            In::Area => (x, y),
            In::Field => (x, y + INPUT_TOP),
        }
    }

    fn finger(&mut self, phase: TouchPhase, at: (f32, f32)) {
        self.s.send(Input::Touch(TouchEvent::for_test(
            1,
            PointerKind::Touch,
            phase,
            at.0,
            at.1,
        )));
        self.s.settle().expect("settled");
    }

    fn wait(&mut self, ms: u64) {
        self.s.wait(Duration::from_millis(ms));
        self.s.settle().expect("settled");
    }

    fn tap(&mut self, at: (f32, f32)) {
        let at = self.at(at);
        self.finger(TouchPhase::Started, at);
        self.finger(TouchPhase::Ended, at);
    }

    /// Select the word at `at` by two taps.
    fn select(&mut self, at: (f32, f32)) {
        self.tap(at);
        self.tap(at);
    }

    fn selected(&mut self) -> String {
        let (within, area, field) = (self.within, self.area, self.field);
        self.s.read(|| match within {
            In::Area => area.selected().map(|s| s.text).unwrap_or_default(),
            In::Field => field.edit.with(|e| e.selected_text().to_owned()),
        })
    }

    fn menu(&mut self) -> Option<TextMenu> {
        self.s.read(text_menu)
    }
}

/// On "beta".
const BETA: (f32, f32) = (50.0, 10.0);
/// Below the text, inside its box.
const BLANK: (f32, f32) = (200.0, 90.0);

#[test]
fn a_finger_held_half_a_second_selects_the_word_and_the_phone_ticks() {
    // An input takes edits: it holds the caret there.
    for (within, selects) in [(In::Area, "beta"), (In::Field, "")] {
        let mut p = page(within);
        let at = p.at(BETA);
        p.finger(TouchPhase::Started, at);
        p.wait(450);
        assert_eq!((p.selected().as_str(), p.s.take_haptic()), ("", false), "{within:?}");
        p.wait(60);
        assert_eq!(
            (p.selected().as_str(), p.s.take_haptic()),
            (selects, true),
            "{within:?}"
        );
        assert!(p.menu().is_none(), "no menu under the finger");
        p.finger(TouchPhase::Ended, at);
        assert_eq!(p.menu().is_some(), within == In::Area);
    }
}

#[test]
fn two_taps_select_a_word_and_three_a_paragraph() {
    for within in [In::Area, In::Field] {
        let mut p = page(within);
        p.tap(BETA);
        assert_eq!((p.selected().as_str(), p.menu()), ("", None), "{within:?}");
        p.wait(150);
        // A finger's second tap lands beside its first.
        p.tap((BETA.0 + 6.0, BETA.1 + 4.0));
        assert_eq!(p.selected(), "beta", "{within:?}");
        assert!(p.menu().is_some_and(|m| m.has_selection()), "{within:?}");
        p.wait(150);
        p.tap(BETA);
        assert_eq!(p.selected().trim_end(), ONE, "{within:?}");
        assert!(p.menu().is_some(), "{within:?}");
    }
}

#[test]
fn two_slow_taps_are_two_taps() {
    for within in [In::Area, In::Field] {
        let mut p = page(within);
        p.tap(BETA);
        p.wait(400);
        p.tap((20.0, 10.0));
        assert_eq!((p.selected().as_str(), p.menu()), ("", None), "{within:?}");
    }
}

#[test]
fn a_tap_on_the_selection_keeps_it_and_turns_the_menu_on_and_off() {
    for within in [In::Area, In::Field] {
        let mut p = page(within);
        p.select(BETA);
        for open in [false, true, false] {
            p.wait(400);
            p.tap(BETA);
            assert_eq!(p.selected(), "beta", "{within:?}");
            assert_eq!(p.menu().is_some(), open, "{within:?}");
        }
        p.wait(400);
        p.tap(BLANK);
        assert_eq!((p.selected().as_str(), p.menu()), ("", None), "beside it, {within:?}");
    }
}

/// The system magnifies the end that moves, or the caret an input has instead,
/// as long as the finger selects.
#[test]
fn the_magnifier_is_at_the_end_the_finger_moves() {
    for within in [In::Area, In::Field] {
        let mut p = page(within);
        let (from, to) = (p.at(BETA), p.at((95.0, 30.0)));
        p.finger(TouchPhase::Started, from);
        assert_eq!(p.s.loupe(), None, "not long yet, {within:?}");
        p.wait(800);
        assert_eq!(p.s.loupe().expect("held").at, from);
        p.finger(TouchPhase::Moved, to);
        let loupe = p.s.loupe().expect("still held");
        let caret = loupe.caret.expect("an end");
        assert_eq!(loupe.at, to);
        assert!(
            caret.y <= to.1 && caret.bottom() >= to.1 && (caret.x - to.0).abs() < 40.0,
            "on the second line by the finger, {within:?}: {caret:?}"
        );
        p.finger(TouchPhase::Ended, to);
        assert_eq!(p.s.loupe(), None, "{within:?}");
    }
    // A mouse hides nothing.
    let mut p = page(In::Area);
    p.s.send(Input::PointerMoved { x: 5.0, y: 8.0 });
    p.s.send(Input::MouseDown { x: 5.0, y: 8.0 });
    p.s.hover(80.0, 8.0);
    assert!(!p.selected().is_empty());
    assert_eq!(p.s.loupe(), None);
}

#[test]
fn a_tap_at_the_caret_opens_the_menu_to_paste() {
    let mut p = page(In::Field);
    p.tap(BETA);
    assert!(p.menu().is_none(), "the first puts the caret");
    p.wait(400);
    p.tap(BETA);
    let menu = p.menu().expect("the menu");
    assert!(!menu.has_selection() && menu.editable());
}

#[test]
fn a_link_takes_its_taps_itself() {
    let mut p = page(In::Area);
    let link = (75.0, 50.0);
    p.tap(link);
    p.wait(100);
    p.tap(link);
    assert_eq!((p.links.get(), p.selected().as_str()), (2, ""), "it opens each time");
    // In a selection too.
    p.select((20.0, 50.0));
    let menu = p.menu().expect("a bar");
    p.s.act("all", move || menu.select_all());
    p.wait(400);
    p.tap(link);
    assert_eq!(p.links.get(), 3);
}

#[test]
fn the_menu_waits_out_a_scroll_and_comes_back_where_the_text_is() {
    for within in [In::Area, In::Field] {
        let mut p = page(within);
        p.select(BETA);
        let before = p.menu().expect("a bar").bounds();
        // A finger scrolls the page, and some of the line stays in sight.
        p.finger(TouchPhase::Started, (150.0, 240.0));
        p.finger(TouchPhase::Moved, (150.0, 228.0));
        p.finger(TouchPhase::Moved, (150.0, 226.0));
        assert!(p.menu().is_none(), "out of the way, {within:?}");
        p.wait(400);
        assert!(p.menu().is_none(), "while the finger is down, {within:?}");
        p.finger(TouchPhase::Ended, (150.0, 226.0));
        p.wait(400);
        assert_eq!(p.selected(), "beta", "{within:?}");
        let after = p.menu().expect("back again").bounds();
        if within == In::Field {
            assert!(after.y < before.y - 5.0, "at its text: {before:?} {after:?}");
        }
        // What is selected cleared while it scrolls: nothing comes back.
        p.s.send(Input::PointerMoved { x: 150.0, y: 240.0 });
        p.s.send(Input::Wheel { dx: 0.0, dy: 5.0 });
        p.s.settle().expect("settled");
        assert!(p.menu().is_none(), "{within:?}");
        let (area, field) = (p.area, p.field);
        p.s.act("clear", move || {
            area.clear();
            field.set_text("another");
        });
        p.wait(400);
        assert!(p.menu().is_none(), "{within:?}");
    }
}
