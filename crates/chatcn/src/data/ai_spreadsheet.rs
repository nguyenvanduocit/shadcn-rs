//! A virtual grid with application-owned generation and per-cell status.

use std::{collections::BTreeMap, rc::Rc};

use gui::component::{each, once, show};
use gui::list::ListState;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Element, Key, Model, NamedKey, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::{DataTableColumn, DataTableRow};
use crate::{Json, hooks::use_copy, theme::use_chatcn};

/// Width of the row-index column, in pixels. Every head and cell sets its
/// column's width, so the header and each windowed row line up without a
/// shared grid.
const INDEX: f32 = 44.0;

/// Generation rules for an AI column.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SheetPrompt {
    /// Instruction given to the model.
    pub prompt: String,
    /// Optional model label.
    pub model: Option<String>,
}

impl SheetPrompt {
    setters!(prompt: String, model: Option<String>);
}

/// A spreadsheet column and its optional AI instruction.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SheetColumn {
    /// Column key, label, format and width.
    pub column: DataTableColumn,
    /// Generation rules for this column.
    pub ai: Option<SheetPrompt>,
    /// Optional fill totals from the same data source as the cell updates.
    pub progress: Option<SheetProgress>,
}

impl SheetColumn {
    /// A regular spreadsheet column.
    #[must_use]
    pub fn new(column: DataTableColumn) -> Self {
        Self {
            column,
            ai: None,
            progress: None,
        }
    }
    setters!(ai: Option<SheetPrompt>, progress: Option<SheetProgress>);
}

/// Column fill totals, supplied independently of the virtual row window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SheetProgress {
    /// Rows still waiting or generating.
    pub pending: usize,
    /// Rows successfully filled.
    pub done: usize,
    /// Rows that failed.
    pub failed: usize,
    /// Rows that were skipped.
    pub skipped: usize,
}

impl SheetProgress {
    setters!(pending: usize, done: usize, failed: usize, skipped: usize);

    fn label(self) -> String {
        format!(
            "{} filled · {} pending · {} failed · {} skipped",
            self.done, self.pending, self.failed, self.skipped
        )
    }
}

/// The phase reported for an AI cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetCellStatus {
    /// No generation requested.
    #[default]
    Idle,
    /// Waiting for a model.
    Queued,
    /// Generating a value.
    Running,
    /// A result is ready.
    Done,
    /// The generation failed.
    Failed,
    /// The caller skipped the row.
    Skipped,
}

/// Updates for one AI cell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct AiSheetCell {
    /// Current phase.
    pub status: SheetCellStatus,
    /// Current or completed value.
    pub value: Option<Json>,
    /// Error or skip reason.
    pub reason: Option<String>,
    /// Progress percentage when known.
    pub progress: Option<u8>,
}

impl AiSheetCell {
    setters!(status: SheetCellStatus, value: Option<Json>, reason: Option<String>, progress: Option<u8>);
}

/// Stable address of a grid cell. A missing row identifies its header.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SheetAddress {
    /// Stable row id, or the column header.
    pub row: Option<u64>,
    /// Stable column id.
    pub column: String,
}

impl SheetAddress {
    /// An address in the header or the body.
    #[must_use]
    pub fn new(row: Option<u64>, column: impl Into<String>) -> Self {
        Self {
            row,
            column: column.into(),
        }
    }
}

/// Which cells a fill should generate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetFillScope {
    /// Fill every row.
    All,
    /// Fill missing values.
    Empty,
    /// Retry failed cells.
    Failed,
}

/// AI cell snapshots, indexed by column id then row id.
pub type AiSheetCells = BTreeMap<String, BTreeMap<u64, AiSheetCell>>;

/// Data and load state of the grid.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AiSpreadsheetProps {
    /// Sheet title.
    pub title: String,
    /// Column definitions.
    pub columns: Vec<SheetColumn>,
    /// Windowable row snapshot.
    pub rows: Rc<Vec<DataTableRow>>,
    /// Sparse AI status updates.
    pub cells: Rc<AiSheetCells>,
    /// Maximum body height.
    pub max_height: f32,
    /// View without generation controls.
    pub disabled: bool,
    /// Waiting for data.
    pub loading: bool,
    /// Data load error.
    pub error: Option<String>,
    /// Empty body label.
    pub empty_text: String,
}

impl Default for AiSpreadsheetProps {
    fn default() -> Self {
        Self {
            title: "AI spreadsheet".into(),
            columns: Vec::new(),
            rows: Rc::default(),
            cells: Rc::default(),
            max_height: 360.0,
            disabled: false,
            loading: false,
            error: None,
            empty_text: "No rows".into(),
        }
    }
}

impl AiSpreadsheetProps {
    setters!(
        title: String, columns: Vec<SheetColumn>, max_height: f32, disabled: bool, loading: bool,
        error: Option<String>, empty_text: String,
    );
    /// Supply indexed rows.
    #[must_use]
    pub fn rows(mut self, rows: impl Into<Rc<Vec<DataTableRow>>>) -> Self {
        self.rows = rows.into();
        self
    }
    /// Supply sparse generation updates.
    #[must_use]
    pub fn cells(mut self, cells: impl Into<Rc<AiSheetCells>>) -> Self {
        self.cells = cells.into();
        self
    }
}

type FillCallback = Callback<(String, String, SheetFillScope)>;
type PromptCallback = Callback<(String, String)>;

/// A spreadsheet with callback-driven generation.
#[must_use]
pub struct AiSpreadsheet {
    props: gui::value::Value<AiSpreadsheetProps>,
    active: Bind<Option<SheetAddress>>,
    fill: Option<FillCallback>,
    prompt: Option<PromptCallback>,
    retry_row: Option<Callback<SheetAddress>>,
    stop: Option<Callback<String>>,
    add: Option<Callback<()>>,
    retry: Option<Callback<()>>,
}

/// Build the AI spreadsheet from rows and a sparse status map.
pub fn ai_spreadsheet<M>(props: impl IntoValue<AiSpreadsheetProps, M>) -> AiSpreadsheet {
    AiSpreadsheet {
        props: props.into_value(),
        active: Bind::default_value(None),
        fill: None,
        prompt: None,
        retry_row: None,
        stop: None,
        add: None,
        retry: None,
    }
}

impl AiSpreadsheet {
    /// Bind the active address to an application model.
    pub fn active_cell(mut self, model: impl Into<Model<Option<SheetAddress>>>) -> Self {
        self.active = self.active.with_model(model);
        self
    }
    /// Set the initial address.
    pub fn default_active_cell(mut self, address: SheetAddress) -> Self {
        self.active = self.active.with_default(Some(address));
        self
    }
    /// Hear changes to the active address.
    pub fn on_active_cell_change(mut self, f: impl Fn(Option<SheetAddress>) + 'static) -> Self {
        self.active = self.active.on_change(f);
        self
    }
    /// Fill a column with the specified prompt and row scope.
    pub fn on_fill_column(mut self, f: impl Fn(String, String, SheetFillScope) + 'static) -> Self {
        self.fill = Some(Callback::new(move |(column, prompt, scope)| f(column, prompt, scope)));
        self
    }
    /// Save a column's prompt.
    pub fn on_prompt_change(mut self, f: impl Fn(String, String) + 'static) -> Self {
        self.prompt = Some(Callback::new(move |(column, prompt)| f(column, prompt)));
        self
    }
    /// Retry a failed cell.
    pub fn on_retry_row(mut self, f: impl Fn(SheetAddress) + 'static) -> Self {
        self.retry_row = Some(f.into());
        self
    }
    /// Stop outstanding work in a column.
    pub fn on_stop_column(mut self, f: impl Fn(String) + 'static) -> Self {
        self.stop = Some(f.into());
        self
    }
    /// Request another column.
    pub fn on_add_column(mut self, f: impl Fn() + 'static) -> Self {
        self.add = Some(Callback::new(move |()| f()));
        self
    }
    /// Retry loading sheet data.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.retry = Some(Callback::new(move |()| f()));
        self
    }
}

fn cell_value(props: &AiSpreadsheetProps, row: &DataTableRow, column: &DataTableColumn) -> String {
    let update = props.cells.get(&column.id).and_then(|cells| cells.get(&row.id));
    let value = update.and_then(|cell| cell.value.as_ref()).or_else(|| column.cell(row));
    super::data_table::cell_text(column, value)
}

fn cell_label(props: &AiSpreadsheetProps, row: &DataTableRow, column: &DataTableColumn) -> String {
    let value = cell_value(props, row, column);
    match props.cells.get(&column.id).and_then(|cells| cells.get(&row.id)) {
        Some(AiSheetCell {
            status: SheetCellStatus::Queued,
            ..
        }) => "Queued".into(),
        Some(AiSheetCell {
            status: SheetCellStatus::Running,
            progress,
            ..
        }) => {
            let progress = progress.map_or_else(String::new, |p| format!(" {}%", p.min(100)));
            if value == "NULL" {
                format!("Generating{progress}")
            } else {
                format!("{value} · Generating{progress}")
            }
        }
        Some(AiSheetCell {
            status: SheetCellStatus::Failed,
            reason,
            ..
        }) => format!("Failed · {}", reason.as_deref().unwrap_or("Retry this cell")),
        Some(AiSheetCell {
            status: SheetCellStatus::Skipped,
            reason,
            ..
        }) => format!("Skipped · {}", reason.as_deref().unwrap_or("No generation requested")),
        _ => value,
    }
}

fn prompt_editor(
    data: Computed<AiSpreadsheetProps>,
    column: String,
    opened: Signal<Option<String>>,
    fill: Option<FillCallback>,
    save: Option<PromptCallback>,
    stop: Option<Callback<String>>,
) -> impl IntoElement {
    once::component(move || {
        let original = data.with_untracked(|p| {
            p.columns
                .iter()
                .find(|c| c.column.id == column)
                .and_then(|c| c.ai.as_ref())
                .map(|ai| ai.prompt.clone())
        });
        let draft = Signal::new(original.unwrap_or_default());
        let actions = [
            ("Fill all", SheetFillScope::All),
            ("Fill empty", SheetFillScope::Empty),
            ("Retry failed", SheetFillScope::Failed),
        ];
        let send = {
            let column = column.clone();
            move |scope| {
                if data.with_untracked(|p| {
                    p.disabled || !p.columns.iter().any(|c| c.column.id == column && c.ai.is_some())
                }) {
                    return;
                }
                let prompt = draft.get_untracked();
                if !prompt.trim().is_empty()
                    && let Some(fill) = &fill
                {
                    let _called = fill.call((column.clone(), prompt, scope));
                    opened.set(None);
                }
            }
        };
        let shortcut = send.clone();
        let save_id = column.clone();
        div()
            .named("ai-spreadsheet-prompt")
            .role(Role::Group)
            .aria_label(format!("Prompt for {column}"))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .on_key_down(move |e| match e.key {
                Key::Named(NamedKey::Escape) => {
                    opened.set(None);
                    true
                }
                Key::Named(NamedKey::Enter) if e.modifiers.primary() => {
                    shortcut(SheetFillScope::All);
                    true
                }
                _ => false,
            })
            .child(
                shadcn::textarea()
                    .named("ai-spreadsheet-instruction")
                    .height(90.0)
                    .model(draft),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .gap(6.0)
                    .children(actions.map(|(label, scope)| {
                        let send = send.clone();
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .child(text(label))
                            .disabled(move || data.with(|p| p.disabled) || draft.with(|v| v.trim().is_empty()))
                            .on_click(move |_| send(scope))
                    }))
                    .child(save.map(|save| {
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .child(text("Save prompt"))
                            .on_click(move |_| {
                                if !data.with_untracked(|p| p.disabled) {
                                    let _called = save.call((save_id.clone(), draft.get_untracked()));
                                    opened.set(None);
                                }
                            })
                    }))
                    .child(stop.map(|stop| {
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .child(text("Stop column"))
                            .on_click(move |_| {
                                if !data.with_untracked(|p| p.disabled) {
                                    let _called = stop.call(column.clone());
                                    opened.set(None);
                                }
                            })
                    })),
            )
    })
}

impl IntoElement for AiSpreadsheet {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let columns = Computed::new(move || data.with(|p| p.columns.clone()));
            let rows = Computed::new(move || data.with(|p| p.rows.clone()));
            let active = once::use_model(self.active.clone());
            let active_node = gui::NodeRef::new();
            let grid_focus = gui::FocusHandle::new();
            let index_hint = Signal::new(None::<usize>);
            let opened = Signal::new(None::<String>);
            let list = ListState::new(32.0);
            let copy = use_copy();
            let c = use_chatcn();
            let retry_row = self.retry_row.clone();
            let choose = move |row: Option<usize>, column: &str| {
                let id = row.and_then(|row| rows.with_untracked(|rows| rows.get(row).map(|r| r.id)));
                index_hint.set(row);
                active.set(Some(SheetAddress::new(id, column)));
                if let Some(row) = row {
                    list.scroll_into_view(u64::try_from(row).unwrap_or_default());
                }
            };
            let on_key = move |e: &gui::KeyEvent| {
                let address = active.get_untracked().flatten();
                let Some((col_at, col_count, column)) = columns.with_untracked(|cols| {
                    let at = address
                        .as_ref()
                        .and_then(|a| cols.iter().position(|c| c.column.id == a.column))
                        .unwrap_or(0);
                    Some((at, cols.len(), cols.get(at)?.clone()))
                }) else {
                    return false;
                };
                let row_id = address.and_then(|a| a.row);
                let row = row_id.and_then(|id| {
                    rows.with_untracked(|rows| {
                        if let Some(index) = index_hint.get_untracked()
                            && rows.get(index).is_some_and(|r| r.id == id)
                        {
                            Some(index)
                        } else {
                            rows.iter().position(|r| r.id == id)
                        }
                    })
                });
                let last = rows.with_untracked(|rows| rows.len().checked_sub(1));
                let mut col = col_at;
                let mut next = row;
                let disabled = data.with_untracked(|p| p.disabled);
                if e.modifiers.primary() && matches!(&e.key, Key::Character(key) if key.eq_ignore_ascii_case("c")) {
                    let value = row.map_or_else(
                        || column.column.header.clone(),
                        |index| {
                            data.with_untracked(|p| {
                                p.rows
                                    .get(index)
                                    .map_or_else(String::new, |row| cell_value(p, row, &column.column))
                            })
                        },
                    );
                    copy.copy(value);
                    return true;
                }
                match e.key {
                    Key::Named(NamedKey::ArrowLeft) => col = col.saturating_sub(1),
                    Key::Named(NamedKey::ArrowRight) => col = col.saturating_add(1).min(col_count.saturating_sub(1)),
                    Key::Named(NamedKey::ArrowUp) => next = row.and_then(|i| i.checked_sub(1)),
                    Key::Named(NamedKey::ArrowDown) => {
                        next = last.map(|last| row.map_or(0, |i| i.saturating_add(1).min(last)))
                    }
                    Key::Named(NamedKey::PageUp) => next = row.map(|i| i.saturating_sub(10)),
                    Key::Named(NamedKey::PageDown) => {
                        next = last.map(|last| row.map_or(0, |i| i.saturating_add(10).min(last)))
                    }
                    Key::Named(NamedKey::Home) => {
                        col = 0;
                        if e.modifiers.primary() {
                            next = None;
                        }
                    }
                    Key::Named(NamedKey::End) => {
                        col = col_count.saturating_sub(1);
                        if e.modifiers.primary() {
                            next = last;
                        }
                    }
                    Key::Named(NamedKey::Enter) if !disabled && row.is_none() && column.ai.is_some() => {
                        opened.set(Some(column.column.id));
                        return true;
                    }
                    Key::Named(NamedKey::Enter) if !disabled => {
                        if let Some(id) = row_id
                            && let Some(retry) = &retry_row
                            && data.with_untracked(|p| {
                                p.cells
                                    .get(&column.column.id)
                                    .and_then(|c| c.get(&id))
                                    .is_some_and(|c| c.status == SheetCellStatus::Failed)
                            })
                        {
                            let _called = retry.call(SheetAddress::new(Some(id), column.column.id));
                            return true;
                        }
                        return false;
                    }
                    _ => return false,
                }
                if let Some(column) = columns.with_untracked(|cols| cols.get(col).map(|c| c.column.id.clone())) {
                    choose(next, &column);
                }
                true
            };
            let count = move || {
                data.with(|p| {
                    if p.loading || p.error.is_some() {
                        0
                    } else {
                        p.rows.len()
                    }
                })
            };
            let headers = each(
                move || columns.get(),
                |col| col.column.id.clone(),
                move |col| {
                    shadcn::table_head(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .child(text_bound(move || col.with_item(|c| c.column.header.clone())))
                            .child(show(
                                move || col.with_item(|c| c.progress.is_some()),
                                move || {
                                    let fraction = move || {
                                        col.with_item(|c| {
                                            c.progress.map_or(0.0, |p| {
                                                let total = p
                                                    .done
                                                    .saturating_add(p.failed)
                                                    .saturating_add(p.skipped)
                                                    .saturating_add(p.pending);
                                                let finished = total.saturating_sub(p.pending);
                                                super::parts::px32(
                                                    100.0 * super::parts::fl(finished) / super::parts::fl(total.max(1)),
                                                )
                                            })
                                        })
                                    };
                                    div()
                                        .named("ai-spreadsheet-fill-rail")
                                        .height(2.0)
                                        .background(move || c.get().inset)
                                        .aria_label(move || col.with_item(|c| c.progress.map(SheetProgress::label)))
                                        .child(
                                            div()
                                                .height(pct(100.0))
                                                .width(move || pct(fraction()))
                                                .background(move || c.get().status.blue.fg),
                                        )
                                },
                            )),
                    )
                    .named("ai-spreadsheet-header")
                    .width(move || px(col.with_item(|c| f32::from(c.column.width))))
                    .node_ref(move || {
                        active
                            .get()
                            .flatten()
                            .filter(|a| a.row.is_none() && a.column == col.key())
                            .map(|_| active_node)
                    })
                    .on_click(move |_| {
                        grid_focus.focus();
                        choose(None, &col.key());
                        if !data.with_untracked(|p| p.disabled) && col.item_untracked().ai.is_some() {
                            opened.set(Some(col.key()));
                        }
                    })
                },
            );
            let body = shadcn::table_body_virtual(
                &list,
                move || u64::try_from(count()).unwrap_or_default(),
                move |i| {
                    rows.with(|rows| {
                        usize::try_from(i)
                            .ok()
                            .and_then(|i| rows.get(i))
                            .map_or(i, |row| row.id)
                    })
                },
                move |row| {
                    shadcn::table_row(false)
                        .height(32.0)
                        .child(
                            shadcn::table_cell(text_bound(move || row.index().saturating_add(1).to_string()))
                                .role(Role::RowHeader)
                                .text_color(move || c.get().fg_muted)
                                .tabular_nums(true)
                                .width(INDEX),
                        )
                        .child(each(
                            move || columns.get(),
                            |col| col.column.id.clone(),
                            move |col| {
                                let selected = move || {
                                    active
                                        .get()
                                        .flatten()
                                        .is_some_and(|a| a.row == Some(row.key()) && a.column == col.key())
                                };
                                let progress = move || {
                                    data.with(|p| {
                                        p.cells
                                            .get(&col.key())
                                            .and_then(|cells| cells.get(&row.key()))
                                            .filter(|cell| cell.status == SheetCellStatus::Running)
                                            .and_then(|cell| cell.progress)
                                    })
                                };
                                shadcn::table_cell(
                                    div()
                                        .child(text_bound(move || {
                                            data.with(|p| {
                                                let Some(index) = usize::try_from(row.index()).ok() else {
                                                    return String::new();
                                                };
                                                p.rows.get(index).map_or_else(String::new, |row| {
                                                    col.with_item(|c| cell_label(p, row, &c.column))
                                                })
                                            })
                                        }))
                                        .child(show(
                                            move || progress().is_some(),
                                            move || {
                                                div()
                                                    .named("ai-spreadsheet-progress")
                                                    .height(1.0)
                                                    .width(move || pct(f32::from(progress().unwrap_or(0).min(100))))
                                                    .background(move || c.get().status.blue.fg)
                                            },
                                        )),
                                )
                                .named("ai-spreadsheet-cell")
                                .width(move || px(col.with_item(|c| f32::from(c.column.width))))
                                .role(Role::Cell)
                                .node_ref(move || selected().then_some(active_node))
                                .overflow(Overflow::Hidden)
                                .background(move || if selected() { c.get().fill_active } else { c.get().bg })
                                .on_click(move |_| {
                                    grid_focus.focus();
                                    choose(usize::try_from(row.index_untracked()).ok(), &col.key());
                                })
                            },
                        ))
                },
            )
            .height(move || {
                (super::parts::px32(super::parts::fl(count())) * 32.0).min(data.with(|p| p.max_height.max(0.0)))
            });
            let add = self.add;
            let retry = self.retry;
            let can_retry = retry.is_some();
            let fill = self.fill;
            let prompt = self.prompt;
            let stop = self.stop;
            div()
                .named("ai-spreadsheet")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.md)
                .background(move || c.get().card)
                .padding(8.0)
                .on_key_down(on_key)
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                        .child(text_bound(move || format!("{} rows", count())).text_color(move || c.get().fg_muted)),
                )
                .child(
                    shadcn::table_virtual()
                        .role(Role::Grid)
                        .track_focus(grid_focus)
                        .active_descendant(move || active.get().flatten().map(|_| active_node))
                        .aria_label("AI spreadsheet")
                        .aria_row_count(move || count().saturating_add(1))
                        .child(shadcn::table_header([shadcn::table_row(false)
                            .child(shadcn::table_head(text("#")).width(INDEX))
                            .child(headers)]))
                        .child(body),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            if let Some(error) = &p.error {
                                error.clone()
                            } else if p.loading {
                                "Loading sheet".into()
                            } else if p.rows.is_empty() {
                                p.empty_text.clone()
                            } else {
                                String::new()
                            }
                        })
                    })
                    .role(Role::Status),
                )
                .child(add.map(|add| {
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .child(text("Add column"))
                        .disabled(move || data.with(|p| p.disabled))
                        .on_click(move |_| {
                            if !data.with_untracked(|p| p.disabled) {
                                let _called = add.call(());
                            }
                        })
                }))
                .child(show(
                    move || can_retry && data.with(|p| p.error.is_some()),
                    move || {
                        let retry = retry.clone();
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .child(text("Retry loading"))
                            .on_click(move |_| {
                                if let Some(retry) = &retry {
                                    let _called = retry.call(());
                                }
                            })
                    },
                ))
                .child(gui::component::dynamic_view(
                    move || {
                        opened.get().filter(|id| {
                            data.with(|p| !p.disabled && p.columns.iter().any(|c| &c.column.id == id && c.ai.is_some()))
                        })
                    },
                    move |column: &Option<String>| {
                        column.clone().map(|column| {
                            prompt_editor(data, column, opened, fill.clone(), prompt.clone(), stop.clone())
                        })
                    },
                ))
        })
        .into_element()
    }
}
