//! Expected vs actual: an eval's expected and actual output compared field by field. A structural diff where key
//! order never counts and numbers compare by value (`89` and `89.0` match); nested fields read as paths
//! (`refund.amount`, `items[0]`). Each differing field says Different, Missing or Not expected, with the red and green
//! diff tints and `-` and `+` glyphs; matching fields are counted and hidden unless `show_same`. Plain text (or any
//! value that is not an object on both sides) compares as one `(value)` field. A real table with row headers; the
//! verdict is a word, never only a colour.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, Icon, Role, div, icon, text_bound};

use crate::Json;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How one field compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldVerdict {
    /// The same on both sides.
    Same,
    /// On both sides, with different values.
    Different,
    /// Expected but absent.
    Missing,
    /// Present but not expected.
    Unexpected,
}

impl FieldVerdict {
    /// The word shown beside the field.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Same => "Matches",
            Self::Different => "Different",
            Self::Missing => "Missing",
            Self::Unexpected => "Not expected",
        }
    }
}

/// One compared field.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FieldDiff {
    /// Its path: `refund.amount`, `items[0]`, or `(value)` for a whole value.
    pub path: String,
    /// The expected value as JSON text, if expected.
    pub expected: Option<String>,
    /// The actual value as JSON text, if present.
    pub actual: Option<String>,
    /// How it compares.
    pub verdict: FieldVerdict,
}

/// Nesting deeper than this compares as one value, so hostile input cannot recurse without end.
const MAX_DEPTH: usize = 64;

/// The path of `key` under `base`. A plain key (letters, digits, `_`, `-`, not starting with a digit) reads `.key`;
/// any other key is quoted as `["key"]`, so `{"user.name": …}` and `{"user": {"name": …}}` never share a path, and
/// neither does a key `"[0]"` with index 0. Every path names one place.
fn join(base: &str, key: &str) -> String {
    let plain = key.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && key.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-');
    if !plain {
        let quoted = serde_json::to_string(key).unwrap_or_default();
        format!("{base}[{quoted}]")
    } else if base.is_empty() {
        key.to_owned()
    } else {
        format!("{base}.{key}")
    }
}

/// Every leaf of `v` under `base`, in key order.
fn leaves(v: &Json, base: String, depth: usize, out: &mut Vec<(String, Json)>) {
    match v {
        Json::Object(map) if !map.is_empty() && depth < MAX_DEPTH => {
            for (k, x) in map {
                leaves(x, join(&base, k), depth.saturating_add(1), out);
            }
        }
        Json::Array(items) if !items.is_empty() && depth < MAX_DEPTH && !base.is_empty() => {
            for (i, x) in items.iter().enumerate() {
                leaves(x, format!("{base}[{i}]"), depth.saturating_add(1), out);
            }
        }
        _ => out.push((if base.is_empty() { "(value)".to_owned() } else { base }, v.clone())),
    }
}

/// Whether two leaves are the same value (numbers by value).
fn same(a: &Json, b: &Json) -> bool {
    match (a, b) {
        // Integers compare exactly (past 2^53 a float would call two different ones equal); a float against
        // anything compares by value, so `89` and `89.0` match.
        (Json::Number(x), Json::Number(y)) => match (x.as_i64(), y.as_i64(), x.as_u64(), y.as_u64()) {
            (Some(a), Some(b), _, _) => a == b,
            (_, _, Some(a), Some(b)) => a == b,
            _ if (x.is_i64() || x.is_u64()) && (y.is_i64() || y.is_u64()) => false,
            _ => match (x.as_f64(), y.as_f64()) {
                (Some(a), Some(b)) => a == b,
                _ => x == y,
            },
        },
        (Json::Array(x), Json::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        (Json::Object(x), Json::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, a)| y.get(k).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

/// A value as JSON text.
fn shown(v: &Json) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

/// `expected` against `actual`, field by field, sorted by path. Two objects compare by their leaves; anything else
/// compares as one `(value)` field.
#[must_use]
pub fn compare_fields(expected: &Json, actual: &Json) -> Vec<FieldDiff> {
    let both_objects = matches!((expected, actual), (Json::Object(_), Json::Object(_)));
    let (mut e, mut a) = (Vec::new(), Vec::new());
    if both_objects {
        leaves(expected, String::new(), 0, &mut e);
        leaves(actual, String::new(), 0, &mut a);
    } else {
        e.push(("(value)".to_owned(), expected.clone()));
        a.push(("(value)".to_owned(), actual.clone()));
    }
    let mut paths: Vec<String> = e.iter().chain(a.iter()).map(|(p, _)| p.clone()).collect();
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .map(|path| {
            let x = e.iter().find(|(p, _)| *p == path).map(|(_, v)| v);
            let y = a.iter().find(|(p, _)| *p == path).map(|(_, v)| v);
            let verdict = match (x, y) {
                (Some(x), Some(y)) if same(x, y) => FieldVerdict::Same,
                (Some(_), Some(_)) => FieldVerdict::Different,
                (Some(_), None) => FieldVerdict::Missing,
                _ => FieldVerdict::Unexpected,
            };
            FieldDiff {
                path,
                expected: x.map(shown),
                actual: y.map(shown),
                verdict,
            }
        })
        .collect()
}

/// An expected vs actual comparison's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ExpectedVsActualProps {
    /// The expected output: JSON, or a string for plain text.
    pub expected: Json,
    /// The actual output.
    pub actual: Json,
    /// Include matching fields.
    pub show_same: bool,
    /// The heading; empty reads `Expected and actual`.
    pub title: String,
}

impl ExpectedVsActualProps {
    /// `expected` against `actual`.
    #[must_use]
    pub fn new(expected: Json, actual: Json) -> Self {
        Self {
            expected,
            actual,
            ..Self::default()
        }
    }
    setters!(show_same: bool, title: String);

    /// Plain text against plain text.
    #[must_use]
    pub fn text(expected: impl Into<String>, actual: impl Into<String>) -> Self {
        Self::new(Json::String(expected.into()), Json::String(actual.into()))
    }
}

/// The comparison of `props` (a value or a closure; every field may change while mounted).
pub fn expected_vs_actual<M>(props: impl IntoValue<ExpectedVsActualProps, M>) -> Element {
    let source = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&source));
        let fields = Computed::new(move || data.with(|p| compare_fields(&p.expected, &p.actual)));
        let differ = move || fields.with(|f| f.iter().filter(|d| d.verdict != FieldVerdict::Same).count());
        let total = move || fields.with(Vec::len);
        let shown_rows = Computed::new(move || {
            let all = data.with(|p| p.show_same);
            fields.with(|f| {
                f.iter()
                    .filter(|d| all || d.verdict != FieldVerdict::Same)
                    .map(|d| d.path.clone())
                    .collect::<Vec<_>>()
            })
        });
        div()
            .named("expected-vs-actual")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(pct(100.0))
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .overflow(Overflow::Hidden)
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Between)
                    .gap(12.0)
                    .padding_x(12.0)
                    .height(36.0)
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                if p.title.is_empty() {
                                    "Expected and actual".to_owned()
                                } else {
                                    p.title.clone()
                                }
                            })
                        })
                        .text_size(13.0)
                        .font_weight(600)
                        .text_color(move || c.get().fg),
                    )
                    .child(
                        div()
                            .named("expected-vs-actual-verdict")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .icon_size(13.0)
                            .text_size(12.0)
                            .font_weight(500)
                            .text_color(move || {
                                if differ() == 0 {
                                    c.get().fg
                                } else {
                                    c.get().status.red.fg
                                }
                            })
                            .child(
                                show(
                                    move || differ() == 0,
                                    move || {
                                        div()
                                            .aria_hidden(true)
                                            .text_color(move || c.get().status.green.fg)
                                            .child(icon(Icon::Check))
                                    },
                                )
                                .or_else(|| div().aria_hidden(true).child(icon(Icon::CircleX))),
                            )
                            .child(text_bound(move || {
                                if differ() == 0 {
                                    "Exact match".to_owned()
                                } else {
                                    format!("{} of {} fields differ", differ(), total())
                                }
                            })),
                    ),
            )
            .child(
                show(
                    move || shown_rows.with(Vec::is_empty),
                    move || {
                        div()
                            .named("expected-vs-actual-match")
                            .border_top(1.0)
                            .border_color(move || c.get().border)
                            .padding(12.0)
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                            .child(text_bound(move || {
                                let n = total();
                                if n == 1 {
                                    "The value matches.".to_owned()
                                } else {
                                    format!("All {n} fields match.")
                                }
                            }))
                    },
                )
                .or_else(move || table(c, fields, shown_rows)),
            )
            .child(show(
                move || {
                    let hidden = total().saturating_sub(shown_rows.with(Vec::len));
                    hidden > 0 && !shown_rows.with(Vec::is_empty)
                },
                move || {
                    text_bound(move || {
                        let hidden = total().saturating_sub(shown_rows.with(Vec::len));
                        if hidden == 1 {
                            "1 matching field hidden".to_owned()
                        } else {
                            format!("{hidden} matching fields hidden")
                        }
                    })
                    .named("expected-vs-actual-hidden")
                    .border_top(1.0)
                    .border_color(move || c.get().border)
                    .padding_x(12.0)
                    .padding_y(8.0)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                },
            ))
            .into_element()
    })
    .into_element()
}

fn grid_row() -> gui::Div {
    div().role(Role::Row).display(Display::Grid).grid_columns(vec![
        gui::Track::Fr(1.6),
        gui::Track::Fr(1.5),
        gui::Track::Fr(1.5),
    ])
}

fn table(c: ChatcnHandle, fields: Computed<Vec<FieldDiff>>, rows: Computed<Vec<String>>) -> gui::Div {
    let head = |label: &'static str| {
        div()
            .role(Role::ColumnHeader)
            .padding_x(12.0)
            .padding_y(8.0)
            .text_size(12.0)
            .font_weight(500)
            .text_color(move || c.get().fg_muted)
            .child(gui::text(label))
    };
    div()
        .named("expected-vs-actual-table")
        .role(Role::Table)
        .aria_row_count(move || rows.with(Vec::len).saturating_add(1))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(
            grid_row()
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(head("Field"))
                .child(head("Expected"))
                .child(head("Actual")),
        )
        .child(each(
            move || rows.get(),
            Clone::clone,
            move |row| {
                let path = row.key();
                let d = Computed::new(move || {
                    fields
                        .with(|f| f.iter().find(|d| d.path == path).cloned())
                        .unwrap_or(FieldDiff {
                            path: String::new(),
                            expected: None,
                            actual: None,
                            verdict: FieldVerdict::Same,
                        })
                });
                let last = move || rows.with(Vec::len).saturating_sub(1) == row.index();
                grid_row()
                    .named("expected-vs-actual-row")
                    .border_bottom(move || if last() { 0.0 } else { 1.0 })
                    .border_color(move || c.get().border)
                    .child(
                        div()
                            .role(Role::RowHeader)
                            .display(Display::Flex)
                            .align_items(Align::Baseline)
                            .flex_wrap(true)
                            .gap(8.0)
                            .padding_x(12.0)
                            .padding_y(8.0)
                            .min_width(0.0)
                            .child(
                                text_bound(move || d.with(|d| d.path.clone()))
                                    .font_family(move || c.mono())
                                    .text_size(12.5)
                                    .text_color(move || c.get().fg),
                            )
                            .child(
                                text_bound(move || d.with(|d| d.verdict.word().to_owned()))
                                    .named("expected-vs-actual-word")
                                    .text_size(11.5)
                                    .text_color(move || c.get().fg_muted),
                            ),
                    )
                    .child(value_cell(c, d, false))
                    .child(value_cell(c, d, true))
            },
        ))
}

/// The expected (or actual) cell: the value with its diff glyph and tint, or `None` when absent.
fn value_cell(c: ChatcnHandle, d: Computed<FieldDiff>, actual: bool) -> gui::Div {
    let value = move || d.with(|d| if actual { d.actual.clone() } else { d.expected.clone() });
    let tinted = move || {
        d.with(|d| match d.verdict {
            FieldVerdict::Same => false,
            FieldVerdict::Different => true,
            FieldVerdict::Missing => !actual,
            FieldVerdict::Unexpected => actual,
        })
    };
    div()
        .role(Role::Cell)
        .display(Display::Flex)
        .align_items(Align::Baseline)
        .gap(6.0)
        .padding_x(12.0)
        .padding_y(8.0)
        .min_width(0.0)
        .background(move || {
            tinted().then(|| {
                let t = c.get();
                if actual { t.status.green.bg } else { t.status.red.bg }
            })
        })
        .child(show(tinted, move || {
            text_bound(move || if actual { "+".to_owned() } else { "-".to_owned() })
                .aria_hidden(true)
                .font_family(move || c.mono())
                .text_size(12.5)
                .text_color(move || {
                    let t = c.get();
                    if actual { t.status.green.fg } else { t.status.red.fg }
                })
        }))
        .child(
            text_bound(move || value().unwrap_or_else(|| "None".to_owned()))
                .font_family(move || {
                    if value().is_some() {
                        c.mono()
                    } else {
                        c.shadcn().font(shadcn::design::FontRole::Sans)
                    }
                })
                .text_size(12.5)
                .min_width(0.0)
                .text_color(move || {
                    let t = c.get();
                    if value().is_none() || !tinted() {
                        t.fg_muted
                    } else {
                        t.fg
                    }
                }),
        )
}
