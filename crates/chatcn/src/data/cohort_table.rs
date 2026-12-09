//! Cohort table: each row a cohort, each column a period after it started, every cell shaded on one palette colour
//! by the share still active; periods that have not happened stay empty, so it reads as the familiar triangle. The
//! last row is the average weighted by cohort size. Pointing at a cell, or walking the cells with the arrow keys,
//! draws that cohort's curve above the table against the average (dashed) and says it in words. Percent and people
//! switch. The cohort names stay while the periods scroll sideways. The grid is one tab stop.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Computed, Element, Key, NamedKey, Role, Signal, Toggled, text_bound};

use super::parts::{chart_color, fl, group_number, plot_box, px32, stroke};
use crate::theme::use_chatcn;

/// One cohort.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Cohort {
    /// Its name (`Feb 9`).
    pub label: String,
    /// How many people it started with.
    pub size: u64,
    /// The share still active per period, 0 to 1, from period 0.
    pub values: Vec<f64>,
}

impl Cohort {
    /// Cohort `label` of `size` with `values`.
    #[must_use]
    pub fn new(label: impl Into<String>, size: u64, values: Vec<f64>) -> Self {
        Self {
            label: label.into(),
            size,
            values,
        }
    }
}

/// What the cells show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CohortMetric {
    /// The share still active.
    #[default]
    Percent,
    /// How many people that is.
    Count,
}

/// The words a cohort table says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CohortTableLabels {
    /// The title.
    pub title: String,
    /// A period's name before its number (`Week` reads `Week 3`).
    pub period: String,
    /// The first column's header.
    pub cohort: String,
    /// The size column's header.
    pub size: String,
    /// The last row's name.
    pub average: String,
    /// The metric switch's words.
    pub percent: String,
    /// See [`Self::percent`].
    pub people: String,
    /// The line above the table before a cell is picked.
    pub hint: String,
}

impl Default for CohortTableLabels {
    fn default() -> Self {
        Self {
            title: "Retention".to_owned(),
            period: "Period".to_owned(),
            cohort: "Cohort".to_owned(),
            size: "People".to_owned(),
            average: "Average".to_owned(),
            percent: "Percent".to_owned(),
            people: "People".to_owned(),
            hint: "Point at a cell to compare its cohort with the average".to_owned(),
        }
    }
}

/// A cohort table's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CohortTableProps {
    /// The cohorts, oldest first.
    pub cohorts: Vec<Cohort>,
    /// The palette colour of the shading, 1 to 6 (0 reads as 1).
    pub palette: usize,
    /// Every string.
    pub labels: CohortTableLabels,
}

impl CohortTableProps {
    setters!(cohorts: Vec<Cohort>, palette: usize, labels: CohortTableLabels);

    /// How many periods the longest cohort has.
    #[must_use]
    pub fn periods(&self) -> usize {
        self.cohorts.iter().map(|c| c.values.len()).max().unwrap_or(0)
    }
}

/// The average of each period, weighted by the size of the cohorts that reached it.
#[must_use]
pub fn cohort_average(cohorts: &[Cohort]) -> Vec<f64> {
    let n = cohorts.iter().map(|c| c.values.len()).max().unwrap_or(0);
    (0..n)
        .map(|k| {
            let (mut num, mut den) = (0.0, 0.0);
            for c in cohorts {
                if let Some(v) = c.values.get(k).filter(|v| v.is_finite()) {
                    #[expect(
                        clippy::cast_precision_loss,
                        clippy::as_conversions,
                        reason = "a head count as a weight"
                    )]
                    let w = c.size as f64;
                    num += v * w;
                    den += w;
                }
            }
            if den > 0.0 { num / den } else { 0.0 }
        })
        .collect()
}

/// A cohort table being built.
#[must_use = "a table does nothing until placed"]
pub struct CohortTable {
    props: Rc<gui::value::Value<CohortTableProps>>,
    metric: Bind<CohortMetric>,
}

/// The table of `props` (a value or a closure; every field may change while mounted).
pub fn cohort_table<M>(props: impl IntoValue<CohortTableProps, M>) -> CohortTable {
    CohortTable {
        props: Rc::new(props.into_value()),
        metric: Bind::default_value(CohortMetric::Percent),
    }
}

impl CohortTable {
    /// The metric is the caller's.
    pub fn metric(mut self, m: impl Into<gui::Model<CohortMetric>>) -> Self {
        self.metric = self.metric.with_model(m);
        self
    }

    /// The metric at the start.
    pub fn default_metric(mut self, m: CohortMetric) -> Self {
        self.metric = self.metric.with_default(m);
        self
    }

    /// Hears the metric change.
    pub fn on_metric_change(mut self, f: impl Fn(CohortMetric) + 'static) -> Self {
        self.metric = self.metric.on_change(f);
        self
    }
}

const ROW: f32 = 32.0;
const CELL: f32 = 64.0;

fn people(size: u64, share: f64) -> String {
    #[expect(
        clippy::cast_precision_loss,
        clippy::as_conversions,
        reason = "a head count times a share"
    )]
    let n = (size as f64 * share).round();
    group_number(n, 0)
}

fn share(v: f64) -> String {
    format!("{:.0}%", v * 100.0)
}

impl IntoElement for CohortTable {
    fn into_element(self) -> Element {
        let src = self.props.clone();
        let metric_bind = self.metric;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&src));
            let metric = once::use_model(metric_bind);
            let at: Signal<Option<(usize, usize)>> = Signal::new(None);
            let dir = primitives::use_direction(None);
            let avg = Computed::new(move || data.with(|p| cohort_average(&p.cohorts)));
            // Rows: the cohorts, then the average.
            let rows = move || data.with(|p| p.cohorts.len()).saturating_add(1);
            let value_at = move |r: usize, k: usize| -> Option<(f64, u64)> {
                data.with(|p| match p.cohorts.get(r) {
                    Some(co) => co
                        .values
                        .get(k)
                        .copied()
                        .filter(|v| v.is_finite())
                        .map(|v| (v, co.size)),
                    None if r == p.cohorts.len() => {
                        let total: u64 = p.cohorts.iter().filter(|c| c.values.len() > k).map(|c| c.size).sum();
                        avg.with(|a| a.get(k).copied()).map(|v| (v, total))
                    }
                    None => None,
                })
            };
            let cell_words = move |r: usize, k: usize| -> String {
                data.with(|p| {
                    let name = p
                        .cohorts
                        .get(r)
                        .map_or_else(|| p.labels.average.clone(), |c| c.label.clone());
                    let period = format!("{} {k}", p.labels.period);
                    match value_at(r, k) {
                        Some((v, size)) => format!("{name}, {period}: {}, {} people", share(v), people(size, v)),
                        None => format!("{name}, {period}: not yet"),
                    }
                })
            };
            let line = move || -> String {
                let Some((r, k)) = at.get() else {
                    return data.with(|p| p.labels.hint.clone());
                };
                let a = avg.with(|a| a.get(k).copied());
                match (value_at(r, k), a) {
                    (Some((v, _)), Some(a)) if r < data.with(|p| p.cohorts.len()) => {
                        let d = (v - a) * 100.0;
                        let side = if d >= 0.0 { "above" } else { "below" };
                        format!(
                            "{} {:.0} points {side} the average {}",
                            cell_words(r, k),
                            d.abs(),
                            share(a)
                        )
                    }
                    _ => cell_words(r, k),
                }
            };
            let switch = |m: CohortMetric| {
                let i = Interaction::new();
                let on = move || metric.get() == Some(m);
                gui::div()
                    .named("cohort-table-metric")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_pressed(move || Some(if on() { Toggled::True } else { Toggled::False }))
                    .padding_x(10.0)
                    .height(26.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .radius(move || c.get().radius.md)
                    .text_size(12.0)
                    .cursor(Cursor::Pointer)
                    .text_color(move || if on() { c.get().fg } else { c.get().fg_muted })
                    .background(move || {
                        if on() {
                            Some(c.get().fill_active)
                        } else {
                            i.hovered().then(|| c.get().fill_hover)
                        }
                    })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| metric.set(m))
                    .child(text_bound(move || {
                        data.with(|p| match m {
                            CohortMetric::Percent => p.labels.percent.clone(),
                            CohortMetric::Count => p.labels.people.clone(),
                        })
                    }))
            };
            // The curve of the picked cohort over the average.
            let size = Signal::new((0.0_f32, 0.0_f32));
            let curve = gui::div()
                .position(Position::Relative)
                .height(72.0)
                .child(
                    super::parts::canvas(move || {
                        let t = c.get();
                        let (w, h) = size.get();
                        let mut out = Vec::new();
                        let a = avg.get();
                        let n = a.len().max(2);
                        let x = |k: usize| px32(fl(k)) / px32(fl(n.saturating_sub(1))) * (w - 8.0) + 4.0;
                        let y = |v: f64| h - 4.0 - px32(v.clamp(0.0, 1.0)) * (h - 8.0);
                        let path = |vals: &[f64]| {
                            let mut b = gui::Path::builder();
                            for (k, v) in vals.iter().enumerate() {
                                b = if k == 0 {
                                    b.move_to(x(k), y(*v))
                                } else {
                                    b.line_to(x(k), y(*v))
                                };
                            }
                            b
                        };
                        if a.len() > 1 {
                            out.push(stroke(path(&a), t.fg_subtle, 1.5, Some(&[4.0, 4.0])));
                        }
                        if let Some((r, _)) = at.get() {
                            let vals = data.with(|p| p.cohorts.get(r).map(|c| c.values.clone()).unwrap_or_default());
                            if vals.len() > 1 {
                                let col = data.with(|p| chart_color(&t, p.palette.max(1)));
                                out.push(stroke(path(&vals), col, 2.0, None));
                            }
                        }
                        out
                    })
                    .size(pct(100.0)),
                )
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    if size.get_untracked() != (b.width, b.height) {
                        size.set((b.width, b.height));
                    }
                });
            let names_col = gui::div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_shrink(0.0)
                .child(
                    gui::div()
                        .role(Role::Row)
                        .display(Display::Flex)
                        .height(ROW)
                        .align_items(Align::Center)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .child(
                            text_bound(move || data.with(|p| p.labels.cohort.clone()))
                                .role(Role::ColumnHeader)
                                .width(84.0),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.labels.size.clone()))
                                .role(Role::ColumnHeader)
                                .width(64.0),
                        ),
                )
                .child(each(
                    move || (0..rows()).collect::<Vec<usize>>(),
                    |r| *r,
                    move |row| {
                        let r = row.key();
                        gui::div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .height(ROW)
                            .text_size(12.0)
                            .font_weight(move || if data.with(|p| r == p.cohorts.len()) { 600 } else { 400 })
                            .child(
                                text_bound(move || {
                                    data.with(|p| {
                                        p.cohorts
                                            .get(r)
                                            .map_or_else(|| p.labels.average.clone(), |c| c.label.clone())
                                    })
                                })
                                .named("cohort-table-cohort")
                                .role(Role::RowHeader)
                                .width(84.0),
                            )
                            .child(
                                text_bound(move || {
                                    data.with(|p| {
                                        let s = p
                                            .cohorts
                                            .get(r)
                                            .map_or_else(|| p.cohorts.iter().map(|c| c.size).sum(), |c| c.size);
                                        #[expect(
                                            clippy::cast_precision_loss,
                                            clippy::as_conversions,
                                            reason = "a head count"
                                        )]
                                        let s = s as f64;
                                        group_number(s, 0)
                                    })
                                })
                                .width(64.0)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                            )
                    },
                ));
            let periods = move || data.with(CohortTableProps::periods);
            let header = gui::div().display(Display::Flex).height(ROW).child(each(
                move || (0..periods()).collect::<Vec<usize>>(),
                |k| *k,
                move |col| {
                    let k = col.key();
                    text_bound(move || data.with(|p| format!("{} {k}", p.labels.period)))
                        .role(Role::ColumnHeader)
                        .width(CELL)
                        .flex_shrink(0.0)
                        .text_align(TextAlign::Center)
                        .padding_top(8.0)
                        .text_size(12.0)
                        .font_weight(move || {
                            if at.get().is_some_and(|(_, a)| a == k) {
                                600
                            } else {
                                400
                            }
                        })
                        .text_color(move || c.get().fg_muted)
                },
            ));
            let grid_rows = each(
                move || (0..rows()).collect::<Vec<usize>>(),
                |r| *r,
                move |row| {
                    let r = row.key();
                    gui::div()
                        .role(Role::Row)
                        .display(Display::Flex)
                        .height(ROW)
                        .child(each(
                            move || (0..periods()).collect::<Vec<usize>>(),
                            |k| *k,
                            move |col| {
                                let k = col.key();
                                let v = move || value_at(r, k);
                                let on = move || at.get() == Some((r, k));
                                gui::div()
                                    .named("cohort-table-cell")
                                    .role(Role::Button)
                                    .aria_label(move || Some(cell_words(r, k)))
                                    .width(CELL)
                                    .height(ROW)
                                    .flex_shrink(0.0)
                                    .padding(1.0)
                                    .child(
                                        gui::div()
                                            .size(pct(100.0))
                                            .radius(4.0)
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .justify_content(Justify::Center)
                                            .text_size(12.0)
                                            .tabular_nums(true)
                                            .background(move || {
                                                let t = c.get();
                                                v().map(|(v, _)| {
                                                    let pal = data.with(|p| chart_color(&t, p.palette.max(1)));
                                                    t.card.mix_oklab(pal, 0.08 + 0.8 * px32(v.clamp(0.0, 1.0)))
                                                })
                                            })
                                            .ring(move || on().then(|| Ring::new(2.0, c.get().fg)))
                                            .text_color(move || {
                                                let t = c.get();
                                                if v().is_some_and(|(v, _)| v > 0.55) {
                                                    t.card
                                                } else {
                                                    t.fg
                                                }
                                            })
                                            .child(text_bound(move || match (v(), metric.get()) {
                                                (Some((v, _)), Some(CohortMetric::Percent) | None) => share(v),
                                                (Some((v, size)), Some(CohortMetric::Count)) => people(size, v),
                                                (None, _) => String::new(),
                                            })),
                                    )
                                    .on_hover(move |h| {
                                        if h {
                                            at.set(Some((r, k)));
                                        }
                                    })
                            },
                        ))
                },
            );
            let keys = move |e: &gui::KeyEvent| -> bool {
                let (n, m) = gui::untracked(|| (rows(), periods()));
                if m == 0 {
                    return false;
                }
                let (r, k) = at.get_untracked().unwrap_or((0, 0));
                let rtl = gui::untracked(|| dir.get()) == gui::Direction::Rtl;
                let (left, right) = if rtl { (1_isize, -1_isize) } else { (-1, 1) };
                let next = match &e.key {
                    _ if at.get_untracked().is_none() => (0, 0),
                    Key::Named(NamedKey::ArrowUp) => (r.saturating_sub(1), k),
                    Key::Named(NamedKey::ArrowDown) => (r.saturating_add(1).min(n.saturating_sub(1)), k),
                    Key::Named(NamedKey::ArrowLeft) => (r, k.saturating_add_signed(left).min(m.saturating_sub(1))),
                    Key::Named(NamedKey::ArrowRight) => (r, k.saturating_add_signed(right).min(m.saturating_sub(1))),
                    _ => return false,
                };
                if !matches!(
                    &e.key,
                    Key::Named(NamedKey::ArrowUp | NamedKey::ArrowDown | NamedKey::ArrowLeft | NamedKey::ArrowRight)
                ) {
                    return false;
                }
                at.set(Some(next));
                true
            };
            let i = Interaction::new();
            super::parts::on_focus(i, move || {
                if at.get_untracked().is_none() {
                    at.set(Some((0, 0)));
                }
            });
            let grid_size = Signal::new((0.0_f32, 0.0_f32));
            gui::div()
                .named("cohort-table")
                .role(Role::Group)
                .aria_label(move || Some(data.with(|p| p.labels.title.clone())))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(10.0)
                .padding(16.0)
                .width(pct(100.0))
                .min_width(0.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .child(
                    gui::div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .child(
                            text_bound(move || data.with(|p| p.labels.title.clone()))
                                .named("cohort-table-title")
                                .flex_grow(1.0)
                                .text_size(14.0)
                                .font_weight(600),
                        )
                        .child(
                            gui::div()
                                .role(Role::Group)
                                .display(Display::Flex)
                                .gap(2.0)
                                .child(switch(CohortMetric::Percent))
                                .child(switch(CohortMetric::Count)),
                        ),
                )
                .child(
                    text_bound(line)
                        .named("cohort-table-line")
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_muted),
                )
                .child(show(
                    move || at.get().is_some(),
                    move || curve.clone().animation(crate::motion::fade_in(crate::motion::DISCLOSE)),
                ))
                .child(
                    gui::div()
                        .role(Role::Table)
                        .aria_label(move || Some(data.with(|p| p.labels.title.clone())))
                        .display(Display::Flex)
                        .child(names_col)
                        .child(
                            plot_box(
                                "cohort-table-grid",
                                c,
                                grid_size,
                                move || data.with(|p| p.labels.title.clone()),
                                i,
                            )
                            .role(Role::Grid)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .overflow_x(Overflow::Scroll)
                            .on_key_down(keys)
                            .child(gui::div().child(header).child(grid_rows)),
                        ),
                )
        })
        .into_element()
    }
}
