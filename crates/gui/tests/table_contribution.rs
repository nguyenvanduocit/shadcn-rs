//! A table's columns follow what its cells hold: after a cell changes,
//! every box is where a cold build of the same content puts it (T-453).
//!
//! The change is written by a signal, as an app writes it, and the boxes
//! are read with devtools' `tree`. The texts are chosen so that the changed
//! row, at its old columns, is mostly as tall as it was: then nothing but
//! its cell's contribution tells the table. The containers after the tables
//! are the others that ask a cell for its intrinsic widths.

#![expect(clippy::expect_used, reason = "a test over fixed trees")]

use std::cell::RefCell;
use std::rc::Rc;

use gui::app::Scenario;
use gui::devtools::Session;
use gui::layout::table::{table, table_row, table_rows};
use gui::prelude::*;
use gui::style::{Length, Track, px};
use gui::{Div, Element, Signal, div, text, text_bound};

const SHORT: &str = "2";
const LONG: &str = "2:47-3:14 and more";
const WORD: &str = "2:47-3:14";

/// What one changing cell holds: its text and its own minimum width.
type Held = (&'static str, f32);

fn other(s: &'static str) -> Div {
    div().child(text(s))
}

/// Each container around the cell that changes.
const CONTAINERS: &[fn(Div) -> Element] = &[
    // A row in a table.
    |cell| table().child(table_row().child(cell)).into_element(),
    // A row in a group, under a header group that does not change.
    |cell| {
        table()
            .child(table_rows().child(table_row().child(other("head")).child(other("b"))))
            .child(table_rows().child(table_row().child(cell).child(other("c"))))
            .into_element()
    },
    // A table as wide as its parent: the columns share it out again.
    |cell| {
        table()
            .width(Length::Fraction(1.0))
            .child(table_rows().child(table_row().child(cell).child(other("c"))))
            .into_element()
    },
    // A cell over two columns.
    |cell| {
        table()
            .child(table_row().child(cell.grid_column_span(2)).child(other("c")))
            .child(table_row().child(other("a")).child(other("b")).child(other("c")))
            .into_element()
    },
    // A table whose own intrinsic widths its parent asks.
    |cell| {
        div()
            .display(Display::Flex)
            .child(table().child(table_row().child(cell)))
            .child(other("after"))
            .into_element()
    },
    // A caption, which its table is never narrower than.
    |cell| {
        table()
            .child(table_row().child(other("a")).child(other("b")))
            .child(cell.margin_top(6.0))
            .into_element()
    },
    // A row outside a table.
    |cell| div().child(table_row().child(cell).child(other("c"))).into_element(),
    // Flex, the cell an item and then deep in one.
    |cell| {
        div()
            .display(Display::Flex)
            .child(cell)
            .child(other("c"))
            .into_element()
    },
    |cell| {
        div()
            .display(Display::Flex)
            .child(div().child(div().child(cell)))
            .child(other("c"))
            .into_element()
    },
    // Grid auto tracks, asked by the grid and by the grid's parent.
    |cell| {
        div()
            .display(Display::Grid)
            .grid_columns(vec![Track::Auto, Track::Auto])
            .child(cell)
            .child(other("c"))
            .into_element()
    },
    |cell| {
        div()
            .display(Display::Flex)
            .child(
                div()
                    .display(Display::Grid)
                    .grid_columns(vec![Track::Auto, Track::Px(20.0)])
                    .child(div().child(cell))
                    .child(other("c")),
            )
            .child(other("after"))
            .into_element()
    },
];

/// Every container, each in a box of a fixed size so that a change in one
/// lays out no other, with its cell holding `start`; and the signals, one
/// to a container.
fn open(nowrap: bool, start: Held) -> (Session, Vec<Signal<Held>>) {
    let given: Rc<RefCell<Vec<Signal<Held>>>> = Rc::default();
    let give = Rc::clone(&given);
    let mut s = Scenario::measuring(
        move || {
            let give = Rc::clone(&give);
            gui::component::once::component(move || {
                div().children(CONTAINERS.iter().map(|build| {
                    let held = Signal::new(start);
                    give.borrow_mut().push(held);
                    let cell = div()
                        .min_width(move || px(held.get().1))
                        .child(text_bound(move || held.get().0.to_owned()).nowrap(nowrap));
                    div().width(300.0).height(80.0).child(build(cell))
                }))
            })
            .into_element()
        },
        300,
        800,
        2.0,
    )
    .expect("a window");
    s.settle().expect("a first frame");
    let signals = given.take();
    assert_eq!(signals.len(), CONTAINERS.len(), "the component ran once");
    (Session::new(s).expect("a session"), signals)
}

/// The tree's lines, each container's apart.
fn boxes(s: &mut Session) -> Vec<Vec<String>> {
    let tree = s.run("tree").expect("the tree");
    let mut out: Vec<Vec<String>> = Vec::new();
    for line in tree.lines() {
        let path = line.trim_start().split(' ').next().unwrap_or_default();
        match path.matches('/').count() {
            0 | 1 => {}
            2 => out.push(vec![line.to_owned()]),
            _ => out.last_mut().expect("a container's box").push(line.to_owned()),
        }
    }
    out
}

/// Take every container's cell through `steps`, one container a frame, and
/// compare each step with a cold build.
fn check(nowrap: bool, steps: &[Held]) {
    let (first, rest) = steps.split_first().expect("a first step");
    let (mut live, signals) = open(nowrap, *first);
    let mut wrong = Vec::new();
    for &held in rest {
        for signal in &signals {
            signal.set(held);
            live.run("frame").expect("a frame");
        }
        let (mut cold, _) = open(nowrap, held);
        let (live, cold) = (boxes(&mut live), boxes(&mut cold));
        assert_eq!(cold.len(), CONTAINERS.len(), "each container is found");
        for (i, (live, cold)) in live.iter().zip(&cold).enumerate() {
            if live != cold {
                wrong.push(format!(
                    "container {i} at {held:?}\nlive:\n{}\ncold:\n{}",
                    live.join("\n"),
                    cold.join("\n")
                ));
            }
        }
        assert_eq!(live.len(), cold.len(), "the same containers");
    }
    assert!(
        wrong.is_empty(),
        "{} differ, nowrap={nowrap}:\n{}",
        wrong.len(),
        wrong.join("\n\n")
    );
}

#[test]
fn a_changed_text_that_does_not_wrap_lays_out_as_a_cold_build() {
    check(true, &[(SHORT, 0.0), (LONG, 0.0), (SHORT, 0.0)]);
}

#[test]
fn a_changed_text_that_wraps_lays_out_as_a_cold_build() {
    check(false, &[(SHORT, 0.0), (WORD, 0.0), (LONG, 0.0), (SHORT, 0.0)]);
}

/// The table reads its cells' own styles past the row too.
#[test]
fn a_changed_cell_width_lays_out_as_a_cold_build() {
    check(true, &[(SHORT, 20.0), (SHORT, 90.0), (SHORT, 20.0)]);
}
