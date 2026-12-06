//! Eval results table: a full experiment. A column per scorer whose header shows the scorer's average and its change
//! against the baseline; each row's scores with their changes; rows where any scorer moved the wrong way sort first
//! and carry a count (`2 worse`). Any scorer header sorts by it (descending, ascending, then back to the default
//! order); a row opens in place to show its input, output and expected answer, or what `render_detail` builds. The
//! rows are windowed, so a run of thousands of cases builds only those in view.
//!
//! Sortable headers are buttons whose name says the sort (`gui` has no `aria-sort` yet: filed); rows open with
//! `aria-expanded`; every change has a sign, an arrow and a hidden word.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::list::{ListRow, ListState, virtual_each};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, Icon, Role, Signal, Toggled, div, icon, key_of, text, text_bound};

use super::scores_parts::{Change, ScoreDirection, ScoreFormat, change_chip};
use crate::data::parts::{fl, now};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One scorer: a column.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct EvalScorer {
    /// Its key in each row's scores.
    pub id: String,
    /// The column name.
    pub label: String,
    /// How its scores read.
    pub format: ScoreFormat,
}

impl EvalScorer {
    /// Scorer `id` named `label`, a share where higher is better.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            format: ScoreFormat::default(),
        }
    }
    setters!(format: ScoreFormat);
}

/// One case of the experiment.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct EvalRow {
    /// Unique id.
    pub id: String,
    /// What the case asked.
    pub input: String,
    /// What came back.
    pub output: Option<String>,
    /// What was expected.
    pub expected: Option<String>,
    /// Score per scorer id.
    pub scores: Vec<(String, f64)>,
    /// The baseline's score per scorer id.
    pub baseline: Vec<(String, f64)>,
}

impl EvalRow {
    /// Case `id` asking `input`.
    #[must_use]
    pub fn new(id: impl Into<String>, input: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            input: input.into(),
            ..Self::default()
        }
    }
    setters!(
        output: Option<String>,
        expected: Option<String>,
        scores: Vec<(String, f64)>,
        baseline: Vec<(String, f64)>
    );

    /// The score of scorer `id`.
    #[must_use]
    pub fn score(&self, id: &str) -> Option<f64> {
        self.scores
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, v)| *v)
            .filter(|v| v.is_finite())
    }

    /// The baseline score of scorer `id`.
    #[must_use]
    pub fn base(&self, id: &str) -> Option<f64> {
        self.baseline
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, v)| *v)
            .filter(|v| v.is_finite())
    }

    /// How many scorers moved the wrong way.
    #[must_use]
    pub fn worse(&self, scorers: &[EvalScorer]) -> usize {
        scorers
            .iter()
            .filter(|s| {
                matches!((self.score(&s.id), self.base(&s.id)), (Some(v), Some(b)) if s.format.direction(v, b) == ScoreDirection::Worse)
            })
            .count()
    }
}

/// Builds the opened row.
pub type EvalDetail = Callback<EvalRow, Element>;

/// An eval results table's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EvalResultsTableProps {
    /// One column each.
    pub scorers: Vec<EvalScorer>,
    /// The cases.
    pub rows: Vec<EvalRow>,
    /// The baseline's name, in the summary.
    pub baseline_label: Option<String>,
    /// Regressions sort first. Default true.
    pub regressions_first: bool,
    /// Builds the opened row; by default its input, output and expected answer.
    pub render_detail: Option<EvalDetail>,
    /// The table's height at most, px; rows past it scroll.
    pub max_height: f32,
}

impl Default for EvalResultsTableProps {
    fn default() -> Self {
        Self {
            scorers: Vec::new(),
            rows: Vec::new(),
            baseline_label: None,
            regressions_first: true,
            render_detail: None,
            max_height: 520.0,
        }
    }
}

impl EvalResultsTableProps {
    setters!(
        scorers: Vec<EvalScorer>,
        rows: Vec<EvalRow>,
        baseline_label: Option<String>,
        regressions_first: bool,
        max_height: f32
    );

    /// Build the opened row with `f`.
    #[must_use]
    pub fn render_detail(mut self, f: impl Fn(EvalRow) -> Element + 'static) -> Self {
        self.render_detail = Some(Callback::new(f));
        self
    }

    /// Whether any row has a baseline.
    #[must_use]
    pub fn has_baseline(&self) -> bool {
        self.rows.iter().any(|r| !r.baseline.is_empty())
    }

    /// The mean score and mean baseline of scorer `id` (the baseline over rows that have one).
    #[must_use]
    pub fn average(&self, id: &str) -> (Option<f64>, Option<f64>) {
        let mean = |v: Vec<f64>| (!v.is_empty()).then(|| v.iter().sum::<f64>() / fl(v.len()));
        (
            mean(self.rows.iter().filter_map(|r| r.score(id)).collect()),
            mean(self.rows.iter().filter_map(|r| r.base(id)).collect()),
        )
    }

    /// Rows that regressed.
    #[must_use]
    pub fn regressed(&self) -> usize {
        self.rows.iter().filter(|r| r.worse(&self.scorers) > 0).count()
    }

    /// The row order: by `sort` when given (missing scores last), else regressions first when asked, else run order.
    fn order(&self, sort: Option<&(String, bool)>) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.rows.len()).collect();
        let row = |i: usize| self.rows.get(i);
        match sort {
            Some((id, desc)) => idx.sort_by(|&a, &b| {
                let (x, y) = (row(a).and_then(|r| r.score(id)), row(b).and_then(|r| r.score(id)));
                match (x, y) {
                    (Some(x), Some(y)) => {
                        let o = x.total_cmp(&y);
                        if *desc { o.reverse() } else { o }
                    }
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => std::cmp::Ordering::Equal,
                }
            }),
            None if self.regressions_first => {
                idx.sort_by_key(|&i| row(i).is_none_or(|r| r.worse(&self.scorers) == 0));
            }
            None => {}
        }
        idx
    }

    fn summary(&self) -> (String, String) {
        let n = self.rows.len();
        let lead = format!("{n} {}", if n == 1 { "case" } else { "cases" });
        let mut rest = String::new();
        if let Some(b) = self.baseline_label.as_ref().filter(|_| self.has_baseline()) {
            rest.push_str(&format!(" against {b}"));
        }
        // Regressions are only known against a baseline; without one the summary says nothing about them.
        let r = self.regressed();
        if self.has_baseline() && r > 0 {
            rest.push_str(&format!(", {r} regressed"));
            if self.regressions_first {
                rest.push_str(", regressions first");
            }
        } else if self.has_baseline() {
            rest.push_str(", no regressions");
        }
        (lead, rest)
    }
}

/// A scorer column's width: the score, and its change when there is a baseline.
fn column_width(p: &EvalResultsTableProps) -> f32 {
    if p.has_baseline() { 140.0 } else { 64.0 }
}

/// The full results of an experiment (a value or a closure; every field may change while mounted).
pub fn eval_results_table<M>(props: impl IntoValue<EvalResultsTableProps, M>) -> Element {
    let source = Rc::new(props.into_value());
    once::component(move || {
        let c = use_chatcn();
        let src = source.clone();
        let data = Computed::new(move || crate::read(&src));
        let sort: Signal<Option<(String, bool)>> = Signal::new(None);
        let open: Signal<Vec<String>> = Signal::new(Vec::new());
        // A sort by a scorer the data no longer has is dropped; opened rows the data no longer has are forgotten.
        let _ = gui::watch(
            move || data.with(|p| p.scorers.iter().map(|s| s.id.clone()).collect::<Vec<_>>()),
            move |ids, _| {
                if sort.get_untracked().is_some_and(|(id, _)| !ids.contains(&id)) {
                    sort.set(None);
                }
            },
        );
        let _ = gui::watch(
            move || data.with(|p| p.rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>()),
            move |ids, _| {
                let kept: Vec<String> = open.get_untracked().into_iter().filter(|o| ids.contains(o)).collect();
                if kept.len() != open.with_untracked(Vec::len) {
                    open.set(kept);
                }
            },
        );
        let order = Computed::new(move || {
            let s = sort.get();
            data.with(|p| p.order(s.as_ref()))
        });
        let grid = Computed::new(move || data.with(column_width));
        let list = ListState::new(45.0);
        let _ = gui::watch(move || data.with(|p| p.max_height), move |h, _| list.fit_rows(Some(*h)));
        list.fit_rows(Some(gui::untracked(|| data.with(|p| p.max_height))));
        let (lead, rest) = (
            move || data.with(|p| p.summary().0),
            move || data.with(|p| p.summary().1),
        );
        div()
            .named("eval-results-table")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .width(pct(100.0))
            .child(
                div()
                    .named("eval-results-table-summary")
                    .display(Display::Flex)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .child(text_bound(lead).font_weight(600).text_color(move || c.get().fg))
                    .child(text_bound(rest)),
            )
            .child(
                div()
                    .role(Role::Table)
                    .aria_row_count(move || data.with(|p| p.rows.len()).saturating_add(1))
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .radius(move || c.get().radius.xl)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .background(move || c.get().card)
                    .overflow(Overflow::Hidden)
                    .child(header(c, data, grid, sort, list))
                    .child(virtual_each(
                        &list,
                        move || u64::try_from(order.with(Vec::len)).unwrap_or(u64::MAX),
                        move |i| {
                            let at = usize::try_from(i).unwrap_or(usize::MAX);
                            data.with(|p| {
                                order
                                    .with(|o| o.get(at).copied())
                                    .and_then(|k| p.rows.get(k))
                                    .map_or(i, |r| key_of(&r.id))
                            })
                        },
                        move |row| body_row(c, data, source.clone(), order, grid, open, row),
                    )),
            )
            .into_element()
    })
    .into_element()
}

fn header(
    c: ChatcnHandle,
    data: Computed<EvalResultsTableProps>,
    grid: Computed<f32>,
    sort: Signal<Option<(String, bool)>>,
    list: ListState,
) -> gui::Div {
    div()
        .role(Role::Row)
        .display(Display::Flex)
        .align_items(Align::End)
        .min_height(44.0)
        .padding_y(6.0)
        .padding_right(12.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(div().width(28.0).flex_shrink(0.0))
        .child(
            div()
                .role(Role::ColumnHeader)
                .align_self(Align::Center)
                .flex_grow(1.0)
                .min_width(0.0)
                .font_weight(500)
                .child(text("Input")),
        )
        .child(each(
            move || data.with(|p| p.scorers.iter().map(|s| s.id.clone()).collect::<Vec<_>>()),
            Clone::clone,
            move |col| {
                let id = col.key();
                let scorer = Computed::new(move || {
                    data.with(|p| p.scorers.iter().find(|s| s.id == id).cloned().unwrap_or_default())
                });
                let id2 = col.key();
                let sorted = Computed::new(move || sort.get().filter(|(s, _)| *s == id2).map(|(_, d)| d));
                let state = move || sorted.get();
                let id3 = col.key();
                let avg = move || scorer.with(|s| data.with(|p| p.average(&s.id)));
                let i = Interaction::new();
                // The header covers the score and change columns.
                div()
                    .role(Role::ColumnHeader)
                    .width(move || grid.get())
                    .flex_shrink(0.0)
                    .child(
                        div()
                            .named("eval-results-table-sort")
                            .interaction(i)
                            .role(Role::Button)
                            .focusable()
                            .aria_label(move || {
                                let name = scorer.with(|s| s.label.clone());
                                Some(match state() {
                                    Some(true) => format!("{name}, sorted high to low"),
                                    Some(false) => format!("{name}, sorted low to high"),
                                    None => format!("Sort by {name}"),
                                })
                            })
                            .aria_pressed(move || {
                                Some(if state().is_some() {
                                    Toggled::True
                                } else {
                                    Toggled::False
                                })
                            })
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::End)
                            .gap(2.0)
                            .padding_x(4.0)
                            .radius(move || c.get().radius.sm)
                            .cursor(Cursor::Pointer)
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .background(move || i.hovered().then(|| c.get().fill_hover))
                            .on_click(move |_| {
                                let next = match sort.get_untracked().filter(|(s, _)| *s == id3) {
                                    None => Some((id3.clone(), true)),
                                    Some((_, true)) => Some((id3.clone(), false)),
                                    Some((_, false)) => None,
                                };
                                sort.set(next);
                                list.scroll_to_row(0);
                            })
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(4.0)
                                    .icon_size(12.0)
                                    .font_weight(500)
                                    .child(text_bound(move || scorer.with(|s| s.label.clone())))
                                    .child(show(
                                        move || state().is_some(),
                                        move || {
                                            gui::component::dynamic_view(state, |d| {
                                                icon(if *d == Some(false) {
                                                    Icon::ArrowUp
                                                } else {
                                                    Icon::ArrowDown
                                                })
                                                .aria_hidden(true)
                                                .into_element()
                                            })
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(10.0)
                                    .child(
                                        text_bound(move || {
                                            scorer.with(|s| avg().0.map(|v| s.format.score(v)).unwrap_or_default())
                                        })
                                        .tabular_nums(true)
                                        .font_weight(500)
                                        .text_color(move || c.get().fg),
                                    )
                                    .child(change_chip(
                                        c,
                                        move || {
                                            scorer.with(|s| match avg() {
                                                (Some(v), Some(b)) => Some(Change::of(&s.format, v, b)),
                                                _ => None,
                                            })
                                        },
                                        || true,
                                    )),
                            ),
                    )
            },
        ))
}

fn body_row(
    c: ChatcnHandle,
    data: Computed<EvalResultsTableProps>,
    source: Rc<Value<EvalResultsTableProps>>,
    order: Computed<Vec<usize>>,
    grid: Computed<f32>,
    open: Signal<Vec<String>>,
    row: ListRow,
) -> gui::Div {
    let item = Computed::new(move || {
        let at = usize::try_from(row.index()).unwrap_or(usize::MAX);
        data.with(|p| order.with(|o| o.get(at).copied()).and_then(|k| p.rows.get(k).cloned()))
            .unwrap_or_default()
    });
    let is_open = move || item.with(|r| open.with(|o| o.contains(&r.id)));
    let toggle = move || {
        let id = item.with_untracked(|r| r.id.clone());
        open.update(|o| {
            if let Some(at) = o.iter().position(|x| *x == id) {
                o.remove(at);
            } else {
                o.push(id);
            }
        });
    };
    let worse = move || item.with(|r| data.with(|p| r.worse(&p.scorers)));
    let i = Interaction::new();
    div()
        .named("eval-results-table-row")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .named("eval-results-table-toggle")
                .interaction(i)
                .role(Role::Row)
                .focusable()
                .aria_expanded(move || Some(is_open()))
                .aria_label(move || {
                    item.with(|r| {
                        let w = worse();
                        Some(if w > 0 {
                            format!("{}, {w} worse", r.input)
                        } else {
                            r.input.clone()
                        })
                    })
                })
                .display(Display::Flex)
                .align_items(Align::Center)
                .min_height(44.0)
                .padding_right(12.0)
                .cursor(Cursor::Pointer)
                .background(move || i.hovered().then(|| c.get().fill_hover.opacity(0.5)))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| toggle())
                .on_key_down(move |e| {
                    if matches!(e.key, gui::Key::Named(gui::NamedKey::Enter | gui::NamedKey::Space)) {
                        toggle();
                        true
                    } else {
                        false
                    }
                })
                .child(
                    div()
                        .width(28.0)
                        .flex_shrink(0.0)
                        .display(Display::Flex)
                        .justify_content(Justify::Center)
                        .icon_size(14.0)
                        .text_color(move || c.get().fg_muted)
                        .rotate(move || if is_open() { 90.0 } else { 0.0 })
                        .child(icon(Icon::ChevronRight).aria_hidden(true)),
                )
                .child(
                    div()
                        .role(Role::RowHeader)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .padding_right(12.0)
                        .child(
                            text_bound(move || item.with(|r| r.input.clone()))
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .line_clamp(1)
                                .text_size(13.0)
                                .text_color(move || c.get().fg),
                        )
                        .child(show(
                            move || worse() > 0,
                            move || {
                                text_bound(move || format!("{} worse", worse()))
                                    .named("eval-results-table-worse")
                                    .flex_shrink(0.0)
                                    .padding_x(6.0)
                                    .padding_y(1.0)
                                    .radius(move || c.get().radius.sm)
                                    .text_size(11.5)
                                    .text_color(move || c.get().status.red.fg)
                                    .background(move || c.get().status.red.bg)
                            },
                        )),
                )
                .child(each(
                    move || data.with(|p| p.scorers.iter().map(|s| s.id.clone()).collect::<Vec<_>>()),
                    Clone::clone,
                    move |col| {
                        let id = col.key();
                        let cell = Computed::new(move || {
                            data.with(|p| {
                                let f = p.scorers.iter().find(|s| s.id == id).map(|s| s.format.clone());
                                let f = f.unwrap_or_default();
                                item.with(|r| (f, r.score(&id).map(|v| (v.to_bits(), r.base(&id).map(f64::to_bits)))))
                            })
                        });
                        let base_col = move || data.with(EvalResultsTableProps::has_baseline);
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::End)
                            .gap(10.0)
                            .width(move || grid.get())
                            .flex_shrink(0.0)
                            .child(
                                text_bound(move || {
                                    cell.with(|(f, v)| {
                                        v.map(|(v, _)| f.score(f64::from_bits(v)))
                                            .unwrap_or_else(|| "–".to_owned())
                                    })
                                })
                                .role(Role::Cell)
                                .text_align(TextAlign::Right)
                                .text_size(13.0)
                                .font_weight(500)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg),
                            )
                            .child(show(base_col, move || {
                                change_chip(
                                    c,
                                    move || {
                                        cell.with(|(f, v)| match v {
                                            Some((v, Some(b))) => {
                                                Some(Change::of(f, f64::from_bits(*v), f64::from_bits(*b)))
                                            }
                                            _ => None,
                                        })
                                    },
                                    || true,
                                )
                                .role(Role::Cell)
                                .min_width(68.0)
                                .justify_content(Justify::End)
                            }))
                    },
                )),
        )
        .child(show(is_open, move || {
            // The detail is built when opened, from the handler the props hold now.
            let r = item.get_untracked();
            match now(&source).render_detail {
                Some(f) => div()
                    .named("eval-results-table-detail")
                    .padding_left(40.0)
                    .padding_right(12.0)
                    .padding_bottom(12.0)
                    .child(f.call(r)),
                None => detail(c, item),
            }
        }))
}

/// The default opened row: input, output and expected answer.
fn detail(c: ChatcnHandle, item: Computed<EvalRow>) -> gui::Div {
    let part = move |label: &'static str, read: fn(&EvalRow) -> Option<String>| {
        show(
            move || item.with(|r| read(r).is_some()),
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(
                        text(label)
                            .text_size(11.5)
                            .font_weight(500)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        text_bound(move || item.with(|r| read(r).unwrap_or_default()))
                            .text_size(13.0)
                            .text_color(move || c.get().fg),
                    )
            },
        )
    };
    div()
        .named("eval-results-table-detail")
        .display(Display::Grid)
        .grid_columns(gui::style::Tracks::repeat(3, gui::Track::Fr(1.0)))
        .gap(16.0)
        .padding_left(40.0)
        .padding_right(12.0)
        .padding_bottom(14.0)
        .child(part("Input", |r| Some(r.input.clone())))
        .child(part("Output", |r| r.output.clone()))
        .child(part("Expected", |r| r.expected.clone()))
}
