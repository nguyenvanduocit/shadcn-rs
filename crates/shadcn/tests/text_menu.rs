//! The right-click menu of a text input (`shadcn::text_menu_bar`), driven as its user does.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;

use gui::prelude::*;
use gui::{NamedKey, Scenario, TextField, div, text_input};

struct Page {
    s: Scenario,
    field: TextField,
    entered: Rc<Cell<u32>>,
}

/// A composer at the bottom of a 640×460 window, or at its top.
fn page(value: &'static str, bottom: bool) -> Page {
    page_of(value, bottom, false)
}

fn page_of(value: &'static str, bottom: bool, read_only: bool) -> Page {
    let got: Rc<Cell<Option<TextField>>> = Rc::default();
    let entered: Rc<Cell<u32>> = Rc::default();
    let (give, count) = (Rc::clone(&got), Rc::clone(&entered));
    let mut s = Scenario::measuring(
        move || {
            let (give, count) = (Rc::clone(&give), Rc::clone(&count));
            gui::component::once::component(move || {
                shadcn::install(shadcn::Theme::default(), shadcn::VEGA);
                let field = TextField::new(value);
                give.set(Some(field));
                let count = Rc::clone(&count);
                let input = text_input(&field)
                    .multiline()
                    .read_only(read_only)
                    .width(400.0)
                    .height(60.0)
                    .on_key_down(move |ev| {
                        let enter = ev.is(NamedKey::Enter);
                        if enter {
                            count.set(count.get().saturating_add(1));
                        }
                        enter
                    });
                div()
                    .size(pct(100.0))
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .justify_content(if bottom { Justify::End } else { Justify::Start })
                    .child(input)
                    .child(shadcn::text_menu_bar())
            })
            .into_element()
        },
        640,
        460,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("a first frame");
    let field = got.get().expect("made");
    Page { s, field, entered }
}

impl Page {
    fn right_click(&mut self, x: f32, y: f32) {
        self.s.secondary_click(x, y);
        self.s.settle().expect("settled");
    }

    fn key(&mut self, key: NamedKey) {
        self.s.press(key, gui::Modifiers::default());
        self.s.settle().expect("settled");
    }

    fn open(&mut self) -> bool {
        self.s.read(gui::text_menu).is_some()
    }

    fn focused(&mut self) -> bool {
        let field = self.field;
        self.s.read(move || field.focus.is_focused())
    }

    fn value(&mut self) -> String {
        let field = self.field;
        self.s.read(move || field.text())
    }

    /// The middle of what shows `text`.
    fn at(&self, text: &str) -> (f32, f32) {
        self.s.locate(text).expect("shown")
    }
}

#[test]
fn it_opens_below_the_line_or_above_it_with_no_room() {
    let mut p = page("alpha beta gamma", false);
    p.right_click(55.0, 8.0);
    let undo = p.at("Undo");
    assert!(undo.1 > 20.0, "below the line: {undo:?}");
    let mut p = page("alpha beta gamma", true);
    p.right_click(55.0, 408.0);
    let all = p.at("Select all");
    assert!(all.1 < 396.0, "above the line: {all:?}");
    assert!(p.focused(), "the input keeps its focus");
}

#[test]
fn the_keys_are_the_menus_while_it_is_open() {
    let mut p = page("alpha beta gamma", false);
    p.right_click(395.0, 50.0);
    // Undo to Delete are off: the first arrow is on Paste, the next on Select all, and it stops there.
    p.key(NamedKey::ArrowDown);
    p.key(NamedKey::ArrowDown);
    p.key(NamedKey::ArrowDown);
    p.key(NamedKey::Enter);
    assert!(!p.open());
    assert_eq!(p.entered.get(), 0, "Enter picked, the composer sent nothing");
    let field = p.field;
    assert_eq!(
        p.s.read(move || field.edit.with(|e| e.selected_text().to_owned())),
        "alpha beta gamma"
    );
    p.key(NamedKey::Enter);
    assert_eq!(p.entered.get(), 1, "and has its keys back");
}

#[test]
fn a_press_picks_a_row_or_closes_it() {
    let mut p = page("alpha beta gamma", false);
    let field = p.field;
    p.s.act("select", move || {
        field.focus.focus();
        field.edit.update(|e| {
            e.place(6, false);
            e.place(11, true);
        });
    });
    p.s.settle().expect("settled");
    p.right_click(55.0, 8.0);
    let at = p.at("Undo");
    p.s.click(at.0, at.1);
    p.s.settle().expect("settled");
    assert!(p.open(), "a row that is off does nothing");
    let at = p.at("Delete");
    p.s.click(at.0, at.1);
    p.s.settle().expect("settled");
    assert_eq!(
        (p.value().as_str(), p.open(), p.focused()),
        ("alpha gamma", false, true)
    );
    // Outside: it closes, and the input under the press is not pressed.
    p.right_click(395.0, 50.0);
    let before = p.s.read(move || field.edit.with(|e| e.caret));
    p.s.click(5.0, 8.0);
    p.s.settle().expect("settled");
    assert!(!p.open() && p.focused());
    assert_eq!(p.s.read(move || field.edit.with(|e| e.caret)), before);
    p.right_click(395.0, 50.0);
    p.key(NamedKey::Escape);
    assert!(!p.open() && p.focused());
}

#[test]
fn text_that_is_only_read_has_copy_and_select_all_alone() {
    let mut p = page_of("alpha beta gamma", false, true);
    p.right_click(55.0, 8.0);
    for edit in ["Undo", "Redo", "Cut", "Paste", "Delete"] {
        assert!(p.s.locate(edit).is_err(), "{edit} is not for it");
    }
    assert!(p.at("Copy").1 < p.at("Select all").1);
    // Copy, then Select all.
    p.key(NamedKey::ArrowDown);
    p.key(NamedKey::ArrowDown);
    p.key(NamedKey::Enter);
    let field = p.field;
    assert_eq!(
        p.s.read(move || field.edit.with(|e| e.selected_text().to_owned())),
        "alpha beta gamma"
    );
}
