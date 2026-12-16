//! Typed tabular data with a windowed body and an independently mounted header.

use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use gui::component::{each, once, show};
use gui::list::ListState;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, DragPhase, Element, Key, NamedKey, Role, Signal, div, text_bound};

use super::{DataValueFormat, format_amount, group_number, short_date};
use crate::{Json, theme::use_chatcn};

/// Width of the selection column, in pixels.
const SELECT: f32 = 40.0;
/// Width of the row-number column, in pixels.
const NUMBER: f32 = 54.0;

/// Display and comparison rules for a column.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum DataTableKind {
    /// Plain text.
    #[default]
    Text,
    /// Decimal number.
    Number,
    /// Amount in the supplied currency.
    Currency(String),
    /// A fraction displayed as a percentage.
    Percent,
    /// An ISO date string or epoch milliseconds.
    Date,
    /// A textual status.
    Status,
}

/// A column's identifier, label, and initial width.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DataTableColumn {
    /// Key in the row object.
    pub id: String,
    /// Header text.
    pub header: String,
    /// Display type.
    pub kind: DataTableKind,
    /// Read this position when the row stores an array of cells.
    pub position: Option<usize>,
    /// Show a full-value disclosure above this many characters.
    pub truncate_after: Option<usize>,
    heat: Option<u64>,
    /// Reserved width in pixels.
    pub width: u16,
    /// Minimum width in pixels.
    pub min_width: u16,
    /// Fraction digits for numeric cells.
    pub decimals: usize,
    /// Whether positive values show a plus sign.
    pub signed: bool,
    /// Whether clicking the header can sort the rows.
    pub sortable: bool,
    /// Whether the heading has a resize handle.
    pub resizable: bool,
}

impl DataTableColumn {
    /// A sortable text column.
    #[must_use]
    pub fn new(id: impl Into<String>, header: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            header: header.into(),
            kind: DataTableKind::Text,
            position: None,
            truncate_after: None,
            heat: None,
            width: 144,
            min_width: 72,
            decimals: 2,
            signed: false,
            sortable: true,
            resizable: true,
        }
    }

    setters!(
        kind: DataTableKind, width: u16, min_width: u16, decimals: usize, signed: bool,
        sortable: bool, resizable: bool, position: Option<usize>, truncate_after: Option<usize>,
    );

    fn effective_width(&self, widths: &DataTableWidths) -> f32 {
        widths
            .get(&self.id)
            .copied()
            .filter(|v| v.is_finite())
            .unwrap_or(f32::from(self.width))
            .max(f32::from(self.min_width))
    }

    pub(crate) fn cell<'a>(&self, row: &'a DataTableRow) -> Option<&'a Json> {
        if let Some(values) = row.cells.as_array() {
            values.get(self.position?)
        } else {
            row.cells.get(&self.id)
        }
    }

    pub(crate) fn heat_range(mut self, max: f64) -> Self {
        if max.is_finite() && max > 0.0 {
            self.heat = Some(max.to_bits());
        }
        self
    }
}

/// Explicit widths keyed by column identifier, in pixels.
pub type DataTableWidths = BTreeMap<String, f32>;

/// A row snapshot. Keep the id stable across streams and reordering.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DataTableRow {
    /// Unique identity within the table.
    pub id: u64,
    /// Object keyed by the column ids.
    pub cells: Json,
}

impl DataTableRow {
    /// A row with an explicit id.
    #[must_use]
    pub fn new(id: u64, cells: Json) -> Self {
        Self { id, cells }
    }
}

/// Which direction a column is sorted in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataTableDirection {
    /// Smallest first.
    Ascending,
    /// Largest first.
    Descending,
}

/// One sorted column.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DataTableSort {
    /// Key of the sorted column.
    pub column_id: String,
    /// Comparison direction.
    pub direction: DataTableDirection,
}

impl DataTableSort {
    /// Sort by the specified column.
    #[must_use]
    pub fn new(column_id: impl Into<String>, direction: DataTableDirection) -> Self {
        Self {
            column_id: column_id.into(),
            direction,
        }
    }
}

/// Vertical row spacing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DataTableDensity {
    /// 32 px rows.
    #[default]
    Compact,
    /// 40 px rows.
    Comfortable,
}

impl DataTableDensity {
    fn height(self) -> f32 {
        match self {
            Self::Compact => 32.0,
            Self::Comfortable => 40.0,
        }
    }
}

/// A table's live data and card states.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DataTableProps {
    /// Column definitions in display order.
    pub columns: Vec<DataTableColumn>,
    /// Shared row snapshot, read by index when an unsorted view scrolls.
    pub rows: Rc<Vec<DataTableRow>>,
    /// Optional title of the card.
    pub title: Option<String>,
    /// More rows are arriving.
    pub streaming: bool,
    /// Waiting for the initial data.
    pub loading: bool,
    /// A load failure.
    pub error: Option<String>,
    /// Message for an empty result.
    pub empty_text: String,
    /// Maximum body height in pixels.
    pub max_height: f32,
    /// Keep the density control visible.
    pub density_toggle: bool,
    /// Show row and bulk selection controls.
    pub selectable: bool,
    /// Show a row-number gutter starting after the given offset.
    pub row_number_offset: Option<usize>,
    /// Full count when the snapshot represents a page.
    pub total_rows: Option<usize>,
    /// Announce result count and load state from this table.
    pub show_status: bool,
    /// Place the table directly on an existing surface.
    pub plain: bool,
}

impl Default for DataTableProps {
    fn default() -> Self {
        Self {
            columns: Vec::new(),
            rows: Rc::default(),
            title: Some("Results".into()),
            streaming: false,
            loading: false,
            error: None,
            empty_text: "No rows".into(),
            max_height: 440.0,
            density_toggle: true,
            selectable: false,
            row_number_offset: None,
            total_rows: None,
            show_status: true,
            plain: false,
        }
    }
}

impl DataTableProps {
    setters!(
        columns: Vec<DataTableColumn>, title: Option<String>, streaming: bool, loading: bool,
        error: Option<String>, empty_text: String, max_height: f32, density_toggle: bool, selectable: bool,
        row_number_offset: Option<usize>, total_rows: Option<usize>, show_status: bool, plain: bool,
    );

    /// Set the row snapshot without cloning its rows.
    #[must_use]
    pub fn rows(mut self, rows: impl Into<Rc<Vec<DataTableRow>>>) -> Self {
        self.rows = rows.into();
        self
    }
}

/// The table being built.
#[must_use]
pub struct DataTable {
    props: Value<DataTableProps>,
    sort: Bind<Option<DataTableSort>>,
    density: Bind<DataTableDensity>,
    selected: Bind<Rc<BTreeSet<u64>>>,
    widths: Bind<DataTableWidths>,
    retry: Option<gui::Callback<()>>,
}

/// Build a table over an indexed snapshot.
pub fn data_table<M>(props: impl IntoValue<DataTableProps, M>) -> DataTable {
    DataTable {
        props: props.into_value(),
        sort: Bind::default_value(None),
        density: Bind::default_value(DataTableDensity::Compact),
        selected: Bind::default_value(Rc::default()),
        widths: Bind::default_value(BTreeMap::new()),
        retry: None,
    }
}

impl DataTable {
    /// Bind selection to an application model.
    pub fn selected_ids(mut self, model: impl Into<gui::Model<Rc<BTreeSet<u64>>>>) -> Self {
        self.selected = self.selected.with_model(model);
        self
    }

    /// Set initially selected row ids.
    pub fn default_selected_ids(mut self, ids: BTreeSet<u64>) -> Self {
        self.selected = self.selected.with_default(Rc::new(ids));
        self
    }

    /// Hear changes from the selection controls.
    pub fn on_selected_ids_change(mut self, f: impl Fn(Rc<BTreeSet<u64>>) + 'static) -> Self {
        self.selected = self.selected.on_change(f);
        self
    }

    /// Bind column widths to an application model.
    pub fn column_widths(mut self, model: impl Into<gui::Model<DataTableWidths>>) -> Self {
        self.widths = self.widths.with_model(model);
        self
    }

    /// Set initial column width overrides.
    pub fn default_column_widths(mut self, widths: DataTableWidths) -> Self {
        self.widths = self.widths.with_default(widths);
        self
    }

    /// Hear user changes to column widths.
    pub fn on_column_widths_change(mut self, f: impl Fn(DataTableWidths) + 'static) -> Self {
        self.widths = self.widths.on_change(f);
        self
    }

    /// Bind the sort order to an application model.
    pub fn sort(mut self, model: impl Into<gui::Model<Option<DataTableSort>>>) -> Self {
        self.sort = self.sort.with_model(model);
        self
    }

    /// Set the initial sort order of an uncontrolled table.
    pub fn default_sort(mut self, sort: DataTableSort) -> Self {
        self.sort = self.sort.with_default(Some(sort));
        self
    }

    /// Hear user changes to sorting.
    pub fn on_sort_change(mut self, f: impl Fn(Option<DataTableSort>) + 'static) -> Self {
        self.sort = self.sort.on_change(f);
        self
    }

    /// Bind the density to an application model.
    pub fn density(mut self, model: impl Into<gui::Model<DataTableDensity>>) -> Self {
        self.density = self.density.with_model(model);
        self
    }

    /// Set the initial density of an uncontrolled table.
    pub fn default_density(mut self, density: DataTableDensity) -> Self {
        self.density = self.density.with_default(density);
        self
    }

    /// Hear user changes to density.
    pub fn on_density_change(mut self, f: impl Fn(DataTableDensity) + 'static) -> Self {
        self.density = self.density.on_change(f);
        self
    }

    /// Handle a retry requested from the error state.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.retry = Some(gui::Callback::new(move |()| f()));
        self
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Rows {
    snapshot: Rc<Vec<DataTableRow>>,
    order: Option<Rc<Vec<usize>>>,
}

impl Rows {
    fn at(&self, index: u64) -> Option<&DataTableRow> {
        let index = usize::try_from(index).ok()?;
        let index = match &self.order {
            Some(order) => *order.get(index)?,
            None => index,
        };
        self.snapshot.get(index)
    }

    fn ordered(snapshot: Rc<Vec<DataTableRow>>, sort: Option<(DataTableSort, DataTableColumn)>) -> Self {
        let order = sort.map(|(sort, column)| {
            let mut order: Vec<_> = (0..snapshot.len()).collect();
            order.sort_by(|a, b| {
                let cell = |i: usize| snapshot.get(i).and_then(|row| column.cell(row));
                let a = cell(*a).filter(|v| !v.is_null());
                let b = cell(*b).filter(|v| !v.is_null());
                match (a, b) {
                    (None, None) => Ordering::Equal,
                    (None, Some(_)) => Ordering::Greater,
                    (Some(_), None) => Ordering::Less,
                    (Some(a), Some(b)) => {
                        let order = match (a.as_f64(), b.as_f64()) {
                            (Some(a), Some(b)) => a.total_cmp(&b),
                            (Some(_), None) => Ordering::Less,
                            (None, Some(_)) => Ordering::Greater,
                            (None, None) => a.as_str().cmp(&b.as_str()),
                        };
                        match sort.direction {
                            DataTableDirection::Ascending => order,
                            DataTableDirection::Descending => order.reverse(),
                        }
                    }
                }
            });
            Rc::new(order)
        });
        Self { snapshot, order }
    }
}

pub(crate) fn cell_text(column: &DataTableColumn, value: Option<&Json>) -> String {
    let Some(value) = value.filter(|v| !v.is_null()) else {
        return "NULL".into();
    };
    let number = value.as_f64();
    let text = match (&column.kind, number) {
        (DataTableKind::Number, Some(n)) => group_number(n, column.decimals.min(20)),
        (DataTableKind::Currency(currency), Some(n)) => {
            format_amount(n, &DataValueFormat::Currency(currency.clone()), "")
        }
        (DataTableKind::Percent, Some(n)) => format!("{}%", group_number(n * 100.0, column.decimals.min(20))),
        (DataTableKind::Date, _) if value.is_i64() => short_date(value.as_i64().unwrap_or_default()),
        _ => value.as_str().map_or_else(|| value.to_string(), str::to_owned),
    };
    if column.signed && number.is_some_and(|n| n > 0.0) {
        format!("+{text}")
    } else {
        text
    }
}

fn resize_handle(
    column: gui::component::Row<DataTableColumn, String>,
    widths: once::UseModel<DataTableWidths>,
) -> gui::Div {
    let direction = primitives::use_direction(None);
    let sign = move || {
        if direction.get() == gui::Direction::Rtl {
            -1.0
        } else {
            1.0
        }
    };
    let drag = Signal::new(None::<(f32, f32)>);
    let last_click = Signal::new(None::<u64>);
    let c = use_chatcn();
    let interaction = Interaction::new();
    let set = move |column: &DataTableColumn, value: Option<f32>| {
        let mut next = widths.get_untracked().unwrap_or_default();
        if let Some(value) = value {
            next.insert(column.id.clone(), value.max(f32::from(column.min_width)));
        } else {
            next.remove(&column.id);
        }
        widths.set(next);
    };
    div()
        .named("data-table-resize")
        .interaction(interaction)
        .role(Role::Splitter)
        .focusable()
        .width(12.0)
        .height(pct(100.0))
        .position(Position::Absolute)
        .right(move || {
            if direction.tracked() == gui::Direction::Rtl {
                Length::Auto
            } else {
                px(0.0)
            }
        })
        .left(move || {
            if direction.tracked() == gui::Direction::Rtl {
                px(0.0)
            } else {
                Length::Auto
            }
        })
        .top(0.0)
        .cursor(Cursor::ResizeColumn)
        .ring(move || interaction.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .aria_label(move || Some(format!("Resize {}", column.item().header)))
        .aria_value_range(move || {
            let col = column.item();
            gui::ValueRange::default()
                .now(Some(f64::from(col.effective_width(&widths.get().unwrap_or_default()))))
                .min(f64::from(col.min_width))
                .max(f64::INFINITY)
        })
        .on_key_down(move |event| {
            let col = column.item_untracked();
            let width = col.effective_width(&widths.get_untracked().unwrap_or_default());
            let step = if event.modifiers.shift { 64.0 } else { 16.0 } * sign();
            let next = match event.key {
                Key::Named(NamedKey::ArrowLeft) => Some(width - step),
                Key::Named(NamedKey::ArrowRight) => Some(width + step),
                Key::Named(NamedKey::Home) => Some(f32::from(col.min_width)),
                Key::Named(NamedKey::Enter) => None,
                _ => return false,
            };
            set(&col, next);
            true
        })
        .on_click(move |_| {
            let now = gui::clock::current_nanos();
            if last_click
                .get_untracked()
                .is_some_and(|previous| now.saturating_sub(previous) <= 400_000_000)
            {
                last_click.set(None);
                set(&column.item_untracked(), None);
            } else {
                last_click.set(Some(now));
            }
        })
        .on_drag(move |event| {
            let col = column.item_untracked();
            match event.phase {
                DragPhase::Start => {
                    let width = col.effective_width(&widths.get_untracked().unwrap_or_default());
                    drag.set(Some((event.x, width)));
                }
                DragPhase::Move | DragPhase::End => {
                    if let Some((start, width)) = drag.get_untracked() {
                        set(&col, Some(width + (event.x - start) * sign()));
                    }
                    if event.phase == DragPhase::End {
                        drag.set(None);
                    }
                }
                DragPhase::Cancel => drag.set(None),
            }
        })
}

impl IntoElement for DataTable {
    fn into_element(self) -> Element {
        once::component(move || {
            let c = use_chatcn();
            let source = self.props.clone();
            let props = Computed::new(move || crate::read(&source));
            let sort = once::use_model(self.sort.clone());
            let density = once::use_model(self.density.clone());
            let widths = once::use_model(self.widths.clone());
            let selected = once::use_model(self.selected.clone());
            let anchor = Signal::new(None::<u64>);
            let selectable = move || props.with(|p| p.selectable);
            let numbered = move || props.with(|p| p.row_number_offset.is_some());
            let columns = Computed::new(move || props.with(|p| p.columns.clone()));
            // Every head and cell of a column sets that column's live width,
            // so a resize or a toggled column moves the header and each
            // windowed row together (a virtual body has no shared grid).
            let width = move |column: gui::component::Row<DataTableColumn, String>| {
                move || px(column.with_item(|c| c.effective_width(&widths.get().unwrap_or_default())))
            };
            let snapshot = Computed::new(move || props.with(|p| p.rows.clone()));
            let rows = Computed::new(move || {
                Rows::ordered(
                    snapshot.get(),
                    sort.get().flatten().and_then(|sort| {
                        columns
                            .with(|cols| {
                                cols.iter()
                                    .find(|col| col.id == sort.column_id && col.sortable)
                                    .cloned()
                            })
                            .map(|column| (sort, column))
                    }),
                )
            });
            let list = ListState::new(32.0);
            let height = move || density.get().unwrap_or_default().height();
            let count = move || {
                if props.with(|p| p.loading || p.error.is_some()) {
                    0
                } else {
                    snapshot.with(|items| items.len())
                }
            };
            let headers = each(
                move || columns.get(),
                |column| column.id.clone(),
                move |column| {
                    let column_id = column.key();
                    let header_id = column_id.clone();
                    let current = move || sort.get().flatten().filter(|s| s.column_id == header_id);
                    shadcn::table_head(
                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                            .child(text_bound(move || {
                                let name = column.item().header;
                                match current().map(|sort| sort.direction) {
                                    Some(DataTableDirection::Ascending) => format!("{name} ↑"),
                                    Some(DataTableDirection::Descending) => format!("{name} ↓"),
                                    None => name,
                                }
                            }))
                            .named("data-table-sort")
                            .disabled(move || !column.item().sortable)
                            .on_click(move |_| {
                                let next = match sort.get_untracked().flatten().filter(|s| s.column_id == column_id) {
                                    Some(s) if s.direction == DataTableDirection::Descending => None,
                                    Some(_) => Some(DataTableDirection::Descending),
                                    None => Some(DataTableDirection::Ascending),
                                };
                                sort.set(next.map(|d| DataTableSort::new(column_id.clone(), d)));
                                list.scroll_to_row(0);
                            }),
                    )
                    .width(width(column))
                    .position(Position::Relative)
                    .child(show(
                        move || column.item().resizable,
                        move || resize_handle(column, widths),
                    ))
                },
            );
            let body = shadcn::table_body_virtual(
                &list,
                move || u64::try_from(count()).unwrap_or(u64::MAX),
                move |index| rows.with(|rows| rows.at(index).map_or(index, |r| r.id)),
                move |row| {
                    let checked = move || selected.get().is_some_and(|ids| ids.contains(&row.key()));
                    let cells = each(
                        move || columns.get(),
                        |column| column.id.clone(),
                        move |column| {
                            let value = move || {
                                let col = column.item();
                                rows.with(|rows| cell_text(&col, rows.at(row.index()).and_then(|r| col.cell(r))))
                            };
                            let long = move || {
                                column
                                    .with_item(|c| c.truncate_after)
                                    .is_some_and(|limit| value().chars().nth(limit).is_some())
                            };
                            shadcn::table_cell(div().child(show(move || !long(), move || text_bound(value))).child(
                                show(long, move || {
                                    shadcn::popover(
                                        div()
                                            .named("data-table-full-cell")
                                            .aria_label(move || {
                                                Some(format!("Show full {}", column.with_item(|c| c.header.clone())))
                                            })
                                            .child(text_bound(move || {
                                                let count = column.with_item(|c| c.truncate_after).unwrap_or_default();
                                                let mut label: String = value().chars().take(count).collect();
                                                label.push('…');
                                                label
                                            })),
                                        |panel| panel.child(text_bound(value).named("data-table-full-value")),
                                    )
                                }),
                            ))
                            .background(move || {
                                let col = column.item();
                                let Some(max) = col.heat.map(f64::from_bits) else {
                                    return gui::Color::TRANSPARENT;
                                };
                                let shade = rows.with(|rows| {
                                    rows.at(row.index())
                                        .and_then(|r| col.cell(r))
                                        .and_then(crate::Json::as_f64)
                                        .map_or(0.0, |v| (v.abs() / max).clamp(0.0, 1.0))
                                });
                                let strength = super::parts::px32(shade) * 0.28;
                                c.get().status.blue.fg.opacity(strength)
                            })
                            .text_align(move || match column.item().kind {
                                DataTableKind::Number | DataTableKind::Currency(_) | DataTableKind::Percent => {
                                    TextAlign::Right
                                }
                                _ => TextAlign::Left,
                            })
                            .tabular_nums(true)
                            .overflow(Overflow::Hidden)
                            .width(width(column))
                        },
                    );
                    shadcn::table_row(checked)
                        .height(height)
                        .child(show(selectable, move || {
                            let shift = Signal::new(false);
                            shadcn::table_cell(
                                shadcn::checkbox()
                                    .checked(move || shadcn::CheckedState::from(checked()))
                                    .class(move |node| {
                                        node.named("data-table-select-row")
                                            .aria_label(move || {
                                                Some(format!("Select row {}", row.index().saturating_add(1)))
                                            })
                                            .on_mouse_down(move |event| shift.set(event.modifiers.shift))
                                    })
                                    .on_change(move |checked| {
                                        let mut snapshot = selected.get_untracked().unwrap_or_default();
                                        let ids = Rc::make_mut(&mut snapshot);
                                        let from = if shift.get_untracked() {
                                            anchor.get_untracked()
                                        } else {
                                            None
                                        };
                                        shift.set(false);
                                        let index = row.index_untracked();
                                        let from = gui::untracked(|| {
                                            rows.with(|rows| {
                                                from.and_then(|id| {
                                                    (0..u64::try_from(rows.snapshot.len()).ok()?)
                                                        .find(|i| rows.at(*i).is_some_and(|r| r.id == id))
                                                })
                                            })
                                        })
                                        .unwrap_or(index);
                                        gui::untracked(|| {
                                            rows.with(|rows| {
                                                for pos in from.min(index)..=from.max(index) {
                                                    if let Some(item) = rows.at(pos) {
                                                        if checked {
                                                            ids.insert(item.id);
                                                        } else {
                                                            ids.remove(&item.id);
                                                        }
                                                    }
                                                }
                                            })
                                        });
                                        anchor.set(Some(row.key()));
                                        selected.set(snapshot);
                                    }),
                            )
                            .width(SELECT)
                        }))
                        .child(show(numbered, move || {
                            shadcn::table_cell(text_bound(move || {
                                let offset = props.with(|p| p.row_number_offset.unwrap_or_default());
                                offset
                                    .saturating_add(usize::try_from(row.index()).unwrap_or_default())
                                    .saturating_add(1)
                                    .to_string()
                            }))
                            .role(Role::RowHeader)
                            .tabular_nums(true)
                            .width(NUMBER)
                        }))
                        .child(cells)
                },
            )
            .height(move || {
                (super::parts::px32(super::parts::fl(count())) * height()).min(props.with(|p| p.max_height.max(0.0)))
            });
            let can_retry = self.retry.is_some();
            div()
                .named("data-table")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .radius(move || c.get().radius.md)
                .border(move || if props.with(|p| p.plain) { 0.0 } else { 1.0 })
                .border_color(move || c.get().border)
                .child(show(
                    move || props.with(|p| p.title.is_some() || p.density_toggle),
                    move || {
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Between)
                            .padding(10.0)
                            .child(text_bound(move || props.with(|p| p.title.clone().unwrap_or_default())))
                            .child(show(
                                move || props.with(|p| p.density_toggle),
                                move || {
                                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                        .child(text_bound(move || match density.get().unwrap_or_default() {
                                            DataTableDensity::Compact => "Compact".into(),
                                            DataTableDensity::Comfortable => "Comfortable".into(),
                                        }))
                                        .named("data-table-density")
                                        .on_click(move |_| {
                                            density.set(match density.get_untracked().unwrap_or_default() {
                                                DataTableDensity::Compact => DataTableDensity::Comfortable,
                                                DataTableDensity::Comfortable => DataTableDensity::Compact,
                                            })
                                        })
                                },
                            ))
                    },
                ))
                .child(
                    shadcn::table_virtual()
                        .aria_row_count(move || {
                            props
                                .with(|p| p.total_rows.unwrap_or_default())
                                .max(count())
                                .saturating_add(1)
                        })
                        .child(shadcn::table_header([shadcn::table_row(false)
                            .child(show(selectable, move || {
                                shadcn::table_head(
                                    shadcn::checkbox()
                                        .checked(move || {
                                            let size = selected.get().map_or(0, |ids| ids.len());
                                            let total = count();
                                            if total > 0 && size == total {
                                                shadcn::CheckedState::Checked
                                            } else if size > 0 {
                                                shadcn::CheckedState::Indeterminate
                                            } else {
                                                shadcn::CheckedState::Unchecked
                                            }
                                        })
                                        .disabled(move || count() == 0)
                                        .class(|node| node.named("data-table-select-all").aria_label("Select all rows"))
                                        .on_change(move |checked| {
                                            anchor.set(None);
                                            selected.set(Rc::new(if checked {
                                                snapshot.with_untracked(|rows| rows.iter().map(|row| row.id).collect())
                                            } else {
                                                BTreeSet::new()
                                            }));
                                        }),
                                )
                                .width(SELECT)
                            }))
                            .child(show(numbered, || shadcn::table_head(gui::text("#")).width(NUMBER)))
                            .child(headers)]))
                        .child(body),
                )
                .child(show(
                    move || selectable() && selected.get().is_some_and(|ids| !ids.is_empty()),
                    move || {
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(
                                text_bound(move || format!("{} selected", selected.get().map_or(0, |ids| ids.len())))
                                    .role(Role::Status),
                            )
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                    .child(gui::text("Clear"))
                                    .named("data-table-clear-selection")
                                    .on_click(move |_| {
                                        anchor.set(None);
                                        selected.set(Rc::default());
                                    }),
                            )
                    },
                ))
                .child(show(
                    move || props.with(|p| p.show_status),
                    move || {
                        div().role(Role::Status).child(text_bound(move || {
                            props.with(|p| {
                                if let Some(error) = &p.error {
                                    error.clone()
                                } else if p.loading {
                                    "Loading rows".into()
                                } else if p.streaming {
                                    "Generating rows…".into()
                                } else if p.rows.is_empty() {
                                    p.empty_text.clone()
                                } else {
                                    format!("{} rows", p.rows.len())
                                }
                            })
                        }))
                    },
                ))
                .child(show(move || can_retry && props.with(|p| p.error.is_some()), {
                    let retry = self.retry;
                    move || {
                        let retry = retry.clone();
                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                            .child(gui::text("Retry"))
                            .on_click(move |_| {
                                if let Some(retry) = &retry {
                                    let _called = retry.call(());
                                }
                            })
                    }
                }))
        })
        .into_element()
    }
}
