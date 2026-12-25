//! The right-click menu of a text input (`shadcn::text_menu_bar`), driven as its user does.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;

use gui::prelude::*;
#[cfg(any(target_os = "macos", target_os = "ios"))]
use gui::services::Service;
use gui::window::Input;
use gui::{
    NamedKey, PointerKind, Scenario, SelectionArea, TextAction, TextField, TouchEvent, TouchPhase, div, text,
    text_input,
};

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
fn text_that_is_only_read_has_no_edits() {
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

#[test]
fn a_tap_at_the_caret_has_select_on_its_bar() {
    let mut p = page("alpha beta gamma", true);
    let y = p.at("alpha beta gamma").1;
    let tap = |p: &mut Page, x: f32, y: f32| {
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            p.s.send(Input::Touch(TouchEvent::for_test(1, PointerKind::Touch, phase, x, y)));
            p.s.settle().expect("settled");
        }
        // Past the time two taps are one, and what opens has opened.
        p.s.wait(std::time::Duration::from_millis(800));
        p.s.settle().expect("settled");
    };
    tap(&mut p, 55.0, y);
    assert!(!p.open(), "the first tap brings the caret alone");
    tap(&mut p, 55.0, y);
    picture(&mut p.s, "caret-bar.png");
    let at = p.at("Select");
    assert!(p.at("Paste").0 < at.0 && at.0 < p.at("Select all").0);
    tap(&mut p, at.0, at.1);
    let field = p.field;
    assert_eq!(
        p.s.read(move || field.edit.with(|e| e.selected_text().to_owned())),
        "beta"
    );
    // The bar is for the word now.
    picture(&mut p.s, "select-bar.png");
    assert!(p.at("Cut").0 < p.at("Copy").0 && p.s.locate("Select").is_err());
}

/// A reply that is no input, 340 wide, in a phone's window; what its app's
/// commands were run for.
fn reply() -> (Scenario, Rc<Cell<Option<&'static str>>>) {
    let ran: Rc<Cell<Option<&'static str>>> = Rc::default();
    let ask = Rc::clone(&ran);
    let mut s = Scenario::measuring(
        move || {
            let ask = Rc::clone(&ask);
            gui::component::once::component(move || {
                shadcn::install(shadcn::Theme::default(), shadcn::VEGA);
                let area = SelectionArea::new();
                let ask = Rc::clone(&ask);
                area.actions(move |_| {
                    ["Add to chat", "Ask in side chat", "Ask in fork"]
                        .map(|label| {
                            let ask = Rc::clone(&ask);
                            TextAction::new(label, move || ask.set(Some(label)))
                        })
                        .into()
                });
                div()
                    .size(pct(100.0))
                    .padding(25.0)
                    .padding_top(160.0)
                    .background(gui::Color::hex(0x00ff_ffff))
                    .child(div().selection_area(&area).child(text("alpha beta gamma delta")))
                    .child(shadcn::text_menu_bar())
            })
            .into_element()
        },
        390,
        400,
        2.0,
    )
    .expect("a scenario");
    s.settle().expect("a first frame");
    (s, ran)
}

/// Save what shows to `SELECTION_SHOTS`, once what opens has opened.
fn picture(s: &mut Scenario, name: &str) {
    s.settle().expect("settled");
    s.wait(std::time::Duration::from_millis(400));
    s.settle().expect("settled");
    if let Some(dir) = std::env::var_os("SELECTION_SHOTS") {
        let shot = s.shot(false).expect("a picture");
        shot.save_png(std::path::PathBuf::from(dir).join(name)).expect("saved");
    }
}

#[test]
fn the_bar_over_an_areas_text_has_the_apps_commands_too() {
    let (mut s, ran) = reply();
    let y = s.locate("alpha beta gamma delta").expect("shown").1;
    let finger = |s: &mut Scenario, phase| {
        s.send(Input::Touch(TouchEvent::for_test(
            1,
            PointerKind::Touch,
            phase,
            90.0,
            y,
        )));
        s.settle().expect("settled");
    };
    finger(&mut s, TouchPhase::Started);
    s.wait(std::time::Duration::from_millis(800));
    s.settle().expect("held");
    finger(&mut s, TouchPhase::Ended);
    picture(&mut s, "area-bar.png");
    for label in ["Copy", "Select all", "Add to chat", "Ask in side chat", "Ask in fork"] {
        let at = s.locate(label).expect("on the bar");
        assert!(at.0 > 0.0 && at.0 < 390.0 && at.1 < y, "{label}: {at:?}");
    }
    assert!(s.locate("Cut").is_err() && s.locate("Paste").is_err());
    // A finger down on a button shows, and its lift there runs it.
    let at = s.locate("Ask in side chat").expect("on the bar");
    let finger_at = |s: &mut Scenario, phase| {
        s.send(Input::Touch(TouchEvent::for_test(
            2,
            PointerKind::Touch,
            phase,
            at.0,
            at.1,
        )));
        s.settle().expect("settled");
    };
    let before = s.shot(false).expect("a picture");
    finger_at(&mut s, TouchPhase::Started);
    picture(&mut s, "area-bar-pressed.png");
    assert!(s.shot(false).expect("a picture") != before, "the press shows");
    finger_at(&mut s, TouchPhase::Ended);
    assert_eq!(ran.get(), Some("Ask in side chat"));
    assert!(s.read(gui::text_menu).is_none());
}

/// The clock is over the top 130: the bar has no room above the words, which
/// start at 160, and goes below them.
#[test]
fn the_bar_keeps_out_of_the_status_bar() {
    let (mut s, _) = reply();
    let y = s.locate("alpha beta gamma delta").expect("shown").1;
    let mut bar_with = |top: f32| {
        s.insets(
            Some(gui::Edges {
                top,
                ..gui::Edges::default()
            }),
            0.0,
        );
        s.settle().expect("settled");
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            s.send(Input::Touch(TouchEvent::for_test(
                1,
                PointerKind::Touch,
                phase,
                90.0,
                y,
            )));
            s.settle().expect("settled");
            if phase == TouchPhase::Started {
                s.wait(std::time::Duration::from_millis(800));
                s.settle().expect("held");
            }
        }
        picture(&mut s, "area-bar-safe.png");
        s.locate("Copy").expect("on the bar").1
    };
    assert!(bar_with(0.0) < y);
    assert!(bar_with(130.0) > y);
}

#[test]
fn a_right_click_on_an_areas_text_has_copy_and_select_all_alone() {
    let (mut s, _) = reply();
    let y = s.locate("alpha beta gamma delta").expect("shown").1;
    s.secondary_click(90.0, y);
    picture(&mut s, "area-menu.png");
    assert!(s.locate("Copy").expect("a row").1 < s.locate("Select all").expect("a row").1);
    assert!(s.locate("Cut").is_err() && s.locate("Add to chat").is_err());
    s.press(NamedKey::Escape, gui::Modifiers::default());
    s.settle().expect("settled");
    assert!(s.read(gui::text_menu).is_none());
}

/// What the system was asked for, and with which text.
#[cfg(any(target_os = "macos", target_os = "ios"))]
fn asked(s: &mut Scenario) -> Vec<(Service, String)> {
    s.take_services().into_iter().map(|a| (a.service, a.text)).collect()
}

#[test]
#[cfg(any(target_os = "macos", target_os = "ios"))]
fn the_menu_has_the_system_look_up_and_share_what_is_selected() {
    let mut p = page("alpha beta gamma", true);
    let y = p.at("alpha beta gamma").1;
    for (label, service) in [("Look up", Service::LookUp), ("Share…", Service::Share)] {
        p.right_click(55.0, y);
        picture(&mut p.s, "input-menu.png");
        let at = p.at(label);
        assert!(p.at("Select all").1 < at.1, "the last of the menu");
        p.s.click(at.0, at.1);
        p.s.settle().expect("settled");
        assert!(!p.open() && p.focused(), "it closes, and the input keeps the focus");
        let asks = p.s.take_services();
        assert_eq!(asks.len(), 1, "asked once");
        let ask = asks.first().expect("asked");
        assert_eq!((ask.service, ask.text.as_str()), (service, "beta"));
        assert!(
            ask.at.x < 55.0 && ask.at.x + ask.at.width > 55.0 && ask.at.height > 10.0,
            "over the word: {:?}",
            ask.at
        );
    }
    // Nothing selected, and nothing to give: the rows are there and do nothing.
    let mut p = page("", true);
    p.right_click(55.0, 440.0);
    let at = p.at("Look up");
    p.s.click(at.0, at.1);
    p.s.settle().expect("settled");
    assert_eq!(asked(&mut p.s), []);
}

#[test]
#[cfg(any(target_os = "macos", target_os = "ios"))]
fn the_bar_over_an_areas_text_ends_with_look_up_and_share() {
    let (mut s, _) = reply();
    let y = s.locate("alpha beta gamma delta").expect("shown").1;
    let finger = |s: &mut Scenario, phase, (x, y)| {
        s.send(Input::Touch(TouchEvent::for_test(1, PointerKind::Touch, phase, x, y)));
        s.settle().expect("settled");
    };
    finger(&mut s, TouchPhase::Started, (90.0, y));
    s.wait(std::time::Duration::from_millis(800));
    s.settle().expect("held");
    finger(&mut s, TouchPhase::Ended, (90.0, y));
    picture(&mut s, "area-bar-services.png");
    let place = |s: &Scenario, label| s.locate(label).expect("on the bar");
    let (last, look, share) = (place(&s, "Ask in fork"), place(&s, "Look up"), place(&s, "Share…"));
    let after = |a: (f32, f32), b: (f32, f32)| b.1 > a.1 + 1.0 || ((b.1 - a.1).abs() < 1.0 && b.0 > a.0);
    assert!(after(last, look) && after(look, share), "{last:?} {look:?} {share:?}");
    finger(&mut s, TouchPhase::Started, look);
    finger(&mut s, TouchPhase::Ended, look);
    assert_eq!(asked(&mut s), [(Service::LookUp, "beta".to_owned())]);
}

/// An input's bar stays on one line: neither is on it.
#[test]
fn the_bar_over_an_input_has_neither_look_up_nor_share() {
    let mut p = page("alpha beta gamma", true);
    let y = p.at("alpha beta gamma").1;
    for _ in 0..2 {
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            p.s.send(Input::Touch(TouchEvent::for_test(
                1,
                PointerKind::Touch,
                phase,
                55.0,
                y,
            )));
            p.s.settle().expect("settled");
        }
    }
    p.s.wait(std::time::Duration::from_millis(800));
    p.s.settle().expect("settled");
    assert!(p.at("Copy").0 > 0.0, "two taps select, and the bar is up");
    assert!(p.s.locate("Look up").is_err() && p.s.locate("Share…").is_err());
}
