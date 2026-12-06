//! Dataset table: an eval dataset edited in place. Each row has an input, an expected answer, tags and a split;
//! cells are fields that read as text until focused, each named by its column and row number. A split filter shows
//! the count of every split, so the balance between train, test and holdout stays in view. Add row appends an empty
//! row (its id never collides with one already there); Import asks the app for a file (`gui` has no file picker:
//! filed) and [`parse_dataset`] reads JSONL or CSV text into rows. Rows are controlled (`rows` with
//! `on_rows_change`) or kept by the table (`default_rows`); the rows are windowed by id.

use std::collections::BTreeSet;
use std::rc::Rc;

use gui::component::{once, show};
use gui::list::{ListRow, ListState, virtual_each};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, Icon, Role, Signal, Toggled, div, icon, key_of, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, native_select, native_select_option};

use super::scores_parts::keys;
use crate::Json;
use crate::data::parts::now;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Which split a row belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DatasetSplit {
    /// Training.
    #[default]
    Train,
    /// Test.
    Test,
    /// Held out.
    Holdout,
}

impl DatasetSplit {
    /// Every split, in filter order.
    pub const ALL: [Self; 3] = [Self::Train, Self::Test, Self::Holdout];

    /// Its name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Train => "Train",
            Self::Test => "Test",
            Self::Holdout => "Holdout",
        }
    }

    /// Its key, as JSONL and CSV write it.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Train => "train",
            Self::Test => "test",
            Self::Holdout => "holdout",
        }
    }

    /// The split a key names (any case).
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key().eq_ignore_ascii_case(s.trim()))
    }
}

/// One example of the dataset.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct DatasetRow {
    /// Unique id.
    pub id: String,
    /// The input.
    pub input: String,
    /// The expected output.
    pub expected: String,
    /// Tags.
    pub tags: Vec<String>,
    /// Its split.
    pub split: DatasetSplit,
}

impl DatasetRow {
    /// Row `id` with `input` and `expected`.
    #[must_use]
    pub fn new(id: impl Into<String>, input: impl Into<String>, expected: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            input: input.into(),
            expected: expected.into(),
            tags: Vec::new(),
            split: DatasetSplit::Train,
        }
    }
    setters!(tags: Vec<String>, split: DatasetSplit);
}

/// Why dataset text could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DatasetParseError {
    /// The line (from one) it failed at.
    pub line: usize,
    /// What was wrong.
    pub message: String,
}

impl std::fmt::Display for DatasetParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// Tags written as `a, b` (or a list in JSON).
fn tags_of(s: &str) -> Vec<String> {
    s.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A text field of a JSON object, numbers and booleans as written.
fn field(o: &serde_json::Map<String, Json>, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| match o.get(*k) {
        Some(Json::String(s)) => Some(s.clone()),
        Some(Json::Null) | None => None,
        Some(other) => Some(other.to_string()),
    })
}

/// One CSV record from `line`, with quoted fields (`""` is a quote). `None` when a quote is left open.
fn csv_record(line: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match (ch, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            ('"', true) => quoted = false,
            ('"', false) if cur.is_empty() => quoted = true,
            (',', false) => out.push(std::mem::take(&mut cur)),
            (c, _) => cur.push(c),
        }
    }
    if quoted {
        return None;
    }
    out.push(cur);
    Some(out)
}

/// CSV records of `text`: a quoted field may hold line breaks.
fn csv_records(text: &str) -> Result<Vec<(usize, Vec<String>)>, DatasetParseError> {
    let mut out = Vec::new();
    let mut pending = String::new();
    let mut start = 0;
    for (n, line) in text.lines().enumerate() {
        if pending.is_empty() {
            start = n.saturating_add(1);
            if line.trim().is_empty() {
                continue;
            }
            pending.push_str(line);
        } else {
            pending.push('\n');
            pending.push_str(line);
        }
        if let Some(rec) = csv_record(&pending) {
            out.push((start, rec));
            pending.clear();
        }
    }
    if pending.is_empty() {
        Ok(out)
    } else {
        Err(DatasetParseError {
            line: start,
            message: "a quoted field is never closed".to_owned(),
        })
    }
}

/// Rows from JSONL (one object per line: `input`, `expected` or `output`, `tags`, `split`, `id`) or CSV with a header
/// naming those columns. Ids missing from the text become `row-<n>`, never repeating one the text gave.
///
/// # Errors
///
/// The first line that is not an object (JSONL), a CSV without an `input` column, or a quote left open.
pub fn parse_dataset(text: &str) -> Result<Vec<DatasetRow>, DatasetParseError> {
    let first = text
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default()
        .trim_start();
    let mut rows: Vec<(Option<String>, DatasetRow)> = Vec::new();
    if first.starts_with('{') {
        for (n, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let err = |m: &str| DatasetParseError {
                line: n.saturating_add(1),
                message: m.to_owned(),
            };
            let v: Json = serde_json::from_str(line).map_err(|e| err(&e.to_string()))?;
            let Json::Object(o) = v else {
                return Err(err("not a JSON object"));
            };
            let tags = match o.get("tags") {
                Some(Json::Array(a)) => a.iter().filter_map(|t| t.as_str().map(str::to_owned)).collect(),
                Some(Json::String(s)) => tags_of(s),
                _ => Vec::new(),
            };
            let split = field(&o, &["split"])
                .and_then(|s| DatasetSplit::parse(&s))
                .unwrap_or_default();
            let mut row = DatasetRow::new(
                String::new(),
                field(&o, &["input"]).unwrap_or_default(),
                field(&o, &["expected", "output"]).unwrap_or_default(),
            );
            row.tags = tags;
            row.split = split;
            rows.push((field(&o, &["id"]), row));
        }
    } else {
        let mut records = csv_records(text)?.into_iter();
        let Some((_, head)) = records.next() else {
            return Ok(Vec::new());
        };
        let col = |name: &str| head.iter().position(|h| h.trim().eq_ignore_ascii_case(name));
        let Some(input) = col("input") else {
            return Err(DatasetParseError {
                line: 1,
                message: "no input column".to_owned(),
            });
        };
        let (expected, tags, split, id) = (
            col("expected").or_else(|| col("output")),
            col("tags"),
            col("split"),
            col("id"),
        );
        for (_, rec) in records {
            let at = |i: Option<usize>| i.and_then(|i| rec.get(i)).cloned().unwrap_or_default();
            let mut row = DatasetRow::new(String::new(), at(Some(input)), at(expected));
            row.tags = tags_of(&at(tags));
            row.split = DatasetSplit::parse(&at(split)).unwrap_or_default();
            rows.push((Some(at(id)).filter(|s| !s.is_empty()), row));
        }
    }
    // Every id the file gives is taken, so a fresh id never repeats one. A given id that an earlier row already uses
    // gets a fresh id too: two rows with one id would both resolve to the first.
    let mut taken: BTreeSet<String> = rows.iter().filter_map(|(id, _)| id.clone()).collect();
    let mut used: BTreeSet<String> = BTreeSet::new();
    Ok(rows
        .into_iter()
        .map(|(id, mut row)| {
            row.id = id.filter(|id| !used.contains(id)).unwrap_or_else(|| fresh_id(&taken));
            taken.insert(row.id.clone());
            used.insert(row.id.clone());
            row
        })
        .collect())
}

/// `row-<n>` for the least `n` not in `taken`.
fn fresh_id(taken: &BTreeSet<String>) -> String {
    let mut n = taken.len().saturating_add(1);
    loop {
        let id = format!("row-{n}");
        if !taken.contains(&id) {
            return id;
        }
        n = n.saturating_add(1);
    }
}

/// A dataset table's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DatasetTableProps {
    /// The rows, controlled; `None` lets the table keep them.
    pub rows: Option<Vec<DatasetRow>>,
    /// The first rows when the table keeps them.
    pub default_rows: Vec<DatasetRow>,
    /// Told every edit, with every row.
    pub on_rows_change: Option<Callback<Vec<DatasetRow>>>,
    /// Asked for a JSONL or CSV file; shows Import.
    pub on_import: Option<Callback<()>>,
    /// The table's height at most, px (480); rows past it scroll.
    pub max_height: f32,
}

impl Default for DatasetTableProps {
    fn default() -> Self {
        Self {
            rows: None,
            default_rows: Vec::new(),
            on_rows_change: None,
            on_import: None,
            max_height: 480.0,
        }
    }
}

impl DatasetTableProps {
    setters!(rows: Option<Vec<DatasetRow>>, default_rows: Vec<DatasetRow>, max_height: f32);

    /// Tell `f` every edit.
    #[must_use]
    pub fn on_rows_change(mut self, f: impl Fn(Vec<DatasetRow>) + 'static) -> Self {
        self.on_rows_change = Some(Callback::new(f));
        self
    }

    /// Show Import, calling `f`.
    #[must_use]
    pub fn on_import(mut self, f: impl Fn() + 'static) -> Self {
        self.on_import = Some(Callback::new(move |()| f()));
        self
    }
}

/// What a cell edits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Column {
    Input,
    Expected,
    Tags,
}

impl Column {
    const fn label(self) -> &'static str {
        match self {
            Self::Input => "Input",
            Self::Expected => "Expected",
            Self::Tags => "Tags",
        }
    }

    fn read(self, r: &DatasetRow) -> String {
        match self {
            Self::Input => r.input.clone(),
            Self::Expected => r.expected.clone(),
            Self::Tags => r.tags.join(", "),
        }
    }

    fn write(self, r: &mut DatasetRow, v: &str) {
        match self {
            Self::Input => v.clone_into(&mut r.input),
            Self::Expected => v.clone_into(&mut r.expected),
            Self::Tags => r.tags = tags_of(v),
        }
    }
}

/// An editable eval dataset (a value or a closure; every field may change while mounted).
pub fn dataset_table<M>(props: impl IntoValue<DatasetTableProps, M>) -> Element {
    let source = Rc::new(props.into_value());
    once::component(move || {
        let c = use_chatcn();
        let src = source.clone();
        let data = Computed::new(move || crate::read(&src));
        let local = Signal::new(gui::untracked(|| data.with(|p| p.default_rows.clone())));
        let rows = Computed::new(move || data.with(|p| p.rows.clone()).unwrap_or_else(|| local.get()));
        let filter: Signal<Option<DatasetSplit>> = Signal::new(None);
        // The rows shown, by key: the id and which repeat of it (rows an app hands over may share an id), counted over
        // every row so a row keeps its key when the filter changes.
        let shown = Computed::new(move || {
            let f = filter.get();
            rows.with(|r| {
                r.iter()
                    .zip(keys(r.iter().map(|x| x.id.as_str())))
                    .filter(|(x, _)| f.is_none_or(|s| x.split == s))
                    .map(|(_, k)| k)
                    .collect::<Vec<_>>()
            })
        });
        // The one way rows change: keep them when uncontrolled, tell the app (its handler read now).
        let s2 = source.clone();
        let commit: Rc<dyn Fn(Vec<DatasetRow>)> = Rc::new(move |next: Vec<DatasetRow>| {
            let p = now(&s2);
            if p.rows.is_none() {
                local.set(next.clone());
            }
            if let Some(f) = p.on_rows_change {
                let _ = f.call(next);
            }
        });
        let list = ListState::new(66.0);
        list.fit_rows(Some(gui::untracked(|| data.with(|p| p.max_height))));
        let _ = gui::watch(move || data.with(|p| p.max_height), move |h, _| list.fit_rows(Some(*h)));
        let add = {
            let commit = commit.clone();
            move || {
                let mut next = rows.get_untracked();
                let ids: BTreeSet<String> = next.iter().map(|r| r.id.clone()).collect();
                let mut row = DatasetRow::new(fresh_id(&ids), "", "");
                row.split = filter.get_untracked().unwrap_or_default();
                next.push(row);
                commit(next);
            }
        };
        let s3 = source;
        div()
            .named("dataset-table")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .width(pct(100.0))
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Between)
                    .flex_wrap(true)
                    .gap(8.0)
                    .child(splits(c, rows, filter))
                    .child(
                        div()
                            .display(Display::Flex)
                            .gap(6.0)
                            .child(show(
                                move || data.with(|p| p.on_import.is_some()),
                                move || {
                                    let s3 = s3.clone();
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .named("dataset-table-import")
                                        .child(icon(Icon::Upload).aria_hidden(true))
                                        .child("Import")
                                        .on_click(move |_| {
                                            if let Some(f) = now(&s3).on_import {
                                                let _ = f.call(());
                                            }
                                        })
                                },
                            ))
                            .child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("dataset-table-add")
                                    .child(icon(Icon::Plus).aria_hidden(true))
                                    .child("Add row")
                                    .on_click(move |_| add()),
                            ),
                    ),
            )
            .child(
                show(
                    move || rows.with(Vec::is_empty),
                    move || {
                        div()
                            .named("dataset-table-empty")
                            .display(Display::Flex)
                            .justify_content(Justify::Center)
                            .padding(24.0)
                            .radius(move || c.get().radius.xl)
                            .background(move || c.get().card)
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                            .child(text(
                                "Nothing here yet. Import JSONL or CSV with input and expected columns, or add a row.",
                            ))
                    },
                )
                .or_else(move || {
                    let commit = commit.clone();
                    div()
                        .role(Role::Table)
                        .aria_row_count(move || shown.with(Vec::len).saturating_add(1))
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .radius(move || c.get().radius.xl)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .background(move || c.get().card)
                        .overflow(Overflow::Hidden)
                        .child(head(c))
                        .child(virtual_each(
                            &list,
                            move || u64::try_from(shown.with(Vec::len)).unwrap_or(u64::MAX),
                            move |i| {
                                let at = usize::try_from(i).unwrap_or(usize::MAX);
                                // The id, then its repeat after a NUL that ends it: distinct keys give distinct text.
                                shown.with(|s| s.get(at).map_or(i, |(id, n)| key_of(&format!("{id}\u{0}{n}"))))
                            },
                            move |row| body_row(c, rows, shown, commit.clone(), row),
                        ))
                }),
            )
            .into_element()
    })
    .into_element()
}

/// The split filter: All and each split with its count.
fn splits(c: ChatcnHandle, rows: Computed<Vec<DatasetRow>>, filter: Signal<Option<DatasetSplit>>) -> gui::Div {
    let chip = move |which: Option<DatasetSplit>| {
        let i = Interaction::new();
        let on = move || filter.get() == which;
        let n = move || rows.with(|r| r.iter().filter(|x| which.is_none_or(|s| x.split == s)).count());
        let label = which.map_or("All", DatasetSplit::label);
        div()
            .named("dataset-table-split-filter")
            .interaction(i)
            .role(Role::Button)
            .focusable()
            .aria_label(move || Some(format!("{label}, {}", n())))
            .aria_pressed(move || Some(if on() { Toggled::True } else { Toggled::False }))
            .display(Display::Flex)
            .gap(4.0)
            .padding_x(10.0)
            .height(28.0)
            .align_items(Align::Center)
            .radius(move || c.get().radius.md)
            .border(1.0)
            .border_color(move || if on() { c.get().border } else { gui::Color::TRANSPARENT })
            .background(move || on().then(|| c.get().bg))
            .text_size(12.5)
            .cursor(Cursor::Pointer)
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| filter.set(which))
            .child(text(label).text_color(move || if on() { c.get().fg } else { c.get().fg_muted }))
            .child(
                text_bound(move || n().to_string())
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_muted),
            )
    };
    div()
        .named("dataset-table-splits")
        .role(Role::Group)
        .aria_label("Split")
        .display(Display::Flex)
        .gap(2.0)
        .padding(2.0)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().fill)
        .child(chip(None))
        .children(DatasetSplit::ALL.into_iter().map(move |s| chip(Some(s))))
}

/// The header row.
fn head(c: ChatcnHandle) -> gui::Div {
    let h = move |label: &'static str, w: Option<f32>| {
        div()
            .role(Role::ColumnHeader)
            .padding_x(8.0)
            .when_some(w, |d, w| d.width(w).flex_shrink(0.0))
            .when(w.is_none(), |d| d.flex_grow(1.0).flex_basis(0.0).min_width(0.0))
            .child(text(label))
    };
    div()
        .role(Role::Row)
        .display(Display::Flex)
        .align_items(Align::Center)
        .height(36.0)
        .padding_x(6.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || c.get().fg_muted)
        .child(h("#", Some(32.0)))
        .child(h("Input", None))
        .child(h("Expected", None))
        .child(h("Tags", Some(150.0)))
        .child(h("Split", Some(120.0)))
}

/// Apply a change to this row and commit every row.
type RowEdit = dyn Fn(&dyn Fn(&mut DatasetRow));

fn body_row(
    c: ChatcnHandle,
    rows: Computed<Vec<DatasetRow>>,
    shown: Computed<Vec<(String, u32)>>,
    commit: Rc<dyn Fn(Vec<DatasetRow>)>,
    row: ListRow,
) -> gui::Div {
    let id = Computed::new(move || {
        let at = usize::try_from(row.index()).unwrap_or(usize::MAX);
        shown.with(|s| s.get(at).cloned()).unwrap_or_default()
    });
    // Where the keyed row sits among all rows.
    let place = move |r: &[DatasetRow], key: &(String, u32)| {
        r.iter()
            .enumerate()
            .filter(|(_, x)| x.id == key.0)
            .nth(usize::try_from(key.1).unwrap_or(usize::MAX))
            .map(|(i, _)| i)
    };
    let item = Computed::new(move || {
        id.with(|k| rows.with(|r| place(r, k).and_then(|i| r.get(i)).cloned()))
            .unwrap_or_default()
    });
    // The row number in the whole dataset, from one.
    let number = move || {
        id.with(|k| rows.with(|r| place(r, k)))
            .map_or(0, |n| n.saturating_add(1))
    };
    let edit: Rc<RowEdit> = Rc::new(move |f: &dyn Fn(&mut DatasetRow)| {
        let target = id.get_untracked();
        let mut next = rows.get_untracked();
        if let Some(r) = place(&next, &target).and_then(|i| next.get_mut(i)) {
            f(r);
            commit(next);
        }
    });
    let cell = |col: Column, fixed: Option<f32>| {
        let edit = edit.clone();
        // The field's text: follows the data, and typing writes it back through the one commit path.
        let draft = Signal::new(item.with_untracked(|r| col.read(r)));
        let _ = gui::watch(
            move || item.with(|r| col.read(r)),
            move |v, _| {
                // Tags typed as `a, b,` already mean `a, b`: the draft keeps what is being typed.
                let same = draft.with_untracked(|d| {
                    if col == Column::Tags {
                        tags_of(d).join(", ") == *v
                    } else {
                        d == v
                    }
                });
                if !same {
                    draft.set(v.clone());
                }
            },
        );
        let field = if col == Column::Tags {
            shadcn::input()
        } else {
            shadcn::textarea()
        };
        div()
            .role(Role::Cell)
            .padding_x(2.0)
            .when_some(fixed, |d, w| d.width(w).flex_shrink(0.0))
            .when(fixed.is_none(), |d| d.flex_grow(1.0).flex_basis(0.0).min_width(0.0))
            .child(
                field
                    .named(match col {
                        Column::Input => "dataset-table-input",
                        Column::Expected => "dataset-table-expected",
                        Column::Tags => "dataset-table-tags",
                    })
                    .model(draft)
                    .on_change(move |v: String| {
                        edit(&move |r: &mut DatasetRow| col.write(r, &v));
                    })
                    .map(move |t| {
                        t.aria_label(move || Some(format!("{}, row {}", col.label(), number())))
                            .border_color(gui::Color::TRANSPARENT)
                            .background(gui::Color::TRANSPARENT)
                            .text_size(13.0)
                            .when(col == Column::Tags, |t| t.font_family(move || c.mono()).text_size(12.0))
                    }),
            )
    };
    let edit2 = edit.clone();
    div()
        .named("dataset-table-row")
        .role(Role::Row)
        .display(Display::Flex)
        .align_items(Align::Start)
        .padding_x(6.0)
        .padding_y(8.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            text_bound(move || number().to_string())
                .role(Role::RowHeader)
                .width(32.0)
                .flex_shrink(0.0)
                .padding_x(8.0)
                .padding_top(8.0)
                .text_size(12.5)
                .tabular_nums(true)
                .text_color(move || c.get().fg_muted),
        )
        .child(cell(Column::Input, None))
        .child(cell(Column::Expected, None))
        .child(cell(Column::Tags, Some(150.0)))
        .child(
            div()
                .role(Role::Cell)
                .width(120.0)
                .flex_shrink(0.0)
                .padding_x(4.0)
                .child(
                    native_select(|| {
                        DatasetSplit::ALL
                            .iter()
                            .map(|s| native_select_option(s.key(), s.label()))
                            .collect::<Vec<_>>()
                    })
                    .value(move || item.with(|r| r.split.key().to_owned()))
                    .on_change(move |v: String| {
                        if let Some(s) = DatasetSplit::parse(&v) {
                            edit2(&move |r: &mut DatasetRow| r.split = s);
                        }
                    })
                    .class(move |d, chevron| {
                        (
                            d.named("dataset-table-split")
                                .aria_label(move || Some(format!("Split, row {}", number())))
                                .width(pct(100.0)),
                            chevron,
                        )
                    }),
                ),
        )
}
