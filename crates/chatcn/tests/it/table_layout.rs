//! The cove report (#1174, TABLE-LAYOUT): a markdown table whose first column holds a long inline-code identifier.
//! chatcn React lays it out as an auto table: the column is as wide as the identifier, the header and body columns
//! line up, and the table scrolls sideways. Before D352's table container, each row was its own grid on `Fr(1)`
//! tracks and the identifier painted over the next column.

#![expect(clippy::expect_used, clippy::indexing_slicing, reason = "a rig that did not mount fails the test")]

use crate::support;

use chatcn::content::{TableData, TableProps, table};
use gui::prelude::*;
use support::*;

const LONG: &str = "send_to_a_slow_starting_session_is_not_reported_unreachable";
/// One LayoutUnit and a little.
const TOLERANCE: f32 = 1.0 / 64.0 + 0.001;

fn cove() -> TableData {
    TableData::new(
        ["Test", "Before", "After"],
        [[LONG, "failed", "passed"], ["short_name", "passed", "passed"]],
    )
}

/// The boxes of every node named `name`, in tree order.
fn all(s: &gui::Scenario, name: &str) -> Vec<gui::Bounds> {
    s.last()
        .walk()
        .filter(|n| n.name == Some(name))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect()
}

/// `LONG`'s min-content width at a body cell's size, laid out alone (a flex item in a container of no width
/// shrinks to its longest unbreakable run): nothing of the table is involved.
fn identifier_width() -> f32 {
    let s = mount(|| {
        div()
            .width(0.0)
            .display(Display::Flex)
            .child(gui::text(LONG.to_owned()).named("probe").text_size(14.0))
    });
    bounds(&s, "probe").expect("the probe").width
}

#[test]
fn cove_1174_identifier_widens_its_column_and_the_table_scrolls() {
    let s = mount_sized(480, 480, || {
        div()
            .width(400.0)
            .child(table(TableProps::default().data(cove()).hide_actions(true)))
    });
    let heads = all(&s, "table-head");
    let cells = all(&s, "table-cell");
    assert_eq!((heads.len(), cells.len()), (3, 6), "a header row of three over two rows of three");
    let need = identifier_width() + 24.0;
    assert!(
        cells[0].width + TOLERANCE >= need,
        "the identifier's column ({}) holds it ({need}): it does not paint into the next one",
        cells[0].width
    );
    for row in cells.chunks(3) {
        for (c, (cell, head)) in row.iter().zip(&heads).enumerate() {
            assert!(
                (cell.x - head.x).abs() <= TOLERANCE && (cell.width - head.width).abs() <= TOLERANCE,
                "column {c}: body {cell:?} lines up with header {head:?}"
            );
        }
        for pair in row.windows(2) {
            assert!(pair[0].x + pair[0].width <= pair[1].x + TOLERANCE, "cells do not overlap: {pair:?}");
        }
        assert!(row.iter().all(|c| c.width + TOLERANCE >= 96.0), "min-w-24 holds: {row:?}");
    }
    let scroll = s
        .last()
        .walk()
        .find(|n| n.name == Some("table-scroll"))
        .and_then(|n| n.scroll(gui::inspect::OUTSIDE))
        .expect("the table scrolls");
    assert!(scroll.max.0 > 0.0, "it scrolls sideways: {:?}", scroll.max);
}

#[test]
fn a_narrow_table_fills_its_width_and_does_not_scroll() {
    let s = mount_sized(640, 480, || {
        div().width(600.0).child(table(
            TableProps::default()
                .data(TableData::new(["Region", "Requests"], [["us", "1,204"], ["eu", "882"]]))
                .hide_actions(true),
        ))
    });
    let table_box = bounds(&s, "table-scroll").expect("the table");
    let heads = all(&s, "table-head");
    let right = heads.iter().map(|h| h.x + h.width).fold(0.0_f32, f32::max);
    assert!(
        (right - (table_box.x + table_box.width)).abs() <= 1.0 + TOLERANCE,
        "w-full: the columns fill the table ({right} vs {table_box:?})"
    );
}
