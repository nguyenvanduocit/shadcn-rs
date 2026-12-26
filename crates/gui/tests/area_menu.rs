//! The menu of text selected in an area (ADR-0059): a right click and a held
//! finger, driven as their user does. Copy is not run: it would write the
//! clipboard of whoever runs this.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gui::prelude::*;
use gui::window::Input;
use gui::{
    PointerKind, Scenario, SelectionArea, SelectionGroup, TextAction, TextMenu, TouchEvent, TouchPhase, div, text,
    text_menu,
};

/// Longer than a press is held to be long.
const HELD: Duration = Duration::from_millis(800);
const APPLE: bool = cfg!(any(target_os = "macos", target_os = "ios"));

struct Page {
    s: Scenario,
    area: SelectionArea,
    /// Right clicks what is around the area got.
    around: Rc<Cell<u32>>,
    /// What the app's command was run for.
    asked: Rc<RefCell<Vec<String>>>,
}

/// A chat 100 tall that scrolls: a message of two paragraphs, a button, a
/// second message, and room below.
fn page() -> Page {
    let got: Rc<Cell<Option<SelectionArea>>> = Rc::default();
    let around: Rc<Cell<u32>> = Rc::default();
    let asked: Rc<RefCell<Vec<String>>> = Rc::default();
    let (give, clicked, ran) = (Rc::clone(&got), Rc::clone(&around), Rc::clone(&asked));
    let mut s = Scenario::measuring(
        move || {
            let (give, clicked, ran) = (Rc::clone(&give), Rc::clone(&clicked), Rc::clone(&ran));
            gui::component::once::component(move || {
                let area = SelectionArea::new();
                give.set(Some(area));
                let ran = Rc::clone(&ran);
                area.actions(move |selected| {
                    let (ran, text) = (Rc::clone(&ran), selected.text.clone());
                    vec![TextAction::new("Quote", move || ran.borrow_mut().push(text.clone()))]
                });
                let clicked = Rc::clone(&clicked);
                let first = div()
                    .selection_group(SelectionGroup::new(1_u64))
                    .child(text("alpha beta gamma"))
                    .child(text("second line"));
                let list = div()
                    .width(300.0)
                    .height(100.0)
                    .overflow(Overflow::Scroll)
                    .on_secondary_click(move |_| clicked.set(clicked.get().saturating_add(1)))
                    .child(
                        div()
                            .selection_area(&area)
                            .child(first)
                            .child(div().focusable().on_click(|_| {}).child(text("Button")))
                            .child(
                                div()
                                    .selection_group(SelectionGroup::new(2_u64))
                                    .child(text("other message")),
                            )
                            .child(div().height(200.0)),
                    );
                div().child(list)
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
    let area = got.get().expect("made");
    Page { s, area, around, asked }
}

impl Page {
    fn line(&self, text: &str) -> f32 {
        self.s.locate(text).expect("shown").1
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

    fn hold(&mut self, at: (f32, f32)) {
        self.finger(TouchPhase::Started, at);
        self.s.wait(HELD);
        self.s.settle().expect("held");
    }

    /// A quick swipe up by `by`: its first move only passes the slop.
    fn swipe(&mut self, from: (f32, f32), by: f32) {
        self.finger(TouchPhase::Started, from);
        self.finger(TouchPhase::Moved, (from.0, from.1 - by / 2.0));
        self.finger(TouchPhase::Moved, (from.0, from.1 - by));
        self.finger(TouchPhase::Ended, (from.0, from.1 - by));
    }

    fn right_click(&mut self, x: f32, y: f32) {
        self.s.secondary_click(x, y);
        self.s.settle().expect("settled");
    }

    fn selected(&self) -> Option<String> {
        self.area.selected().map(|s| s.text)
    }

    fn menu(&mut self) -> Option<TextMenu> {
        self.s.read(text_menu)
    }
}

#[test]
fn a_right_click_selects_the_word_and_offers_copy_and_select_all() {
    let mut p = page();
    let y = p.line("alpha beta gamma");
    p.right_click(55.0, y);
    let menu = p.menu().expect("a menu");
    assert_eq!(p.selected().as_deref(), APPLE.then_some("beta"));
    assert!(!menu.editable() && !menu.can_undo() && menu.copyable() && menu.can_select_all());
    assert_eq!(menu.has_selection(), APPLE);
    let at = menu.pointer().expect("a right click has a place");
    assert!(at.x == 55.0 && at.height > 0.0 && at.width == 0.0, "{at:?}");
    p.s.act("Select all", move || menu.select_all());
    p.s.settle().expect("settled");
    assert_eq!(p.selected().as_deref(), Some("alpha beta gamma\n\nsecond line"));
    assert!(p.menu().is_none(), "each command closes it");
    // Inside what is selected it stays.
    p.right_click(20.0, p.line("second line"));
    assert_eq!(p.selected().as_deref(), Some("alpha beta gamma\n\nsecond line"));
    let menu = p.menu().expect("a menu");
    assert!(menu.has_selection() && !menu.can_select_all());
    // The whole of it is shared, from beside the line that was pressed.
    p.s.act("share", move || menu.share());
    let asked = p.s.take_services();
    assert_eq!(
        (asked.len(), menu.has_services()),
        if APPLE { (1, true) } else { (1, false) }
    );
    let asked = asked.first().expect("asked");
    assert_eq!(asked.text, "alpha beta gamma\n\nsecond line");
    assert_eq!(Some(asked.at), menu.pointer());
    assert!(p.menu().is_none());
    // Beside the text there is no word, and what is around has not heard one.
    p.right_click(290.0, y);
    if APPLE {
        assert_eq!(p.selected(), None);
    }
    assert!(p.menu().is_some_and(|m| m.can_select_all()));
    assert_eq!(p.around.get(), 0);
}

#[test]
fn a_right_click_on_a_control_is_what_is_arounds() {
    let mut p = page();
    let (x, y) = p.s.locate("Button").expect("shown");
    p.right_click(x, y);
    assert!(p.menu().is_none());
    assert_eq!(p.around.get(), 1);
}

#[test]
fn a_held_finger_selects_a_word_extends_from_it_and_opens_the_bar() {
    let mut p = page();
    let (first, other) = (p.line("alpha beta gamma"), p.line("other message"));
    p.finger(TouchPhase::Started, (55.0, first));
    assert_eq!(p.selected(), None);
    p.s.wait(HELD);
    p.s.settle().expect("held");
    assert_eq!(p.selected().as_deref(), Some("beta"));
    assert!(p.menu().is_none(), "no menu under the finger");
    p.finger(TouchPhase::Moved, (0.0, first));
    assert_eq!(p.selected().as_deref(), Some("alpha beta"), "the word stays whole");
    p.finger(TouchPhase::Moved, (290.0, other));
    let all = "beta gamma\n\nsecond line\n\nother message";
    assert_eq!(p.selected().as_deref(), Some(all));
    p.finger(TouchPhase::Ended, (290.0, other));
    let menu = p.menu().expect("the bar, as it lifts");
    assert!(menu.pointer().is_none() && menu.has_selection());
    let b = menu.bounds();
    assert!(b.y < first && b.bottom() > other, "over all of it: {b:?}");
    let quote = menu.actions();
    assert_eq!(
        quote.iter().map(|a| a.label().to_string()).collect::<Vec<_>>(),
        ["Quote"]
    );
    p.s.act("Quote", move || {
        if let Some(a) = quote.first() {
            menu.act(a);
        }
    });
    assert_eq!(*p.asked.borrow(), [all]);
    assert!(p.menu().is_none());
}

#[test]
fn select_all_keeps_the_bar_for_all_of_it_and_a_tap_clears() {
    let mut p = page();
    let y = p.line("alpha beta gamma");
    p.hold((55.0, y));
    p.finger(TouchPhase::Ended, (55.0, y));
    let menu = p.menu().expect("a bar");
    let word = menu.bounds();
    // A line and the handles at its ends.
    assert!(word.x > 20.0 && word.width < 60.0 && word.height < 50.0, "{word:?}");
    p.s.act("Select all", move || menu.select_all());
    p.s.settle().expect("settled");
    assert_eq!(p.selected().as_deref(), Some("alpha beta gamma\n\nsecond line"));
    let menu = p.menu().expect("the bar stays");
    assert!(!menu.can_select_all() && menu.bounds().height > word.height);
    // Off the button's reach too, whose tap this would be.
    p.finger(TouchPhase::Started, (200.0, 95.0));
    p.finger(TouchPhase::Ended, (200.0, 95.0));
    assert_eq!(p.selected(), None);
    assert!(p.menu().is_none());
}

#[test]
fn a_finger_that_moves_first_scrolls_and_the_bar_waits_a_scroll_out() {
    let mut p = page();
    let y = p.line("other message");
    p.swipe((55.0, 90.0), 40.0);
    assert_eq!(p.selected(), None);
    let now = p.line("other message");
    assert!(now < y, "it scrolled: {y} to {now}");
    p.hold((20.0, now));
    p.finger(TouchPhase::Ended, (20.0, now));
    assert_eq!(p.selected().as_deref(), Some("other"));
    assert!(p.menu().is_some());
    p.swipe((150.0, 90.0), 40.0);
    assert!(p.menu().is_none(), "the text moved from under the bar");
    assert_eq!(p.selected().as_deref(), Some("other"), "and is selected still");
    p.s.wait(HELD);
    p.s.settle().expect("rested");
    assert!(p.menu().is_some(), "it comes back once the scroll rests");
}

#[test]
fn the_bar_is_away_while_its_words_are_out_of_sight() {
    let mut p = page();
    let y = p.line("alpha beta gamma");
    p.hold((20.0, y));
    p.finger(TouchPhase::Ended, (20.0, y));
    assert!(p.menu().is_some());
    let rest = |p: &mut Page| {
        p.s.wait(HELD);
        p.s.settle().expect("rested");
        p.menu()
    };
    p.swipe((150.0, 90.0), 80.0);
    assert!(p.line("alpha beta gamma") < -10.0, "scrolled out of the list");
    assert_eq!(rest(&mut p), None);
    assert_eq!(p.selected().as_deref(), Some("alpha"), "it is selected still");
    p.swipe((150.0, 10.0), -80.0);
    let back = rest(&mut p).expect("back with its words").bounds();
    assert!(back.y < y && back.bottom() > y, "{back:?} on {y}");
    // What the system draws over them hides them as well.
    let insets = |p: &mut Page, top: f32| {
        p.s.insets(
            Some(gui::Edges {
                top,
                ..gui::Edges::default()
            }),
            0.0,
        );
        p.s.settle().expect("settled");
    };
    insets(&mut p, 50.0);
    assert_eq!(p.menu(), None);
    insets(&mut p, 0.0);
    assert!(rest(&mut p).is_some());
}

#[test]
fn a_mouse_drag_opens_the_apps_own_commands() {
    let mut p = page();
    let y = p.line("alpha beta gamma");
    p.s.drag((0.0, y), (290.0, y));
    p.s.settle().expect("settled");
    assert_eq!(p.selected().as_deref(), Some("alpha beta gamma"));
    let menu = p.menu().expect("a bar");
    assert!(menu.by_mouse() && menu.pointer().is_none());
    assert_eq!(menu.actions().len(), 1);
    // A press closes it, and a click that selects nothing opens none.
    p.s.click(20.0, p.line("second line"));
    p.s.settle().expect("settled");
    assert_eq!(p.selected(), None);
    assert!(p.menu().is_none());
}
