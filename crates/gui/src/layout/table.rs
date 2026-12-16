//! The table container on the element path (D352, ADR-0027 "Table
//! container"): [`table`] lays its rows out by CSS Tables 3 auto layout, so
//! every column is as wide as its widest cell needs, and the header, body
//! and footer share those columns.
//!
//! - [`table`]: the table. Its children are row groups ([`table_rows`]) or
//!   rows ([`table_row`]).
//! - [`table_rows`]: a row group (`<thead>`, `<tbody>`, `<tfoot>`): a box of
//!   its own (a footer's background and border), whose rows stack top to
//!   bottom at the table's width. Its rows may come from `each`, `show` or
//!   `dynamic_view`: a control node has no box, so its rows are the group's.
//! - [`table_row`]: a row (`<tr>`): a real box (role, background, hover,
//!   hit), whose children are its cells, left to right on the table's
//!   columns, all as tall as the tallest. A cell spans columns with
//!   `grid_column_span(n)` (`colspan`).
//!
//! A cell is any element. Its `width` (px, or % of the table), `min_width`
//! and `max_width` bound its column as they bound a `<td>`'s; its content's
//! min-content width is a floor its column never goes below, so a long
//! unbreakable word widens its column and the table, and the table's
//! scroll container scrolls (#1174), instead of the word painting into the
//! next column. The table's `gap` is the spacing between columns (and,
//! on a row group, between rows), not at the table's edges.
//!
//! A table of many rows builds only what is in view through
//! [`crate::list::Columns`] instead: its columns grow to the widest cell
//! seen, the scale trade-off D352 records.
//!
//! The engine side is `layout::engine` `typed/table.rs` (the kinds
//! `Kind::Table`, `Kind::TableRows` and `Kind::TableRow`).

use super::engine::Typed;
use crate::element::{Div, div};

/// A table: its rows laid out on columns shared by every row
/// (CSS Tables 3 auto layout). Give it row groups or rows.
///
/// With an auto width it is shrink-to-fit, `clamp(min-content, available,
/// max-content)`, and never stretched by a block parent (CSS 2.2 §17.5.2,
/// D468 A4); it fills its parent only when its width says so
/// (`width(pct(100))`). Its style carries the table flag block layout reads
/// (`is_table`); only this function sets it.
#[must_use]
pub fn table() -> Div {
    let mut d = typed(Typed::table());
    d.common.style.table = true;
    d
}

/// A row group: `<thead>`, `<tbody>` or `<tfoot>`. Its rows stack at the
/// table's width, as a column's do; it holds its table's column grid, so
/// it is laid out again when the grid changes (D468 A1).
#[must_use]
pub fn table_rows() -> Div {
    typed(Typed::table_rows())
}

/// A row: its children are its cells, on its table's columns.
#[must_use]
pub fn table_row() -> Div {
    typed(Typed::table_row())
}

fn typed(kind: Typed) -> Div {
    let mut d = div();
    d.common.typed = Some(kind);
    d
}
