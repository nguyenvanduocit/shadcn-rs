//! A finger held on a text input selects there, or holds the caret of one that
//! takes edits; two taps select, and the input's menu opens
//! (`gui::text_menu`). A right click on it opens the menu at once.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gui::prelude::*;
use gui::window::Input;
use gui::{
    Div, ImeEvent, InputType, Modifiers, NamedKey, PointerKind, Scenario, Signal, TextField, TextMenu, TouchEvent,
    TouchPhase, div, text_input, text_menu,
};

/// Longer than a press is held to be long.
const HELD: Duration = Duration::from_millis(800);

struct Page {
    s: Scenario,
    field: TextField,
}

impl Page {
    /// `field`'s input, 200 wide and 60 tall in its page's corner, as `make`
    /// has it, and one more input below.
    fn new(value: &str, make: impl Fn(Div, gui::TextInput) -> Div + Clone + 'static) -> Self {
        let value = value.to_owned();
        let got: Rc<Cell<Option<TextField>>> = Rc::default();
        let give = Rc::clone(&got);
        let mut s = Scenario::measuring(
            move || {
                let (field, other) = (TextField::new(value.clone()), TextField::new("other"));
                give.set(Some(field));
                let input = text_input(&field).width(200.0).height(60.0);
                make(div().size(pct(100.0)), input)
                    .child(text_input(&other).width(200.0).height(20.0))
                    .into_element()
            },
            400,
            300,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("a first frame");
        let field = got.get().expect("the input is made");
        Self { s, field }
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

    /// The finger down at `at`, held into a long press.
    fn hold(&mut self, at: (f32, f32)) {
        self.finger(TouchPhase::Started, at);
        self.s.wait(HELD);
        self.s.settle().expect("held");
    }

    fn selected(&mut self) -> String {
        let field = self.field;
        self.s.read(|| field.edit.with(|e| e.selected_text().to_owned()))
    }

    fn menu(&mut self) -> Option<TextMenu> {
        self.s.read(text_menu)
    }

    /// The menu for the word at `at`, tapped twice.
    fn open(&mut self, at: (f32, f32)) -> TextMenu {
        for _ in 0..2 {
            self.finger(TouchPhase::Started, at);
            self.finger(TouchPhase::Ended, at);
        }
        // The next tap is no third of the run.
        self.s.wait(Duration::from_millis(400));
        self.s.settle().expect("settled");
        self.menu().expect("the menu opened as the finger lifted")
    }

    /// Where the caret is, with nothing selected.
    fn caret(&mut self) -> usize {
        assert_eq!(self.selected(), "");
        let field = self.field;
        self.s.read(|| field.edit.with(|e| e.caret))
    }
}

fn plain(value: &str) -> Page {
    Page::new(value, |page, input| page.child(input.multiline()))
}

/// Text that is only read: a finger held on it selects.
fn read(value: &str) -> Page {
    Page::new(value, |page, input| page.child(input.multiline().read_only(true)))
}

/// As UIKit's own fields: to type there, not to select.
#[test]
fn a_finger_held_in_an_input_that_takes_edits_holds_the_caret() {
    let mut p = plain("alpha beta gamma\nsecond line");
    p.hold((55.0, 8.0));
    let held = p.caret();
    assert!((7..10).contains(&held), "in beta: {held}");
    p.finger(TouchPhase::Moved, (62.0, 8.0));
    assert_eq!(p.caret(), held + 1, "by the character");
    p.finger(TouchPhase::Moved, (0.0, 30.0));
    assert_eq!(p.caret(), 17, "onto the next line");
    p.finger(TouchPhase::Ended, (0.0, 30.0));
    assert_eq!(p.menu(), None);
    assert!(p.s.read(|| p.field.focus.is_focused()));
    // A tap at the caret has the menu, which selects the word there.
    p.finger(TouchPhase::Started, (0.0, 30.0));
    p.finger(TouchPhase::Ended, (0.0, 30.0));
    let menu = p.menu().expect("the menu");
    assert!(menu.can_select() && !menu.has_selection());
    p.s.act("select", move || menu.select());
    p.s.settle().expect("settled");
    assert_eq!(p.selected(), "second");
    let menu = p.menu().expect("still open, for the word");
    assert!(menu.has_selection() && !menu.can_select());
    // Held beside its handles, it is selected no more.
    p.hold((190.0, 8.0));
    assert_eq!((p.caret(), p.menu()), (16, None));
}

/// Seen through the magnifier it would come and go as it is placed.
#[test]
fn a_caret_held_does_not_blink() {
    // What shows now, and each quarter second for two.
    let steady = |p: &mut Page| {
        let first = p.s.shot(false).expect("a picture");
        (0..8).all(|_| {
            p.s.wait(Duration::from_millis(250));
            p.s.settle().expect("settled");
            p.s.shot(false).expect("a picture") == first
        })
    };
    let mut p = plain("alpha beta gamma");
    p.hold((55.0, 8.0));
    assert!(steady(&mut p), "held");
    p.finger(TouchPhase::Ended, (55.0, 8.0));
    assert!(!steady(&mut p), "and blinks again once let go");
}

/// People hold an empty input to paste into it.
#[test]
fn a_finger_held_in_an_empty_input_opens_the_menu() {
    let mut p = plain("");
    p.hold((30.0, 8.0));
    assert_eq!(p.menu(), None);
    p.finger(TouchPhase::Ended, (30.0, 8.0));
    let menu = p.menu().expect("the menu");
    assert!(menu.editable() && !menu.can_select() && !menu.can_select_all());
}

#[test]
fn a_caret_held_past_the_edge_scrolls_the_input() {
    let lines: Vec<String> = (0..40).map(|n| format!("line {n}")).collect();
    let mut p = plain(&lines.join("\n"));
    p.hold((10.0, 8.0));
    p.finger(TouchPhase::Moved, (20.0, 110.0));
    let first = p.caret();
    for _ in 0..60 {
        p.s.wait(Duration::from_millis(16));
        p.s.settle().expect("settled");
    }
    let then = p.caret();
    assert!(then > first + 20, "{first} then {then}");
    p.finger(TouchPhase::Ended, (20.0, 110.0));
}

#[test]
fn a_held_finger_selects_the_word_and_its_moves_extend_from_it() {
    let mut p = read("alpha beta gamma\nsecond line");
    let beta = p.s.locate("alpha beta gamma\nsecond line").expect("the input").1;
    assert!(beta > 0.0);
    // On "beta", whose start is about 40 in: nothing until it is long.
    let at = (55.0, 8.0);
    p.finger(TouchPhase::Started, at);
    assert_eq!(p.selected(), "");
    p.s.wait(HELD);
    p.s.settle().expect("held");
    assert_eq!(p.selected(), "beta");
    assert_eq!(p.menu(), None, "no menu under the finger");
    // Trembling in the word keeps all of it.
    p.finger(TouchPhase::Moved, (52.0, 8.0));
    assert_eq!(p.selected(), "beta");
    // To the left the word stays, whole.
    p.finger(TouchPhase::Moved, (0.0, 8.0));
    assert_eq!(p.selected(), "alpha beta");
    // And to the right, onto the next line.
    p.finger(TouchPhase::Moved, (199.0, 30.0));
    assert_eq!(p.selected(), "beta gamma\nsecond line");
    p.finger(TouchPhase::Moved, (0.0, 8.0));
    p.finger(TouchPhase::Ended, (0.0, 8.0));
    assert_eq!(p.selected(), "alpha beta");
    let menu = p.menu().expect("a menu as it lifts");
    assert!(menu.has_selection() && !menu.editable() && menu.copyable() && menu.can_select_all());
    // Its line and the lower handle, inside the window.
    let b = menu.bounds();
    assert!(
        b.x.abs() < 1.0 && b.width > 40.0 && b.width < 120.0 && b.y >= 0.0 && b.bottom() < 44.0,
        "{b:?}"
    );
    assert!(p.s.read(|| p.field.focus.is_focused()));
}

#[test]
fn a_finger_that_moves_first_selects_nothing() {
    let mut p = plain("alpha beta gamma");
    p.finger(TouchPhase::Started, (55.0, 8.0));
    p.finger(TouchPhase::Moved, (55.0, 40.0));
    p.s.wait(HELD);
    p.s.settle().expect("held");
    p.finger(TouchPhase::Ended, (55.0, 40.0));
    assert_eq!((p.selected().as_str(), p.menu()), ("", None));
}

#[test]
fn the_menu_closes_once_its_selection_is_another() {
    let word = (55.0, 8.0);
    let closes = |what: &str, act: &dyn Fn(&mut Page)| {
        let mut p = plain("alpha beta gamma");
        p.open(word);
        act(&mut p);
        p.s.settle().expect("settled");
        assert_eq!(p.menu(), None, "{what}");
    };
    closes("typing", &|p| p.s.type_text("x"));
    closes("an arrow", &|p| p.s.press(NamedKey::ArrowLeft, Modifiers::default()));
    closes("a tap in it", &|p| {
        p.finger(TouchPhase::Started, (5.0, 8.0));
        p.finger(TouchPhase::Ended, (5.0, 8.0));
    });
    closes("focus elsewhere", &|p| {
        p.finger(TouchPhase::Started, (5.0, 70.0));
        p.finger(TouchPhase::Ended, (5.0, 70.0));
    });
    closes("another long press", &|p| p.hold(word));
    closes("the app's own write", &|p| {
        let field = p.field;
        p.s.act("write", move || field.set_text("new"));
    });
}

#[test]
fn select_all_keeps_the_menu_for_all_of_it() {
    let mut p = plain("alpha beta gamma");
    let menu = p.open((55.0, 8.0));
    p.s.act("select all", move || menu.select_all());
    p.s.settle().expect("settled");
    assert_eq!(p.selected(), "alpha beta gamma");
    let menu = p.menu().expect("still open");
    assert!(menu.has_selection() && !menu.can_select_all());
    assert!(menu.bounds().x.abs() < 1.0, "over all of it: {:?}", menu.bounds());
}

#[test]
fn a_scroll_of_what_the_input_is_in_puts_the_menu_away_until_it_rests() {
    let mut p = Page::new("alpha beta gamma", |page, input| {
        page.child(
            div()
                .height(100.0)
                .overflow_y(Overflow::Scroll)
                .child(input.multiline())
                .child(div().height(400.0)),
        )
    });
    p.open((55.0, 8.0));
    p.s.send(Input::PointerMoved { x: 100.0, y: 80.0 });
    p.s.settle().expect("settled");
    assert!(p.menu().is_some());
    // Still in sight, out of it, and back.
    for (dy, back) in [(6.0, true), (30.0, false), (-30.0, true)] {
        p.s.send(Input::Wheel { dx: 0.0, dy });
        p.s.settle().expect("settled");
        assert_eq!(p.menu(), None);
        p.s.wait(HELD);
        p.s.settle().expect("rested");
        assert_eq!(p.menu().is_some(), back, "scrolled by {dy}");
    }
}

#[test]
fn the_menu_follows_an_input_that_moves() {
    let top = Signal::new(0.0_f32);
    let mut p = Page::new("alpha beta gamma", move |page, input| {
        page.child(div().height(move || px(top.get()))).child(input.multiline())
    });
    let before = p.open((55.0, 8.0)).bounds();
    p.s.act("push it down", move || top.set(100.0));
    p.s.settle().expect("settled");
    let after = p.menu().expect("still open").bounds();
    assert!(
        (after.bottom() - before.bottom() - 100.0).abs() < 0.5 && (after.x - before.x).abs() < 0.5,
        "{before:?} {after:?}"
    );
}

#[test]
fn where_there_is_no_word_the_caret_goes_there() {
    for value in ["", "alpha\n\nbeta"] {
        let mut p = plain(value);
        let menu = p.open((30.0, if value.is_empty() { 8.0 } else { 28.0 }));
        assert!(!menu.has_selection() && menu.editable(), "{value:?}");
    }
}

#[test]
fn beside_and_below_the_text_there_is_no_word() {
    for at in [(185.0, 8.0), (30.0, 55.0)] {
        let mut p = plain("alpha beta");
        let menu = p.open(at);
        assert!(!menu.has_selection(), "{at:?} selected {:?}", p.selected());
    }
}

/// The held word is a range of the value it was held in: text the app puts
/// there meanwhile is not selected in its place.
#[test]
fn a_value_replaced_under_the_finger_ends_the_selection() {
    let mut p = read("alpha beta");
    p.hold((55.0, 8.0));
    assert_eq!(p.selected(), "beta");
    let field = p.field;
    p.s.act("write", move || {
        field.set_text("123456789012345");
        field.edit.update(|e| e.place(0, false));
    });
    p.s.settle().expect("settled");
    p.finger(TouchPhase::Moved, (60.0, 8.0));
    p.finger(TouchPhase::Ended, (60.0, 8.0));
    assert_eq!((p.selected().as_str(), p.menu()), ("", None));
}

#[test]
fn a_password_is_one_word_that_is_not_copied() {
    let mut p = Page::new("two words", |page, input| {
        page.child(input.input_type(InputType::Password))
    });
    let menu = p.open((10.0, 30.0));
    assert_eq!(p.selected(), "two words");
    assert!(menu.has_selection() && !menu.copyable() && menu.editable());
    // Nor is it given to the system.
    assert!(!menu.has_services());
    p.s.act("asked all the same", move || {
        menu.look_up();
        menu.share();
    });
    assert_eq!(p.s.take_services(), []);
}

#[test]
fn a_read_only_input_is_selected_but_not_edited() {
    let mut p = Page::new("alpha beta gamma", |page, input| {
        page.child(input.multiline().read_only(true))
    });
    let menu = p.open((55.0, 8.0));
    assert_eq!(p.selected(), "beta");
    assert!(menu.copyable() && !menu.editable());
    p.s.act("cut and paste", move || {
        menu.cut();
        menu.paste();
    });
    assert_eq!(p.s.read(|| p.field.text()), "alpha beta gamma");
}

#[test]
fn a_long_press_of_its_own_nearer_than_the_input_wins() {
    let ran = Rc::new(Cell::new(0));
    // On the input itself: its handler runs. Around it: the input selects.
    for (own, secondary) in [(true, false), (true, true), (false, false), (false, true)] {
        ran.set(0);
        let count = Rc::clone(&ran);
        let mut p = Page::new("alpha beta gamma", move |page, input| {
            let input = input.multiline().read_only(true);
            let count = Rc::clone(&count);
            let press = move |_: &gui::ClickEvent| count.set(count.get() + 1);
            match (own, secondary) {
                (true, false) => page.child(input.on_long_press(press)),
                (true, true) => page.child(input.on_secondary_click(press)),
                (false, false) => page.child(div().on_long_press(press).child(input)),
                (false, true) => page.child(div().on_secondary_click(press).child(input)),
            }
        });
        p.hold((55.0, 8.0));
        p.finger(TouchPhase::Ended, (55.0, 8.0));
        let expected = if own { (1, "") } else { (0, "beta") };
        assert_eq!(
            (ran.get(), p.selected().as_str()),
            expected,
            "own {own}, secondary {secondary}"
        );
    }
}

/// A phone's keyboard reads what it types into: the text with what is composed
/// in it, told again only as it changes.
#[test]
fn the_keyboard_is_told_the_text_it_types_into() {
    let mut p = plain("alpha ");
    assert_eq!(p.s.typed_into(), None, "nothing has the focus");
    p.finger(TouchPhase::Started, (150.0, 8.0));
    p.finger(TouchPhase::Ended, (150.0, 8.0));
    let told = |p: &mut Page| {
        let into = p.s.typed_into()?.field?;
        Some((into.text, into.selection, into.marked, into.secret))
    };
    assert_eq!(told(&mut p), Some(("alpha ".to_owned(), (6, 6), None, false)));
    assert_eq!(p.s.typed_into(), None, "as it was");
    p.s.send(Input::Ime(ImeEvent::Preedit(
        gui::Preedit::default().text("ni".to_owned()).cursor(Some((0, 2))),
    )));
    p.s.settle().expect("composing");
    assert_eq!(told(&mut p), Some(("alpha ni".to_owned(), (6, 8), Some((6, 8)), false)));
    let field = p.field;
    p.s.act("sent", move || field.set_text(""));
    p.s.settle().expect("cleared");
    assert_eq!(told(&mut p), Some((String::new(), (0, 0), None, false)));
}

/// What an input method composes takes the place of a selection, so a word
/// selected under it would go with the next commit.
#[test]
fn a_finger_held_while_composing_selects_no_word() {
    let mut p = plain("alpha beta gamma");
    p.finger(TouchPhase::Started, (150.0, 8.0));
    p.finger(TouchPhase::Ended, (150.0, 8.0));
    p.s.send(Input::Ime(ImeEvent::Preedit(
        gui::Preedit::default().text("ni".to_owned()).cursor(Some((2, 2))),
    )));
    p.s.settle().expect("composing");
    p.hold((10.0, 8.0));
    p.finger(TouchPhase::Ended, (10.0, 8.0));
    assert_eq!(p.menu(), None);
    p.s.send(Input::Ime(ImeEvent::Commit("N".to_owned())));
    p.s.settle().expect("committed");
    let field = p.field;
    let value = p.s.read(|| field.text());
    // The lift is a tap, which typed what was composed.
    assert_eq!(value.replacen('N', "", 1), "alpha beta gammani");
}

/// Failure class 3: the input goes while a finger is held on it, or while
/// its menu is open.
#[test]
fn an_input_that_goes_takes_its_menu_with_it() {
    for lifted in [false, true] {
        let shown = Signal::new(true);
        let there: Rc<Cell<Option<TextField>>> = Rc::default();
        let give = Rc::clone(&there);
        let mut p = Page::new("outer", move |page, _| {
            let give = Rc::clone(&give);
            page.child(gui::component::show(
                move || shown.get(),
                move || {
                    let field = TextField::new("alpha beta gamma");
                    give.set(Some(field));
                    text_input(&field).read_only(true).width(200.0).height(60.0)
                },
            ))
        });
        p.hold((55.0, 30.0));
        let field = there.get().expect("made");
        assert_eq!(p.s.read(|| field.edit.with(|e| e.selected_text().to_owned())), "beta");
        if lifted {
            p.finger(TouchPhase::Ended, (55.0, 30.0));
        }
        let menu = p.menu();
        assert_eq!(menu.is_some(), lifted);
        p.s.act("it goes", move || shown.set(false));
        p.s.settle().expect("settled");
        if !lifted {
            p.finger(TouchPhase::Moved, (90.0, 30.0));
            p.finger(TouchPhase::Ended, (90.0, 30.0));
        }
        assert_eq!(p.menu(), None);
        // A command kept from before does nothing.
        if let Some(menu) = menu {
            p.s.act("late", move || {
                menu.select_all();
                menu.paste();
                menu.cut();
            });
            p.s.settle().expect("settled");
        }
        assert_eq!(p.menu(), None);
    }
}

#[test]
fn a_held_finger_past_the_edge_scrolls_the_input() {
    let lines: Vec<String> = (0..40).map(|n| format!("line {n}")).collect();
    let mut p = read(&lines.join("\n"));
    p.hold((10.0, 8.0));
    p.finger(TouchPhase::Moved, (20.0, 110.0));
    let first = p.selected().len();
    for _ in 0..60 {
        p.s.wait(Duration::from_millis(16));
        p.s.settle().expect("settled");
    }
    let then = p.selected().len();
    assert!(then > first + 20, "{first} then {then}");
    p.finger(TouchPhase::Ended, (20.0, 110.0));
    p.s.wait(Duration::from_millis(200));
    p.s.settle().expect("settled");
    assert_eq!(p.selected().len(), then, "it stops as the finger lifts");
    let b = p.menu().expect("a menu").bounds();
    // Its handles hang out of it.
    assert!(b.y >= 0.0 && b.bottom() <= 74.5, "beside the input: {b:?}");
}

/// What the right click at `at` leaves selected, and its menu.
fn right_click(p: &mut Page, at: (f32, f32)) -> (String, TextMenu) {
    p.s.secondary_click(at.0, at.1);
    p.s.settle().expect("settled");
    let menu = p.menu().expect("a menu");
    (p.selected(), menu)
}

#[test]
fn a_right_click_selects_as_the_platforms_fields_do() {
    let apple = cfg!(target_os = "macos");
    let mut p = plain("alpha beta gamma");
    // Without focus: it takes it.
    let (selected, menu) = right_click(&mut p, (55.0, 8.0));
    assert_eq!(selected, if apple { "beta" } else { "" });
    assert!(p.s.read(|| p.field.focus.is_focused()));
    let line = menu.pointer().expect("opened by the pointer");
    assert!(
        (line.x - 55.0).abs() < 0.5 && line.y <= 8.0 && line.bottom() >= 8.0,
        "{line:?}"
    );
    // Inside the selection: kept, all of it.
    let field = p.field;
    p.s.act("select", move || {
        field.edit.update(|e| {
            e.place(0, false);
            e.place(10, true);
        })
    });
    p.s.settle().expect("settled");
    assert_eq!(p.menu(), None, "a menu is for one selection");
    assert_eq!(right_click(&mut p, (55.0, 8.0)).0, "alpha beta");
    // Outside it.
    p.s.act("close", move || menu.close());
    let (selected, _) = right_click(&mut p, (100.0, 8.0));
    assert_eq!(selected, if apple { "gamma" } else { "alpha beta" });
    // Beside the text: no word.
    let (selected, menu) = right_click(&mut p, (195.0, 50.0));
    assert_eq!(selected, if apple { "" } else { "alpha beta" });
    assert!(!apple || !menu.has_selection());
}

#[test]
fn a_right_clicks_commands_edit_and_close() {
    let mut p = plain("alpha beta gamma");
    let field = p.field;
    p.s.act("select", move || {
        field.focus.focus();
        field.edit.update(|e| {
            e.place(6, false);
            e.place(11, true);
        });
    });
    p.s.settle().expect("settled");
    let (_, menu) = right_click(&mut p, (55.0, 8.0));
    assert!(!menu.can_undo() && !menu.can_redo());
    p.s.act("delete", move || menu.delete());
    p.s.settle().expect("settled");
    assert_eq!((p.s.read(|| field.text()), p.menu()), ("alpha gamma".to_owned(), None));
    let (_, menu) = right_click(&mut p, (195.0, 50.0));
    assert!(menu.can_undo() && !menu.can_redo());
    p.s.act("undo", move || menu.undo());
    p.s.settle().expect("settled");
    assert_eq!(
        (p.s.read(|| field.text()), p.menu()),
        ("alpha beta gamma".to_owned(), None)
    );
    let (_, menu) = right_click(&mut p, (195.0, 50.0));
    assert!(menu.can_redo());
    p.s.act("all", move || menu.select_all());
    p.s.settle().expect("settled");
    assert_eq!((p.selected().as_str(), p.menu()), ("alpha beta gamma", None));
}

/// macOS's right click with one button. Its release is no click, and
/// elsewhere it is a click like any other.
#[test]
fn a_control_click_is_a_right_click_on_macos() {
    let apple = cfg!(target_os = "macos");
    let (clicks, menus) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (clicked, opened) = (Rc::clone(&clicks), Rc::clone(&menus));
    let mut p = Page::new("alpha beta gamma", move |page, input| {
        let (clicked, opened) = (Rc::clone(&clicked), Rc::clone(&opened));
        page.child(input.multiline()).child(
            div()
                .size(40.0)
                .on_click(move |_| clicked.set(clicked.get() + 1))
                .on_secondary_click(move |_| opened.set(opened.get() + 1)),
        )
    });
    let control = Modifiers::default().control(true);
    p.s.click_with(55.0, 8.0, control);
    p.s.settle().expect("settled");
    assert_eq!(p.menu().is_some(), apple);
    assert_eq!(p.selected(), if apple { "beta" } else { "" });
    let focused = p.s.read(|| p.field.focus.is_focused());
    assert!(focused, "the input has the focus");
    p.s.click_with(20.0, 80.0, control);
    p.s.settle().expect("settled");
    assert_eq!((clicks.get(), menus.get()), if apple { (0, 1) } else { (1, 0) });
}

/// A password's words are not told; a read-only value is not changed.
#[test]
fn a_right_click_minds_the_inputs_mode() {
    let mut p = Page::new("alpha beta gamma", |page, input| {
        page.child(input.input_type(InputType::Password))
    });
    let (selected, menu) = right_click(&mut p, (30.0, 30.0));
    assert_eq!(selected, "");
    assert!(!menu.copyable() && menu.editable());
    let mut p = Page::new("alpha beta gamma", |page, input| {
        page.child(input.multiline().read_only(true))
    });
    let (_, menu) = right_click(&mut p, (55.0, 8.0));
    p.s.act("late", move || menu.delete());
    assert_eq!(p.s.read(|| p.field.text()), "alpha beta gamma");
}

/// The input's own right click wins; one around it (cove's file row around
/// its rename field) does not.
#[test]
fn a_right_click_goes_to_the_input_before_what_is_around_it() {
    for own in [true, false] {
        let ran = Rc::new(Cell::new(0));
        let count = Rc::clone(&ran);
        let mut p = Page::new("alpha beta gamma", move |page, input| {
            let count = Rc::clone(&count);
            let press = move |_: &gui::ClickEvent| count.set(count.get() + 1);
            let input = input.multiline();
            if own {
                page.child(input.on_secondary_click(press))
            } else {
                page.child(div().on_secondary_click(press).child(input))
            }
        });
        p.s.secondary_click(55.0, 8.0);
        p.s.settle().expect("settled");
        assert_eq!(
            (ran.get(), p.menu().is_some()),
            if own { (1, false) } else { (0, true) }
        );
    }
}

/// Typing Vietnamese composes nearly always: what is composed is typed, once.
#[test]
fn a_right_click_types_what_is_composed() {
    let mut p = plain("alpha ");
    let field = p.field;
    p.s.act("focus", move || {
        field.focus.focus();
        field.edit.update(|e| e.place(6, false));
    });
    p.s.settle().expect("settled");
    p.s.send(Input::Ime(ImeEvent::Preedit(
        gui::Preedit::default().text("việt".to_owned()).cursor(Some((6, 6))),
    )));
    p.s.settle().expect("composing");
    let (selected, _) = right_click(&mut p, (50.0, 8.0));
    assert_eq!(p.s.read(|| field.text()), "alpha việt");
    assert_eq!(selected, if cfg!(target_os = "macos") { "việt" } else { "" });
}
