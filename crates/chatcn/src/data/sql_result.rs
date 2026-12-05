//! A query outcome with highlighted SQL, a windowed result, and CSV export.

use std::{fmt::Write, rc::Rc};

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Role, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::{DataTableColumn, DataTableKind, DataTableProps, DataTableRow, data_table};
use crate::content::{CodeBlockProps, code_block};
use crate::hooks::{use_copy, use_elapsed};
use crate::{Json, theme::use_chatcn};

/// Current query outcome.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SqlResultState {
    /// Waiting for the database.
    Running,
    /// The database returned rows.
    #[default]
    Done,
    /// The database rejected the query.
    Error,
    /// The query was canceled.
    Canceled,
}

/// A diagnostic reported by a database.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SqlResultError {
    /// Main diagnostic.
    pub message: String,
    /// One-based character offset, using the SQL sent to the database.
    pub position: Option<usize>,
    /// Database severity.
    pub severity: Option<String>,
    /// Extra diagnostic context.
    pub detail: Option<String>,
    /// Suggested repair.
    pub hint: Option<String>,
    /// Database error code.
    pub code: Option<String>,
}

impl SqlResultError {
    /// Create a diagnostic from its main message.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            ..Self::default()
        }
    }

    setters!(
        position: Option<usize>, severity: Option<String>, detail: Option<String>,
        hint: Option<String>, code: Option<String>,
    );
}

/// Current query, result snapshot and presentation settings.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SqlResultProps {
    /// Source the database executed.
    pub query: String,
    /// Current outcome.
    pub state: SqlResultState,
    /// Connection or database label.
    pub database: String,
    /// Optional explicit columns. Otherwise infer from the first row.
    pub columns: Vec<DataTableColumn>,
    /// Records with stable identities, holding either arrays or objects.
    pub rows: Rc<Vec<DataTableRow>>,
    /// Total when only part of the result is loaded.
    pub row_count: Option<usize>,
    /// Completed query duration.
    pub duration_ms: Option<u64>,
    /// Optional start in the gui clock domain, in milliseconds.
    pub started_at_ms: Option<u64>,
    /// Diagnostic, if any.
    pub error: Option<SqlResultError>,
    /// Current page and page size for an externally paged result.
    pub page: Option<(usize, usize)>,
    /// Maximum result body height in pixels.
    pub max_height: f32,
    /// Number of visible SQL lines before disclosure.
    pub collapse_after: Option<usize>,
    /// Open cells longer than this limit in a full-value popover.
    pub truncate_after: Option<usize>,
    /// Show row numbers counting through server pages.
    pub show_row_numbers: bool,
    /// Suggested filename for CSV exports.
    pub export_filename: String,
    /// Hide export actions.
    pub hide_export: bool,
    /// Remove the surrounding card border.
    pub plain: bool,
}

impl Default for SqlResultProps {
    fn default() -> Self {
        Self {
            query: String::new(),
            state: SqlResultState::Done,
            database: String::new(),
            columns: Vec::new(),
            rows: Rc::default(),
            row_count: None,
            duration_ms: None,
            started_at_ms: None,
            error: None,
            page: None,
            max_height: 360.0,
            collapse_after: Some(6),
            truncate_after: Some(48),
            show_row_numbers: true,
            export_filename: "query.csv".into(),
            hide_export: false,
            plain: false,
        }
    }
}

impl SqlResultProps {
    setters!(
        query: String, state: SqlResultState, database: String, columns: Vec<DataTableColumn>,
        row_count: Option<usize>, duration_ms: Option<u64>, started_at_ms: Option<u64>, error: Option<SqlResultError>,
        page: Option<(usize, usize)>, max_height: f32, collapse_after: Option<usize>, truncate_after: Option<usize>,
        show_row_numbers: bool, export_filename: String,
        hide_export: bool, plain: bool,
    );

    /// Supply a snapshot without copying its records.
    #[must_use]
    pub fn rows(mut self, rows: impl Into<Rc<Vec<DataTableRow>>>) -> Self {
        self.rows = rows.into();
        self
    }

    fn columns_in_order(&self) -> Vec<DataTableColumn> {
        let inferred = || {
            let Some(row) = self.rows.first() else {
                return Vec::new();
            };
            if let Some(object) = row.cells.as_object() {
                return object
                    .iter()
                    .map(|(name, sample)| inferred_column(name.clone(), sample))
                    .collect();
            }
            row.cells.as_array().map_or_else(Vec::new, |cells| {
                cells
                    .iter()
                    .enumerate()
                    .map(|(i, sample)| inferred_column(format!("Column {}", i.saturating_add(1)), sample))
                    .collect()
            })
        };
        let columns = if self.columns.is_empty() {
            inferred()
        } else {
            self.columns.clone()
        };
        columns
            .into_iter()
            .enumerate()
            .map(|(i, col)| col.position(Some(i)).truncate_after(self.truncate_after))
            .collect()
    }

    fn total(&self) -> usize {
        self.row_count.unwrap_or_default().max(self.rows.len())
    }
}

fn inferred_column(name: String, sample: &Json) -> DataTableColumn {
    let kind = if sample.is_number() {
        DataTableKind::Number
    } else {
        DataTableKind::Text
    };
    DataTableColumn::new(name.clone(), name).kind(kind)
}

fn field(out: &mut String, value: &str) {
    if value.contains([',', '"', '\r', '\n']) {
        out.push('"');
        for ch in value.chars() {
            if ch == '"' {
                out.push('"');
            }
            out.push(ch);
        }
        out.push('"');
    } else {
        out.push_str(value);
    }
}

/// Encode the supplied columns and rows as CSV. Null and absent values encode as empty fields.
#[must_use]
pub fn sql_result_to_csv(props: &SqlResultProps) -> String {
    let columns = props.columns_in_order();
    let mut out = String::new();
    if columns.is_empty() {
        return out;
    }
    for (index, col) in columns.iter().enumerate() {
        if index != 0 {
            out.push(',');
        }
        field(&mut out, &col.header);
    }
    out.push_str("\r\n");
    for row in props.rows.iter() {
        for (index, col) in columns.iter().enumerate() {
            if index != 0 {
                out.push(',');
            }
            if let Some(value) = col.cell(row).filter(|value| !value.is_null()) {
                if let Some(value) = value.as_str() {
                    field(&mut out, value);
                } else {
                    field(&mut out, &value.to_string());
                }
            }
        }
        out.push_str("\r\n");
    }
    out
}

fn error_location(query: &str, position: Option<usize>) -> Option<(usize, usize)> {
    let position = position?.checked_sub(1)?;
    let (mut line, mut column) = (1_usize, 1_usize);
    let mut chars = query.chars();
    for _ in 0..position {
        if chars.next()? == '\n' {
            line = line.saturating_add(1);
            column = 1;
        } else {
            column = column.saturating_add(1);
        }
    }
    Some((line, column))
}

/// A SQL Result being configured.
#[must_use]
pub struct SqlResult {
    props: gui::value::Value<SqlResultProps>,
    retry: Option<Callback<()>>,
    cancel: Option<Callback<()>>,
    page: Option<Callback<usize>>,
    download: Option<Callback<(String, String)>>,
}

/// Display query text and its latest result.
pub fn sql_result<M>(props: impl IntoValue<SqlResultProps, M>) -> SqlResult {
    SqlResult {
        props: props.into_value(),
        retry: None,
        cancel: None,
        page: None,
        download: None,
    }
}

impl SqlResult {
    /// Handle retry after failure or cancellation.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Handle cancellation of an in-flight query.
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.cancel = Some(Callback::new(move |()| f()));
        self
    }

    /// Request the given one-based page from the caller.
    pub fn on_page_change(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.page = Some(f.into());
        self
    }

    /// Save CSV through the application, receiving its name and contents.
    pub fn on_download(mut self, f: impl Fn(String, String) + 'static) -> Self {
        self.download = Some(Callback::new(move |(name, csv)| f(name, csv)));
        self
    }
}

fn action(label: &'static str, name: &'static str, callback: Callback<()>) -> shadcn::Button {
    button(ButtonVariant::Outline, ButtonSize::Sm)
        .named(name)
        .child(text(label))
        .on_click(move |_| {
            let _called = callback.call(());
        })
}

fn page_number(props: &SqlResultProps) -> Option<(usize, usize)> {
    let (page, size) = props.page?;
    if size == 0 {
        return None;
    }
    let end = props.total().div_ceil(size).max(1);
    Some((page.clamp(1, end), end))
}

fn page_buttons(data: Computed<SqlResultProps>, cb: Callback<usize>) -> Div {
    div()
        .display(Display::Flex)
        .gap(8.0)
        .align_items(Align::Center)
        .children([false, true].map(|next| {
            let cb = cb.clone();
            let target = move || {
                data.with(|p| {
                    let (page, end) = page_number(p)?;
                    if next {
                        (page < end).then(|| page.saturating_add(1))
                    } else {
                        (page > 1).then(|| page.saturating_sub(1))
                    }
                })
            };
            button(ButtonVariant::Outline, ButtonSize::Sm)
                .named(if next { "sql-result-next" } else { "sql-result-previous" })
                .child(text(if next { "Next" } else { "Previous" }))
                .disabled(move || target().is_none())
                .on_click(move |_| {
                    if let Some(page) = gui::untracked(target) {
                        let _called = cb.call(page);
                    }
                })
        }))
}

impl IntoElement for SqlResult {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let state = move || data.with(|p| p.state);
            let c = use_chatcn();
            let elapsed = use_elapsed(move || state() == SqlResultState::Running);
            let copy = use_copy();
            let retry = self.retry.clone();
            let cancel = self.cancel.clone();
            let page = self.page.clone();
            let download = self.download;
            let can_retry = retry.is_some();
            let can_cancel = cancel.is_some();
            let can_page = page.is_some();
            div()
                .named("sql-result")
                .role(Role::Group)
                .aria_label("SQL result")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .padding(12.0)
                .text_size(13.0)
                .border(move || if data.with(|p| p.plain) { 0.0 } else { 1.0 })
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.md)
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            if p.database.is_empty() {
                                "SQL query".into()
                            } else {
                                p.database.clone()
                            }
                        })
                    })
                    .font_weight(600),
                )
                .child(code_block(
                    CodeBlockProps::default()
                        .code(move || data.with(|p| p.query.clone()))
                        .language("sql".to_owned())
                        .collapse_after(move || data.with(|p| p.collapse_after))
                        .highlight_lines(move || {
                            data.with(|p| {
                                error_location(&p.query, p.error.as_ref().and_then(|e| e.position))
                                    .map_or_else(Vec::new, |(line, _)| vec![line])
                            })
                        }),
                ))
                .child(
                    text_bound(move || {
                        data.with(|p| match p.state {
                            SqlResultState::Running => "Running query".into(),
                            SqlResultState::Canceled => "Query canceled".into(),
                            SqlResultState::Error => "Query failed".into(),
                            SqlResultState::Done if p.rows.len() < p.total() => {
                                format!("Showing {} of {} rows", p.rows.len(), p.total())
                            }
                            SqlResultState::Done => format!("Query returned {} rows", p.rows.len()),
                        })
                    })
                    .named("sql-result-status")
                    .role(Role::Status),
                )
                .child(
                    text_bound(move || {
                        if state() == SqlResultState::Running {
                            let seconds = elapsed.seconds();
                            let offset = data.with(|p| p.started_at_ms).map_or(0, |start| {
                                let now = gui::clock::current_nanos().saturating_div(1_000_000);
                                now.saturating_sub(start).saturating_div(1_000)
                            });
                            format!("{} s", seconds.max(offset))
                        } else {
                            data.with(|p| p.duration_ms)
                                .map_or_else(String::new, |ms| format!("{ms} ms"))
                        }
                    })
                    .named("sql-result-duration"),
                )
                .child(show(
                    move || state() == SqlResultState::Error,
                    move || {
                        text_bound(move || {
                            data.with(|p| {
                                let Some(error) = &p.error else { return String::new() };
                                let mut message = error.message.clone();
                                if let Some((line, column)) = error_location(&p.query, error.position) {
                                    let _written = write!(message, " (line {line}, column {column})");
                                }
                                for detail in [&error.severity, &error.code, &error.detail, &error.hint]
                                    .into_iter()
                                    .flatten()
                                {
                                    message.push('\n');
                                    message.push_str(detail);
                                }
                                message
                            })
                        })
                        .named("sql-result-error")
                        .role(Role::Alert)
                        .text_color(move || c.get().status.red.fg)
                    },
                ))
                .child(show(
                    move || state() == SqlResultState::Done,
                    move || {
                        data_table(move || {
                            data.with(|p| {
                                DataTableProps::default()
                                    .title(None)
                                    .show_status(false)
                                    .plain(true)
                                    .density_toggle(false)
                                    .max_height(p.max_height)
                                    .columns(p.columns_in_order())
                                    .total_rows(Some(p.total()))
                                    .row_number_offset(p.show_row_numbers.then(|| {
                                        p.page
                                            .map_or(0, |(page, size)| page.saturating_sub(1).saturating_mul(size))
                                    }))
                                    .rows(p.rows.clone())
                            })
                        })
                    },
                ))
                .child(show(
                    move || state() == SqlResultState::Running && can_cancel,
                    move || {
                        cancel
                            .clone()
                            .map(|cancel| action("Cancel query", "sql-result-cancel", cancel))
                    },
                ))
                .child(show(
                    move || matches!(state(), SqlResultState::Error | SqlResultState::Canceled) && can_retry,
                    move || {
                        retry
                            .clone()
                            .map(|retry| action("Retry query", "sql-result-retry", retry))
                    },
                ))
                .child(show(
                    move || state() == SqlResultState::Done && can_page && data.with(page_number).is_some(),
                    move || page.clone().map(|page| page_buttons(data, page)),
                ))
                .child(show(
                    move || state() == SqlResultState::Done && data.with(|p| !p.hide_export && !p.rows.is_empty()),
                    move || {
                        let download = download.clone();
                        div()
                            .display(Display::Flex)
                            .gap(8.0)
                            .child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("sql-result-copy")
                                    .child(text_bound(move || {
                                        if copy.copied() {
                                            "Copied".into()
                                        } else {
                                            "Copy CSV".into()
                                        }
                                    }))
                                    .on_click(move |_| copy.copy(data.with_untracked(sql_result_to_csv))),
                            )
                            .child(download.map(|cb| {
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("sql-result-download")
                                    .child(text("Download CSV"))
                                    .on_click(move |_| {
                                        let payload =
                                            data.with_untracked(|p| (p.export_filename.clone(), sql_result_to_csv(p)));
                                        let _called = cb.call(payload);
                                    })
                            }))
                    },
                ))
        })
        .into_element()
    }
}
