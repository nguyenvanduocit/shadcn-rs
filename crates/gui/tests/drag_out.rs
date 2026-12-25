//! Selected text the mouse takes along (ADR-0059): what a press on it is,
//! told by what the pointer does next, in an area and in an input. The drag
//! itself is the system's, on macOS alone.
#![cfg(target_os = "macos")]
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gui::prelude::*;
use gui::services::Service;
use gui::window::Input;
use gui::{InputType, Modifiers, PointerButton, Scenario, SelectionArea, Signal, TextField, div, text, text_input};

/// Longer than the mouse rests on text before a move takes it along.
const RESTED: Duration = Duration::from_millis(200);
const AT_ONCE: Duration = Duration::from_millis(50);

struct Page {
    s: Scenario,
    area: SelectionArea,
    field: TextField,
    secret: TextField,
    off: Signal<bool>,
}

/// The area, the input, the password's, and whether the input is disabled.
type Made = (SelectionArea, TextField, TextField, Signal<bool>);

/// Two paragraphs of an area, an input and a password's, one under another.
fn page() -> Page {
    let got: Rc<Cell<Option<Made>>> = Rc::default();
    let give = Rc::clone(&got);
    let mut s = Scenario::measuring(
        move || {
            let give = Rc::clone(&give);
            gui::component::once::component(move || {
                let area = SelectionArea::new();
                let (field, secret) = (TextField::new("delta epsilon"), TextField::new("hunter2"));
                let off = Signal::new(false);
                give.set(Some((area, field, secret, off)));
                div()
                    .child(
                        div()
                            .selection_area(&area)
                            .child(text("alpha beta gamma"))
                            .child(text("second line")),
                    )
                    .child(text_input(&field).disabled(off).width(200.0).height(30.0))
                    .child(
                        text_input(&secret)
                            .input_type(InputType::Password)
                            .width(200.0)
                            .height(30.0),
                    )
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
    let (area, field, secret, off) = got.get().expect("made");
    Page {
        s,
        area,
        field,
        secret,
        off,
    }
}

impl Page {
    fn line(&self, text: &str) -> f32 {
        self.s.locate(text).expect("shown").1
    }

    fn send(&mut self, input: Input) {
        self.s.send(input);
        self.s.settle().expect("settled");
    }

    fn down(&mut self, (x, y): (f32, f32)) {
        self.send(Input::PointerMoved { x, y });
        self.send(Input::MouseDown { x, y });
    }

    fn up(&mut self, (x, y): (f32, f32)) {
        self.send(Input::MouseUp { x, y });
    }

    /// Down at `from`, and `after` that moved to `to`, the button held.
    fn drag(&mut self, from: (f32, f32), after: Duration, to: (f32, f32)) {
        self.down(from);
        self.s.wait(after);
        self.s.settle().expect("rested");
        self.send(Input::PointerMoved { x: to.0, y: to.1 });
    }

    fn dragged_out(&mut self) -> Vec<String> {
        self.s
            .take_services()
            .into_iter()
            .map(|a| {
                assert_eq!(a.service, Service::Drag);
                a.text
            })
            .collect()
    }

    fn selected(&self) -> String {
        self.area.selected().map(|s| s.text).unwrap_or_default()
    }

    fn typed(&mut self, field: TextField) -> String {
        self.s.read(|| field.edit.with(|e| e.selected_text().to_owned()))
    }

    /// Both paragraphs of the area selected, by a drag past their end.
    fn select_area(&mut self) {
        let (from, to) = (self.line("alpha beta gamma"), self.line("second line"));
        self.s.drag((1.0, from), (300.0, to));
        self.s.settle().expect("selected");
        assert_eq!(self.selected(), "alpha beta gamma\n\nsecond line");
    }

    /// All of `field`, by ⌘A in it at `y`.
    fn select_all(&mut self, field: TextField, y: f32) {
        self.s.click(150.0, y);
        self.s.read(|| field.edit.update(gui::TextEdit::select_all));
        self.s.settle().expect("selected");
    }
}

#[test]
fn selected_text_the_mouse_rested_on_goes_with_it() {
    let mut p = page();
    p.select_area();
    let (first, second) = (p.line("alpha beta gamma"), p.line("second line"));
    p.drag((20.0, first), RESTED, (60.0, second));
    assert_eq!(p.dragged_out(), ["alpha beta gamma\n\nsecond line"]);
    assert_eq!(p.selected(), "alpha beta gamma\n\nsecond line", "it stays selected");

    // The system has the pointer: what it does later is nothing here.
    p.send(Input::PointerMoved { x: 90.0, y: first });
    p.up((90.0, first));
    assert_eq!(p.dragged_out(), [""; 0]);
    assert_eq!(p.selected(), "alpha beta gamma\n\nsecond line");
}

#[test]
fn a_press_that_moves_at_once_selects_anew() {
    let mut p = page();
    p.select_area();
    let y = p.line("alpha beta gamma");
    p.drag((1.0, y), AT_ONCE, (300.0, y));
    assert_eq!(p.selected(), "alpha beta gamma");
    p.up((300.0, y));
    assert_eq!(p.dragged_out(), [""; 0]);
    assert_eq!(p.selected(), "alpha beta gamma");
}

#[test]
fn a_click_on_what_is_selected_clears_it_as_it_comes_up() {
    let mut p = page();
    p.select_area();
    let y = p.line("alpha beta gamma");
    p.down((20.0, y));
    assert_eq!(p.selected(), "alpha beta gamma\n\nsecond line", "not yet");
    // A hand is not quite still.
    p.s.wait(RESTED);
    p.send(Input::PointerMoved { x: 21.0, y });
    p.up((21.0, y));
    assert_eq!(p.selected(), "");
    assert_eq!(p.dragged_out(), [""; 0]);
}

#[test]
fn beside_the_letters_the_mouse_selects() {
    let mut p = page();
    p.select_area();
    let y = p.line("second line");
    p.drag((300.0, y), RESTED, (1.0, y));
    assert_eq!(p.dragged_out(), [""; 0]);
    assert_eq!(p.selected(), "second line");
    p.up((1.0, y));
}

#[test]
fn an_inputs_text_goes_too_and_a_passwords_never() {
    let mut p = page();
    let (field, secret) = (p.field, p.secret);
    let y = p.line("delta epsilon");
    p.select_all(field, y);
    p.drag((20.0, y), RESTED, (60.0, y + 60.0));
    assert_eq!(p.dragged_out(), ["delta epsilon"]);
    assert_eq!(p.typed(field), "delta epsilon");

    // A click puts the caret there.
    p.down((20.0, y));
    assert_eq!(p.typed(field), "delta epsilon");
    p.up((20.0, y));
    assert_eq!(p.typed(field), "");

    let hidden = y + 30.0;
    p.select_all(secret, hidden);
    assert_eq!(p.typed(secret), "hunter2");
    p.drag((10.0, hidden), RESTED, (200.0, hidden));
    assert_eq!(p.dragged_out(), [""; 0]);
    assert_ne!(p.typed(secret), "hunter2", "it selects from there");
}

#[test]
fn an_input_disabled_under_the_mouse_gives_nothing() {
    for rests in [RESTED, AT_ONCE] {
        let mut p = page();
        let (field, off) = (p.field, p.off);
        let y = p.line("delta epsilon");
        p.select_all(field, y);
        p.down((20.0, y));
        p.s.act("disabled", || off.set(true));
        p.s.settle().expect("disabled");
        p.s.wait(rests);
        p.send(Input::PointerMoved { x: 60.0, y });
        p.up((60.0, y));
        assert_eq!(p.dragged_out(), [""; 0]);
        assert_eq!(p.typed(field), "delta epsilon", "nor is another part of it selected");
    }
}

#[test]
fn a_shift_pressed_since_does_not_extend_the_selection() {
    let mut p = page();
    let field = p.field;
    let y = p.line("delta epsilon");
    p.select_all(field, y);
    p.down((20.0, y));
    let mut shift = Modifiers::default();
    shift.shift = true;
    p.send(Input::Modifiers(shift));
    p.up((20.0, y));
    assert_eq!(p.typed(field), "");
}

#[test]
fn a_right_click_takes_the_selection_from_a_press_that_waits() {
    let mut p = page();
    let field = p.field;
    let y = p.line("delta epsilon");
    p.select_all(field, y);
    p.down((60.0, y));
    p.send(Input::ButtonDown {
        x: 10.0,
        y,
        button: PointerButton::Secondary,
    });
    assert_eq!(p.typed(field), "delta epsilon", "a right click on it keeps it");
    p.up((10.0, y));
    assert_eq!(p.typed(field), "delta epsilon", "its menu is for this");
    assert_eq!(p.dragged_out(), [""; 0]);
}
