//! What the user types in, or moves the keyboard's focus to, scrolls into
//! view, as on a phone and in a Mac's window.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;

use gui::prelude::*;
use gui::window::Input;
use gui::{
    Key, KeyEvent, Modifiers, NamedKey, PointerKind, Scenario, ScrollHandle, TextField, TouchEvent, TouchPhase, div,
    text_input,
};

#[derive(Clone, Copy)]
struct Made {
    page: ScrollHandle,
    clip: ScrollHandle,
    low: TextField,
    long: TextField,
}

const LONG: &str =
    "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29\n30";

/// A page 300×600 over more: 500 px, an input 40 high at 500, a button at
/// 1040, a box that clips a button lower than itself, an input of 30 lines of
/// 20 px at 1200.
fn page() -> (Scenario, Made) {
    let got: Rc<Cell<Option<Made>>> = Rc::default();
    let give = Rc::clone(&got);
    let mut s = Scenario::measuring(
        move || {
            let give = Rc::clone(&give);
            gui::component::once::component(move || {
                let made = Made {
                    page: ScrollHandle::new(),
                    clip: ScrollHandle::new(),
                    low: TextField::new("low"),
                    long: TextField::new(LONG),
                };
                give.set(Some(made));
                let button = || div().width(100.0).height(40.0).focusable().on_click(|_| {});
                div()
                    .size(pct(100.0))
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&made.page)
                    .text_size(14.0)
                    .line_height(20.0)
                    .child(div().height(500.0))
                    .child(text_input(&made.low).width(300.0).height(40.0))
                    .child(div().height(500.0))
                    .child(button())
                    .child(
                        div()
                            .height(100.0)
                            .overflow_x(Overflow::Hidden)
                            .overflow_y(Overflow::Hidden)
                            .track_scroll(&made.clip)
                            .child(div().height(70.0))
                            .child(button()),
                    )
                    .child(div().height(20.0))
                    .child(text_input(&made.long).multiline().width(300.0).height(600.0))
                    .child(div().height(500.0))
            })
            .into_element()
        },
        300,
        600,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.settle().expect("a first frame");
    (s, got.get().expect("made"))
}

fn top(s: &mut Scenario, h: ScrollHandle) -> f32 {
    s.settle().expect("settled");
    s.read(|| h.offset().1)
}

fn tap(s: &mut Scenario, at: (f32, f32)) {
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        s.send(Input::Touch(TouchEvent::for_test(
            1,
            PointerKind::Touch,
            phase,
            at.0,
            at.1,
        )));
        s.settle().expect("settled");
    }
}

/// A phone's keyboard comes up over the lowest `height`.
fn keyboard(s: &mut Scenario, height: u16) {
    s.insets(None, f32::from(height));
    s.resize(300, 600_u32.saturating_sub(u32::from(height)))
        .expect("resized");
}

fn press(s: &mut Scenario, key: NamedKey) {
    s.press(key, Modifiers::default());
}

#[test]
fn the_keyboard_that_comes_up_leaves_the_field_in_view() {
    let (mut s, made) = page();
    tap(&mut s, (50.0, 520.0));
    assert_eq!(top(&mut s, made.page), 0.0, "in view already");
    keyboard(&mut s, 300);
    // The input ends at 540, and its focus ring a little lower.
    assert_eq!(top(&mut s, made.page), 244.0);
    // The user scrolls away and stays there.
    s.read(|| made.page.scroll_to((0.0, 0.0)));
    assert_eq!(top(&mut s, made.page), 0.0);
    // Until something is typed.
    let x = KeyEvent::for_test(Key::Character("x".into()), Some("x".to_owned()), Modifiers::default());
    s.send(Input::Key(x));
    assert!(top(&mut s, made.page) > 200.0);
}

#[test]
fn a_field_longer_than_the_page_shows_its_caret() {
    let (mut s, made) = page();
    s.read(|| made.page.scroll_to((0.0, 1000.0)));
    assert_eq!(top(&mut s, made.page), 1000.0);
    // On line 15, at 1480..1500.
    tap(&mut s, (5.0, 490.0));
    keyboard(&mut s, 300);
    let at = top(&mut s, made.page);
    assert!((1200.0..=1210.0).contains(&at), "the caret's line shows: {at}");
}

#[test]
fn tab_scrolls_to_what_it_reaches_and_never_in_a_box_that_only_clips() {
    let (mut s, made) = page();
    press(&mut s, NamedKey::Tab);
    assert_eq!(top(&mut s, made.page), 0.0, "the input is in view");
    press(&mut s, NamedKey::Tab);
    assert_eq!(top(&mut s, made.page), 484.0, "the button ends at 1080");
    press(&mut s, NamedKey::Tab);
    assert_eq!(top(&mut s, made.clip), 0.0);
    assert_eq!(s.read(|| made.low.text()), "low");
}

#[test]
fn a_mouse_press_on_a_field_that_shows_in_part_leaves_the_page_still() {
    let (mut s, made) = page();
    s.read(|| made.page.scroll_to((0.0, 520.0)));
    s.settle().expect("scrolled");
    s.send(Input::PointerMoved { x: 50.0, y: 10.0 });
    s.send(Input::MouseDown { x: 50.0, y: 10.0 });
    s.settle().expect("pressed");
    s.send(Input::MouseUp { x: 50.0, y: 10.0 });
    assert_eq!(top(&mut s, made.page), 520.0);
}
