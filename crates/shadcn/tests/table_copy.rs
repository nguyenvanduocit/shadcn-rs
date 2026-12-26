//! shadcn's table in a selection area is copied as rows of cells (ADR-0059,
//! D539): its parts mark themselves, an app says nothing.

use std::cell::Cell;
use std::rc::Rc;

use gui::prelude::*;
use gui::{Scenario, SelectionArea, div, text};
use shadcn::table::{table, table_body, table_caption, table_cell, table_footer, table_head, table_header, table_row};

#[test]
fn a_table_is_copied_as_rows_with_its_caption_beside_it() {
    let got: Rc<Cell<Option<SelectionArea>>> = Rc::default();
    let give = Rc::clone(&got);
    let mut s = Scenario::measuring(
        move || {
            let give = Rc::clone(&give);
            gui::component::once::component(move || {
                shadcn::install(shadcn::Theme::default(), shadcn::VEGA);
                let area = SelectionArea::new();
                give.set(Some(area));
                let heads = ["", "Paid", "Amount"].map(|h| table_head(text(h)));
                let cells = |cells: [&'static str; 3]| table_row(false).children(cells.map(|c| table_cell(text(c))));
                let total = table_row(false)
                    .child(table_cell(text("Total")).grid_column_span(2))
                    .child(table_cell(text("$400")));
                div()
                    .width(400.0)
                    .selection_area(&area)
                    .child(text("Before"))
                    .child(
                        table()
                            .child(table_header([table_row(false).children(heads)]))
                            .child(table_body([
                                cells(["INV001", "yes", "$250"]),
                                cells(["INV002", "", "$150"]),
                            ]))
                            .child(table_footer([total]))
                            .child(table_caption("Invoices")),
                    )
                    .child(text("After"))
            })
            .into_element()
        },
        400,
        400,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.settle().expect("settled");
    let area = got.take().expect("built");
    let (top, bottom) = (
        s.locate("Before").expect("shown").1,
        s.locate("After").expect("shown").1,
    );
    s.drag((0.0, top), (399.0, bottom));
    s.settle().expect("settled");
    assert_eq!(
        area.selected().expect("selected").copies,
        "Before\n\n\tPaid\tAmount\nINV001\tyes\t$250\nINV002\t\t$150\nTotal\t\t$400\n\nInvoices\n\nAfter"
    );
}
