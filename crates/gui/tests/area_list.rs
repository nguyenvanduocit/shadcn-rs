//! Text selected in a list that keeps only the rows in view (ADR-0059): the
//! rows from one end of the selection to the other stay, and a drag held past
//! the edge scrolls to more.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gui::list::{ListState, virtual_each};
use gui::prelude::*;
use gui::window::Input;
use gui::{Modifiers, PointerKind, Scenario, SelectionArea, SelectionGroup, Signal, TouchEvent, TouchPhase, div, text};

/// A frame of a drag held still.
const FRAME: Duration = Duration::from_millis(16);

struct Page {
    s: Scenario,
    area: SelectionArea,
    list: ListState,
    /// The number of the first message: messages before it come in above.
    first: Signal<u64>,
}

type Made = (SelectionArea, ListState, Signal<u64>);

/// Messages 1000 to 1499, one a row, in a list 200 tall under a bar 50 tall.
fn page() -> Page {
    let got: Rc<Cell<Option<Made>>> = Rc::default();
    let give = Rc::clone(&got);
    let mut s = Scenario::measuring(
        move || {
            let give = Rc::clone(&give);
            gui::component::once::component(move || {
                let (area, list, first) = (SelectionArea::new(), ListState::new(20.0), Signal::new(1000_u64));
                give.set(Some((area, list, first)));
                let rows = virtual_each(
                    &list,
                    move || 1500_u64.saturating_sub(first.get()),
                    move |row| first.get().saturating_add(row),
                    move |row| {
                        let n = first.get_untracked().saturating_add(row.index_untracked());
                        div()
                            .selection_group(SelectionGroup::new(n))
                            .child(text(format!("message {n}")))
                    },
                );
                div()
                    .child(div().height(50.0).child(text("a bar")))
                    .child(rows.height(200.0).selection_area(&area))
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
    let (area, list, first) = got.get().expect("made");
    Page { s, area, list, first }
}

/// The messages `from..=to` as they are copied.
fn messages(from: u64, to: u64) -> String {
    (from..=to)
        .map(|n| format!("message {n}"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

impl Page {
    fn line(&self, n: u64) -> f32 {
        self.s.locate(&format!("message {n}")).expect("shown").1
    }

    /// The first and the last message selected; every one between them is.
    fn ends(&mut self) -> (u64, u64) {
        self.s.settle().expect("settled");
        let selected = self.area.selected().expect("selected");
        let (from, to) = (selected.groups.first(), selected.groups.last());
        let (from, to) = (*from.expect("a message"), *to.expect("a message"));
        assert_eq!(selected.text, messages(from, to), "all of them, in order");
        (from, to)
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.s.wait(FRAME);
            self.s.settle().expect("settled");
        }
    }
}

#[test]
fn a_drag_held_past_the_edge_scrolls_and_all_of_it_stays_selected() {
    let mut p = page();
    let y = p.line(1002);
    p.s.send(Input::PointerMoved { x: 0.0, y });
    p.s.send(Input::MouseDown { x: 0.0, y });
    p.s.send(Input::PointerMoved { x: 390.0, y: 290.0 });
    p.frames(30);
    let (from, reached) = p.ends();
    assert_eq!(from, 1002);
    assert!(reached > 1015, "it scrolled while held: to {reached}");
    assert!(p.s.locate("message 1002").is_ok(), "the row it started in is kept");
    p.s.send(Input::MouseUp { x: 390.0, y: 290.0 });
    let (_, to) = p.ends();
    // Far below, then back: the same is selected.
    let list = p.list;
    p.s.act("jump", move || list.scroll_to_row(400));
    assert_eq!(p.ends(), (1002, to));
    p.s.act("back", move || list.scroll_to_row(0));
    assert_eq!(p.ends(), (1002, to));
    p.s.click(10.0, 20.0);
    p.s.settle().expect("settled");
    assert_eq!(p.area.selected(), None);
    assert_eq!(p.list.pinned(), [0_u64; 0], "and no row is kept for it");
}

#[test]
fn shift_extends_over_rows_never_built() {
    let mut p = page();
    let y = p.line(1003);
    p.s.click(0.0, y);
    let list = p.list;
    p.s.act("jump", move || list.scroll_to_row(100));
    p.s.settle().expect("settled");
    let mut shift = Modifiers::default();
    shift.shift = true;
    p.s.click_with(390.0, p.line(1102), shift);
    assert_eq!(p.ends(), (1003, 1102));
}

#[test]
fn messages_that_come_in_above_move_no_end() {
    let mut p = page();
    let (a, b) = (p.line(1002), p.line(1004));
    p.s.drag((0.0, a), (390.0, b));
    assert_eq!(p.ends(), (1002, 1004));
    let (list, first) = (p.list, p.first);
    p.s.act("jump", move || list.scroll_to_row(300));
    p.s.act("earlier messages", move || {
        first.set(200);
        list.splice(0, 0, 800);
    });
    assert_eq!(p.ends(), (1002, 1004));
    assert_eq!(p.list.pinned(), [802, 803, 804]);
}

#[test]
fn a_held_finger_past_the_edge_scrolls_too() {
    let mut p = page();
    let y = p.line(1005);
    let finger = |p: &mut Page, phase, x, y| {
        p.s.send(Input::Touch(TouchEvent::for_test(1, PointerKind::Touch, phase, x, y)));
        p.s.settle().expect("settled");
    };
    finger(&mut p, TouchPhase::Started, 10.0, y);
    p.s.wait(Duration::from_millis(800));
    p.s.settle().expect("held");
    finger(&mut p, TouchPhase::Moved, 390.0, 280.0);
    p.frames(30);
    let (from, reached) = p.ends();
    assert!(from == 1005 && reached > 1015, "{from} to {reached}");
    finger(&mut p, TouchPhase::Ended, 390.0, 280.0);
    let menu = p.s.read(gui::text_menu).expect("a bar");
    // The list shows 50 to 250, and the handles stand a little over its edge.
    let b = menu.bounds();
    assert!(b.y >= 35.0 && b.bottom() <= 265.0, "over the part in sight: {b:?}");
}

#[test]
fn the_bar_is_back_with_rows_built_again() {
    let mut p = page();
    let y = p.line(1003);
    let finger = |p: &mut Page, phase| {
        p.s.send(Input::Touch(TouchEvent::for_test(
            1,
            PointerKind::Touch,
            phase,
            10.0,
            y,
        )));
        p.s.settle().expect("settled");
    };
    finger(&mut p, TouchPhase::Started);
    p.s.wait(Duration::from_millis(800));
    p.s.settle().expect("held");
    finger(&mut p, TouchPhase::Ended);
    assert!(p.s.read(gui::text_menu).is_some());
    let list = p.list;
    for (row, open) in [(300, false), (0, true)] {
        p.s.act("jump", move || list.scroll_to_row(row));
        p.s.wait(Duration::from_millis(800));
        p.s.settle().expect("rested");
        assert_eq!(p.s.read(gui::text_menu).is_some(), open, "at row {row}");
        assert_eq!(p.area.selected().map(|s| s.text).as_deref(), Some("message"));
    }
}
