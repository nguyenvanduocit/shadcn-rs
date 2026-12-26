//! Table (`ui/table`): rows of cells under a header, with a footer and a caption.
//!
//! The table is gui's table container (D352, ADR-0027 "Table container"): it
//! lays its rows out as an HTML `<table>` does (CSS Tables 3 auto layout), so
//! every column is as wide as its widest cell needs and the header, body and
//! footer share those columns (#290). A column never goes below the
//! min-content width of its cells: a long word widens the table, and the
//! table scrolls sideways, as `table-container`'s `overflow-x-auto` does.
//!
//! A table of many rows takes a [`Columns`](gui::list::Columns) model instead
//! (an `Auto` column as wide as the widest cell seen, only growing) and a
//! [`table_body_virtual`], which builds only the rows in view (ADR-0014): a
//! million rows scroll as ten do. Its rows are [`table_row_on`] that model.
//!
//! A screen reader hears a table as `<table>` is heard: a table of row
//! groups, rows, column headers and cells; a virtual body says how many
//! rows it has in all and each row where it is among them (ADR-0021).
//!
//! In a [`selection_area`](gui::Div::selection_area) a table is copied as
//! rows of cells, which a sheet pastes as such
//! ([`selection_cells`](gui::Div::selection_cells)): of a virtual body, the
//! rows that are built, which are all of a drag's.

use std::rc::Rc;

use gui::layout::table::{table as table_container, table_row as row_box, table_rows};
use gui::list::{Columns, ListRow, ListState, virtual_each};
use gui::prelude::*;
use gui::{Div, ElementKey, div, text};

use crate::design::Leading;
use crate::theme::{ColorRole, use_theme};
use gui::value::{IntoValue, Value};

/// The table: `<table>` in its `overflow-x-auto` container, one box. `w-full
/// text-sm`, caption last as `caption-bottom` puts it. Give it
/// [`table_header`], [`table_body`] (or [`table_body_each`],
/// [`table_body_virtual`]), [`table_footer`] and [`table_caption`].
#[must_use]
pub fn table() -> Div {
    let d = crate::use_design();
    let theme = use_theme();
    table_container()
        .named("table")
        .role(gui::Role::Table)
        .selection_lines()
        .position(Position::Relative)
        .width(pct(100.0))
        .overflow_x(Overflow::Scroll)
        .overflow_y(Overflow::Hidden)
        .provide_content(theme.bind_text(move || d.text().body.leading(Leading::Step)))
}

/// The table of a virtual body ([`table_body_virtual`]): the same box as
/// [`table`] but a column, so the body can grow into what the header leaves
/// (`flex(Flex::grow(1.0))` on the table, `min_height(0.0)`), and laid on
/// one [`Columns`] instead of the cells' widths: its rows, header and body,
/// are [`table_row_on`] (D468 A5).
#[must_use]
pub fn table_virtual() -> Div {
    let d = crate::use_design();
    let theme = use_theme();
    div()
        .named("table")
        .role(gui::Role::Table)
        .selection_lines()
        .position(Position::Relative)
        .width(pct(100.0))
        .overflow_x(Overflow::Scroll)
        .overflow_y(Overflow::Hidden)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .provide_content(theme.bind_text(move || d.text().body.leading(Leading::Step)))
}

/// `<thead>`: every row keeps its bottom border.
#[must_use]
pub fn table_header(rows: impl IntoIterator<Item = TableRow>) -> Div {
    table_rows()
        .named("table-header")
        .role(gui::Role::RowGroup)
        .children(rows.into_iter().map(TableRow::mounted))
}

/// `<tbody>`: the last row has no border (`[&_tr:last-child]:border-0`).
#[must_use]
pub fn table_body(rows: impl IntoIterator<Item = TableRow>) -> Div {
    table_rows()
        .named("table-body")
        .role(gui::Role::RowGroup)
        .children(without_last_border(rows).into_iter().map(TableRow::mounted))
}

/// `<tbody>` of `rows` rows, `row(i)` built only for those in view and the
/// prefetch margin around them, each keyed `key(i)`: a scroll container of
/// its own, so give it a height, or put it in a [`table_virtual`] and let it
/// grow. The last row has no border, as in [`table_body`]. Lay each row's
/// cells on one [`Columns`] ([`table_row_on`]) so they line up: only the
/// rows in view exist, so no table can measure them all, and a column grows
/// to the widest cell seen, never below it (#1174).
#[must_use]
pub fn table_body_virtual(
    state: &ListState,
    rows: impl Fn() -> u64 + 'static,
    key: impl Fn(u64) -> ElementKey + 'static,
    row: impl Fn(ListRow) -> TableRow + 'static,
) -> Div {
    let count = Rc::new(rows);
    let length = Rc::clone(&count);
    virtual_each(
        state,
        move || length(),
        key,
        move |item| {
            let count = Rc::clone(&count);
            row(item).mount(move || item.index().saturating_add(1) == count())
        },
    )
    .named("table-body")
    .role(gui::Role::RowGroup)
}

/// `<tr>` of `cells` on the column model `columns`, for a virtual body
/// ([`table_body_virtual`]) and its header; `selected` is
/// `data-state=selected`.
#[must_use]
pub fn table_row_on<E: IntoElement, M>(
    columns: &Columns,
    selected: impl IntoValue<bool, M>,
    cells: impl IntoIterator<Item = E>,
) -> TableRow {
    let columns = *columns;
    TableRow::on(
        div().display(Display::Grid).grid_columns(move || columns.tracks()),
        selected,
    )
    .children(columns.cells(cells))
}

/// `<tfoot>`: muted, bordered on top, its last row without a bottom border.
#[must_use]
pub fn table_footer(rows: impl IntoIterator<Item = TableRow>) -> Div {
    let t = use_theme();
    table_rows()
        .named("table-footer")
        .role(gui::Role::RowGroup)
        .background(move || t.color(ColorRole::Muted).opacity(0.5))
        .border_top(1.0)
        .border_color(move || t.color(ColorRole::Border))
        .font_weight(500)
        .children(without_last_border(rows).into_iter().map(TableRow::mounted))
}

fn without_last_border(rows: impl IntoIterator<Item = TableRow>) -> Vec<TableRow> {
    let rows: Vec<TableRow> = rows.into_iter().collect();
    let last = rows.len().checked_sub(1);
    rows.into_iter()
        .enumerate()
        .map(|(i, row)| row.when(Some(i) == last, |e| e.border_bottom(0.0)))
        .collect()
}

/// The row and its cells. Its interaction is attached when the row mounts.
#[derive(Clone)]
pub struct TableRow {
    root: Div,
    selected: Value<bool>,
    key: Option<ElementKey>,
}

impl TableRow {
    /// The row on `root` (a table row, or a grid on a column model).
    fn on<M>(root: Div, selected: impl IntoValue<bool, M>) -> Self {
        let selected = selected.into_value();
        let root = root.named("table-row").role(gui::Role::Row).selection_cells();
        let root = match selected.clone() {
            Value::Fixed(active) => root.when(active, |d| d.aria_selected(true)),
            Value::Bound(read) => root.aria_selected(move || read().then_some(true)),
        };
        let theme = use_theme();
        Self {
            root: root
                .background(gui::Color::TRANSPARENT)
                .transition(Properties::COLORS)
                .border_bottom(1.0)
                .border_color(move || theme.color(ColorRole::Border)),
            selected,
            key: None,
        }
    }
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, cell: impl IntoElement) -> Self {
        self.root = self.root.child(cell);
        self
    }
    /// Appends the supplied children in iterator order.
    pub fn children<E: IntoElement>(mut self, cells: impl IntoIterator<Item = E>) -> Self {
        self.root = self.root.children(cells);
        self
    }
    /// Assigns a stable identity to the row across updates.
    pub fn key(mut self, key: ElementKey) -> Self {
        self.key = Some(key);
        self
    }
    /// Sets the node name used by inspection and test queries.
    pub fn named(mut self, name: &'static str) -> Self {
        self.root = self.root.named(name);
        self
    }
    /// Attaches a click handler to the underlying node.
    pub fn on_click(mut self, handle: impl Fn(&gui::ClickEvent) + 'static) -> Self {
        self.root = self.root.on_click(handle);
        self
    }
    fn mount(self, last: impl Fn() -> bool + 'static) -> gui::Element {
        let theme = use_theme();
        let selected = self.selected;
        let interaction = self.root.node_interaction().unwrap_or_default();
        self.root
            .interaction(interaction)
            .into_element()
            .restyle(move |mut style| {
                let active = match &selected {
                    Value::Fixed(active) => *active,
                    Value::Bound(read) => read(),
                };
                if active {
                    style.background = Some(theme.color(ColorRole::Muted));
                } else if interaction.hovered() {
                    style.background = Some(theme.color(ColorRole::Muted).opacity(0.5));
                }
                if last() {
                    style.border_widths.bottom = 0.0;
                }
                style
            })
    }
}
impl Fluent for TableRow {}
impl Styled for TableRow {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}
impl TableRow {
    fn mounted(self) -> gui::Element {
        let key = self.key;
        let row = gui::component::once::component(move || self.mount(|| false));
        match key {
            Some(k) => row.key(k),
            None => row,
        }
        .into_element()
    }
}

/// `<tr>` with a live selection (`data-state=selected`): its cells sit on
/// the columns its table shares among all its rows.
pub fn table_row<M>(selected: impl IntoValue<bool, M>) -> TableRow {
    TableRow::on(row_box(), selected)
}

/// A changing group of rows retains its cells and interaction state by record key.
pub fn table_body_each<T, K>(
    items: impl Fn() -> Vec<T> + 'static,
    key: impl Fn(&T) -> K + 'static,
    build: impl Fn(gui::component::Row<T, K>) -> TableRow + 'static,
) -> Div
where
    T: Eq + Clone + 'static,
    K: Eq + Clone + std::hash::Hash + std::fmt::Debug + 'static,
{
    let records = gui::Computed::new(items);
    let rows = gui::component::each(
        move || records.get(),
        key,
        move |row| build(row).mount(move || row.index().saturating_add(1) == records.with(Vec::len)),
    );
    table_rows().named("table-body").role(gui::Role::RowGroup).child(rows)
}

/// `<th>`: a column heading, left-aligned until a class says otherwise:
/// `h-10 px-2 align-middle font-medium whitespace-nowrap`.
#[must_use]
pub fn table_head(content: impl IntoElement) -> Div {
    let d = crate::use_design();
    let t = use_theme();
    div()
        .named("table-head")
        .role(gui::Role::ColumnHeader)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .justify_content(Justify::Center)
        .preset(&d.table_head_style())
        .text_align(TextAlign::Left)
        .text_color(move || t.color(ColorRole::Foreground))
        .font_weight(500)
        .nowrap(true)
        .child(content)
}

/// `<td>`: `p-2 align-middle whitespace-nowrap`. As tall as its row, its
/// content centred in it.
#[must_use]
pub fn table_cell(content: impl IntoElement) -> Div {
    let d = crate::use_design();
    div()
        .named("table-cell")
        .role(gui::Role::Cell)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .justify_content(Justify::Center)
        .preset(&d.table_cell_style())
        .nowrap(true)
        .child(content)
}

/// A row with one cell across every one of its table's `columns`, for a
/// table with no rows (`colSpan={columns.length}`).
#[must_use]
pub fn table_empty(columns: u16, content: impl IntoElement) -> TableRow {
    let design = crate::use_design();
    let t = use_theme();
    table_row(false).child(
        table_cell(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .padding_y(40.0)
                .child(content),
        )
        .grid_column_span(columns.max(1))
        .padding(16.0)
        .provide_content(t.bind_text(move || design.text().body.leading(Leading::Step)))
        .text_color(move || t.color(ColorRole::Foreground)),
    )
}

/// `<caption>`: centred under the table.
#[must_use]
pub fn table_caption<M>(caption: impl IntoValue<String, M>) -> impl IntoElement {
    let design = crate::use_design();
    let t = use_theme();
    let caption = match caption.into_value() {
        Value::Fixed(label) => text(label),
        Value::Bound(read) => gui::text_bound(move || read()),
    };
    let metrics = move || t.text(design.text().body.leading(Leading::Step));
    caption
        .named("table-caption")
        .margin_top(16.0)
        .text_size(move || metrics().size)
        .line_height(move || metrics().line_height)
        .text_align(TextAlign::Center)
        .text_color(move || t.color(ColorRole::MutedForeground))
}
