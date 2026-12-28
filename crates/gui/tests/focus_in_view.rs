//! What the user types in, or moves the keyboard's focus to, scrolls into
//! view, as on a phone and in a Mac's window.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;

use gui::prelude::*;
use gui::window::Input;
use gui::{
    Computed, Key, KeyEvent, Modifiers, NamedKey, PointerKind, Scenario, ScrollHandle, ScrollLayout, Signal, TextField,
    TouchEvent, TouchPhase, div, text_input,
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

/// A page 300×600: `above` px, a box that takes 100 px once `grows` holds for
/// the page as laid out (so a pass later), a field or a button 40 high, and
/// 1000 px.
fn page_that_settles_late(above: f32, grows: fn(&ScrollLayout) -> bool, field: bool) -> (Scenario, ScrollHandle) {
    let got: Rc<Cell<Option<ScrollHandle>>> = Rc::default();
    let give = Rc::clone(&got);
    let mut s = Scenario::measuring(
        move || {
            let give = Rc::clone(&give);
            gui::component::once::component(move || {
                let page = ScrollHandle::new();
                give.set(Some(page));
                let grown = Computed::new(move || page.layout().is_some_and(|l| grows(&l)));
                let target = if field {
                    text_input(&TextField::new("")).width(300.0).height(40.0).into_element()
                } else {
                    div()
                        .named("target")
                        .height(40.0)
                        .focusable()
                        .on_click(|_| {})
                        .into_element()
                };
                div()
                    .size(pct(100.0))
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&page)
                    .child(div().height(above))
                    .child(div().height(move || if grown.get() { 100.0 } else { 0.0 }))
                    .child(target)
                    .child(div().height(1000.0))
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

const SHORTER: fn(&ScrollLayout) -> bool = |l| l.bounds.height < 600.0;

#[test]
fn a_field_scrolled_to_stays_in_view_when_a_later_pass_moves_it() {
    let (mut s, page) = page_that_settles_late(500.0, SHORTER, true);
    tap(&mut s, (50.0, 520.0));
    keyboard(&mut s, 300);
    // It ends at 640 once the box above it has grown, its ring at 644.
    assert_eq!(top(&mut s, page), 344.0);
}

#[test]
fn a_field_in_view_stays_there_when_a_later_pass_pushes_it_out() {
    let (mut s, page) = page_that_settles_late(220.0, SHORTER, true);
    tap(&mut s, (50.0, 240.0));
    keyboard(&mut s, 300);
    assert_eq!(top(&mut s, page), 64.0);
}

#[test]
fn a_button_tab_reaches_stays_in_view_when_a_later_pass_moves_it() {
    let (mut s, _) = page_that_settles_late(1000.0, |l| l.offset.1 > 0.0, false);
    press(&mut s, NamedKey::Tab);
    s.settle().expect("settled");
    // Read off the frame: the last pass scrolls, and a handle's offset is published a frame after that.
    let frame = s.last();
    let button = frame.walk().find(|n| n.name == Some("target")).expect("the button");
    let shown = gui::testing::window_bounds(frame, button);
    // With its ring, at the page's end.
    assert_eq!((shown.y, shown.bottom()), (556.0, 596.0));
}

/// What brought the field into view ends with its frame: scrolled away
/// after it, the field stays away, though the layout still changes.
#[test]
fn a_field_the_reader_scrolled_away_stays_away() {
    let (mut s, page) = page_that_settles_late(500.0, |l| l.bounds.height < 600.0 && l.offset.1 >= 1.0, true);
    tap(&mut s, (50.0, 520.0));
    keyboard(&mut s, 300);
    assert!(top(&mut s, page) > 200.0, "the field shows");
    s.hover(50.0, 100.0);
    s.wheel(-1000.0);
    // At the start the box above gives its 100 px back, in a later pass.
    assert_eq!(top(&mut s, page), 0.0);
}

/// A frame that runs out of passes, its layout changed by each, leaves
/// nothing for the frames after it.
#[test]
fn a_frame_out_of_passes_keeps_no_reason_to_scroll() {
    type Page = (ScrollHandle, Signal<bool>);
    let made: Rc<Cell<Option<Page>>> = Rc::default();
    let give = Rc::clone(&made);
    let mut s = Scenario::measuring(
        move || {
            let give = Rc::clone(&give);
            gui::component::once::component(move || {
                let (page, restless, grown) = (ScrollHandle::new(), Signal::new(false), Signal::new(0.0_f32));
                give.set(Some((page, restless)));
                gui::watch(
                    move || (page.layout(), restless.get()),
                    move |(_, on), _| {
                        if *on {
                            grown.update(|g| *g += 20.0);
                        }
                    },
                );
                div()
                    .size(pct(100.0))
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&page)
                    .child(div().height(500.0))
                    .child(div().height(move || grown.get()))
                    .child(text_input(&TextField::new("")).width(300.0).height(40.0))
                    .child(div().height(1000.0))
            })
            .into_element()
        },
        300,
        600,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("a first frame");
    let (page, restless) = made.get().expect("made");
    tap(&mut s, (50.0, 520.0));
    s.act("each layout changes the next", || restless.set(true));
    s.insets(None, 300.0);
    s.resize(300, 300).expect("resized");
    s.frame("one frame, out of passes").expect("a frame");
    s.act("it rests, and the reader is elsewhere", || {
        restless.set(false);
        page.scroll_to((0.0, 0.0));
    });
    assert_eq!(top(&mut s, page), 0.0);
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
