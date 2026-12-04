//! Eval results: one eval run. Pass rate, average score, cost and duration against a baseline, then every case with
//! its score, latency and result; filter, sort, and open a case for its input, expected answer, output and the
//! grader's reasoning. While the run goes, cases fill in where they stand, the summary updates in place and a 2 px
//! bar tracks progress.
//!
//! Figures come from the cases unless `metrics` overrides them; the duration is never guessed. With a baseline
//! every figure has a delta: green with an up arrow when it got better, red with a down arrow when worse, whichever
//! direction is good for that figure, and a hidden Better or Worse. Sorting by score starts at the lowest and by
//! latency at the slowest; cases without the figure sort last. Failed includes errored cases.
//!
//! A table: sortable headers are buttons that say their order, each case is one button with its expanded state
//! (the whole row is its hit area), Arrow keys move between cases and Home/End go to the ends. Badges pair hue,
//! icon and word. Progress is a progress bar, and the final counts are announced once. Narrow, expected and output
//! fold away and stay readable in the opened case. Opening is instant; a finished badge swaps in with the 150 ms
//! crossfade (skipped under reduced motion); the bar scales.

use std::rc::Rc;

use gui::component::once::{self, UseModel};
use gui::component::{Row, dynamic_view, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Div, Element, FocusHandle, Icon, Key, KeyEvent, Model, NamedKey, Role, Signal, Toggled, div, icon,
    text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{format_cost, format_time};
use crate::conversation::parts::announcer;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a case is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EvalStatus {
    /// Not started.
    #[default]
    Queued,
    /// Being run or graded.
    Running,
    /// Passed.
    Passed,
    /// Failed.
    Failed,
    /// The case itself errored.
    Errored,
}

impl EvalStatus {
    fn finished(self) -> bool {
        matches!(self, Self::Passed | Self::Failed | Self::Errored)
    }

    fn failing(self) -> bool {
        matches!(self, Self::Failed | Self::Errored)
    }
}

/// One case of the run.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct EvalCase {
    /// Unique in the run.
    pub id: String,
    /// What was asked.
    pub input: String,
    /// The reference answer.
    pub expected: Option<String>,
    /// What the model said.
    pub output: Option<String>,
    /// The grade, 0 to 1.
    pub score: Option<f64>,
    /// Where it is.
    pub status: EvalStatus,
    /// How long it took, ms.
    pub latency_ms: Option<f64>,
    /// What it cost.
    pub cost: Option<f64>,
    /// Which grader scored it (`llm-judge/correctness`).
    pub grader: Option<String>,
    /// Why the grader scored it so.
    pub reasoning: Option<String>,
    /// Why it errored.
    pub error_text: Option<String>,
}

// Total equality (the floats' bits), so cases are list items the engine can compare.
impl PartialEq for EvalCase {
    fn eq(&self, o: &Self) -> bool {
        let b = |v: Option<f64>| v.map(f64::to_bits);
        self.id == o.id
            && self.input == o.input
            && self.expected == o.expected
            && self.output == o.output
            && b(self.score) == b(o.score)
            && self.status == o.status
            && b(self.latency_ms) == b(o.latency_ms)
            && b(self.cost) == b(o.cost)
            && self.grader == o.grader
            && self.reasoning == o.reasoning
            && self.error_text == o.error_text
    }
}
impl Eq for EvalCase {}

impl EvalCase {
    /// Case `id` asking `input`, queued.
    #[must_use]
    pub fn new(id: impl Into<String>, input: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            input: input.into(),
            ..Self::default()
        }
    }

    setters!(
        expected: Option<String>,
        output: Option<String>,
        score: Option<f64>,
        status: EvalStatus,
        latency_ms: Option<f64>,
        cost: Option<f64>,
        grader: Option<String>,
        reasoning: Option<String>,
        error_text: Option<String>,
    );
}

/// A run's figures; each overrides the one computed from the cases.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct EvalMetrics {
    /// Passed over finished, 0 to 1.
    pub pass_rate: Option<f64>,
    /// The mean score.
    pub avg_score: Option<f64>,
    /// The total cost.
    pub cost: Option<f64>,
    /// How long the run took, ms (never computed).
    pub duration_ms: Option<f64>,
}

impl EvalMetrics {
    setters!(pass_rate: Option<f64>, avg_score: Option<f64>, cost: Option<f64>, duration_ms: Option<f64>);
}

/// The run compared against.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct EvalBaseline {
    /// Its name (`main, run 212`).
    pub label: String,
    /// Its figures.
    pub metrics: EvalMetrics,
}

impl EvalBaseline {
    /// The baseline `label` with `metrics`.
    #[must_use]
    pub fn new(label: impl Into<String>, metrics: EvalMetrics) -> Self {
        Self {
            label: label.into(),
            metrics,
        }
    }
}

/// Which cases show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EvalFilter {
    /// Every case.
    #[default]
    All,
    /// Passed ones.
    Passed,
    /// Failed and errored ones.
    Failed,
}

/// What the cases sort by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EvalSortKey {
    /// Their order in the run.
    #[default]
    Index,
    /// Score.
    Score,
    /// Latency.
    Latency,
}

/// A sort: the key and whether it runs the key's natural way (index first, lowest score, slowest).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct EvalSort {
    /// The key.
    pub key: EvalSortKey,
    /// Reversed from the key's natural way.
    pub reversed: bool,
}

impl EvalSort {
    /// Sort by `key` its natural way.
    #[must_use]
    pub const fn by(key: EvalSortKey) -> Self {
        Self { key, reversed: false }
    }
}

/// The figures a run shows: computed from the cases, with `metrics` over them.
#[must_use]
pub fn eval_figures(cases: &[EvalCase], metrics: &EvalMetrics) -> EvalMetrics {
    let finished: Vec<&EvalCase> = cases.iter().filter(|c| c.status.finished()).collect();
    let n = |k: usize| u32::try_from(k).map_or(f64::MAX, f64::from);
    let passed = finished.iter().filter(|c| c.status == EvalStatus::Passed).count();
    let scores: Vec<f64> = finished.iter().filter_map(|c| c.score).collect();
    let costs: Vec<f64> = cases.iter().filter_map(|c| c.cost).collect();
    EvalMetrics {
        pass_rate: metrics
            .pass_rate
            .or_else(|| (!finished.is_empty()).then(|| n(passed) / n(finished.len()))),
        avg_score: metrics
            .avg_score
            .or_else(|| (!scores.is_empty()).then(|| scores.iter().sum::<f64>() / n(scores.len()))),
        cost: metrics.cost.or_else(|| (!costs.is_empty()).then(|| costs.iter().sum())),
        duration_ms: metrics.duration_ms,
    }
}

/// The cases a filter keeps, in a sort's order; cases without the figure go last.
#[must_use]
pub fn eval_order(cases: &[EvalCase], filter: EvalFilter, sort: EvalSort) -> Vec<EvalCase> {
    let mut kept: Vec<(usize, EvalCase)> = cases
        .iter()
        .cloned()
        .enumerate()
        .filter(|(_, c)| match filter {
            EvalFilter::All => true,
            EvalFilter::Passed => c.status == EvalStatus::Passed,
            EvalFilter::Failed => c.status.failing(),
        })
        .collect();
    let figure = |c: &EvalCase| match sort.key {
        EvalSortKey::Index => None,
        // Lowest score first, slowest first.
        EvalSortKey::Score => c.score,
        EvalSortKey::Latency => c.latency_ms.map(|v| -v),
    };
    kept.sort_by(|(ia, a), (ib, b)| {
        let by_index = if sort.key == EvalSortKey::Index && sort.reversed {
            ib.cmp(ia)
        } else {
            ia.cmp(ib)
        };
        match (figure(a), figure(b)) {
            (Some(x), Some(y)) => {
                let o = x.total_cmp(&y);
                let o = if sort.reversed { o.reverse() } else { o };
                o.then(ia.cmp(ib))
            }
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => by_index,
        }
    });
    kept.into_iter().map(|(_, c)| c).collect()
}

/// A figure's change against the baseline: the words (`+6.7 pts`) and whether it got better.
#[must_use]
pub fn eval_delta(figure: EvalFigure, now: f64, base: f64) -> Option<(String, bool)> {
    if !now.is_finite() || !base.is_finite() {
        return None;
    }
    let sign = |v: f64| {
        if v > 0.0 {
            "+"
        } else if v < 0.0 {
            "-"
        } else {
            ""
        }
    };
    let (words, d) = match figure {
        EvalFigure::PassRate => {
            let d = (now - base) * 100.0;
            (format!("{}{:.1}\u{a0}pts", sign(d), d.abs()), d)
        }
        EvalFigure::Score => {
            let d = now - base;
            (format!("{}{:.2}", sign(d), d.abs()), d)
        }
        EvalFigure::Cost | EvalFigure::Duration => {
            if base == 0.0 {
                return None;
            }
            let d = (now - base) / base * 100.0;
            let p = if d.abs() < 10.0 {
                format!("{:.1}", d.abs())
            } else {
                format!("{:.0}", d.abs())
            };
            (format!("{}{p}%", sign(d)), -d)
        }
    };
    (d != 0.0).then_some((words, d > 0.0))
}

/// The summary figures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EvalFigure {
    /// Pass rate: higher is better.
    PassRate,
    /// Average score: higher is better.
    Score,
    /// Cost: lower is better.
    Cost,
    /// Duration: lower is better.
    Duration,
}

/// An eval run being built.
#[must_use = "a run does nothing until placed"]
pub struct EvalResults {
    cases: Value<Vec<EvalCase>>,
    title: Value<String>,
    meta: Value<String>,
    metrics: Value<EvalMetrics>,
    baseline: Value<Option<EvalBaseline>>,
    running: Value<bool>,
    total: Value<Option<usize>>,
    loading: Value<bool>,
    error: Value<Option<String>>,
    on_retry: Option<Callback<()>>,
    threshold: Value<Option<f64>>,
    filter: Bind<EvalFilter>,
    sort: Bind<EvalSort>,
    expanded: Bind<Vec<String>>,
    empty: Value<String>,
    currency: Value<String>,
    max_height: Option<f32>,
}

/// The run of `cases`.
pub fn eval_results<M>(cases: impl IntoValue<Vec<EvalCase>, M>) -> EvalResults {
    EvalResults {
        cases: cases.into_value(),
        title: Value::Fixed(String::new()),
        meta: Value::Fixed(String::new()),
        metrics: Value::Fixed(EvalMetrics::default()),
        baseline: Value::Fixed(None),
        running: Value::Fixed(false),
        total: Value::Fixed(None),
        loading: Value::Fixed(false),
        error: Value::Fixed(None),
        on_retry: None,
        threshold: Value::Fixed(None),
        filter: Bind::default_value(EvalFilter::All),
        sort: Bind::default_value(EvalSort::default()),
        expanded: Bind::default_value(Vec::new()),
        empty: Value::Fixed("No cases in this run".to_owned()),
        currency: Value::Fixed("USD".to_owned()),
        max_height: None,
    }
}

macro_rules! value_setter {
    ($($(#[$doc:meta])* $field:ident: $ty:ty),+ $(,)?) => {
        $(
            $(#[$doc])*
            pub fn $field<M>(mut self, v: impl IntoValue<$ty, M>) -> Self {
                self.$field = v.into_value();
                self
            }
        )+
    };
}

impl EvalResults {
    value_setter!(
        /// The run's name.
        title: String,
        /// Quiet context: dataset and model.
        meta: String,
        /// Figures that override the computed ones, and the duration.
        metrics: EvalMetrics,
        /// The run to compare against: turns on deltas.
        baseline: Option<EvalBaseline>,
        /// Cases still filling in.
        running: bool,
        /// How many cases the run has, for progress.
        total: Option<usize>,
        /// Skeletons in the final layout.
        loading: bool,
        /// Why the run stopped, in a banner above the cases.
        error: Option<String>,
        /// The pass mark.
        threshold: Option<f64>,
        /// What replaces the no cases message.
        empty: String,
        /// The cost's currency (USD).
        currency: String,
    );

    /// Shows Resume run in the error banner.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The filter is the caller's.
    pub fn filter(mut self, m: impl Into<Model<EvalFilter>>) -> Self {
        self.filter = self.filter.with_model(m);
        self
    }

    /// The filter at the start.
    pub fn default_filter(mut self, f: EvalFilter) -> Self {
        self.filter = self.filter.with_default(f);
        self
    }

    /// Hears the filter change.
    pub fn on_filter_change(mut self, f: impl Fn(EvalFilter) + 'static) -> Self {
        self.filter = self.filter.on_change(f);
        self
    }

    /// The sort is the caller's.
    pub fn sort(mut self, m: impl Into<Model<EvalSort>>) -> Self {
        self.sort = self.sort.with_model(m);
        self
    }

    /// The sort at the start.
    pub fn default_sort(mut self, s: EvalSort) -> Self {
        self.sort = self.sort.with_default(s);
        self
    }

    /// Hears the sort change.
    pub fn on_sort_change(mut self, f: impl Fn(EvalSort) + 'static) -> Self {
        self.sort = self.sort.on_change(f);
        self
    }

    /// The open cases are the caller's, by id.
    pub fn expanded(mut self, m: impl Into<Model<Vec<String>>>) -> Self {
        self.expanded = self.expanded.with_model(m);
        self
    }

    /// The open cases at the start.
    pub fn default_expanded(mut self, ids: Vec<String>) -> Self {
        self.expanded = self.expanded.with_default(ids);
        self
    }

    /// Hears the open cases change.
    pub fn on_expanded_change(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.expanded = self.expanded.on_change(f);
        self
    }

    /// The table scrolls inside this height, px.
    pub fn max_height(mut self, px: f32) -> Self {
        self.max_height = Some(px);
        self
    }
}

/// What the parts share.
#[derive(Clone)]
struct Cx {
    c: ChatcnHandle,
    me: Rc<EvalResults>,
    filter: UseModel<EvalFilter>,
    sort: UseModel<EvalSort>,
    open: UseModel<Vec<String>>,
    rows: Signal<Vec<(String, FocusHandle)>>,
    width: Signal<f32>,
}

impl Cx {
    fn cases(&self) -> Vec<EvalCase> {
        crate::read(&self.me.cases)
    }

    fn shown(&self) -> Vec<EvalCase> {
        eval_order(
            &self.cases(),
            self.filter.get().unwrap_or_default(),
            self.sort.get().unwrap_or_default(),
        )
    }

    fn narrow(&self) -> bool {
        self.width.get() < 560.0
    }

    fn toggle(&self, id: &str) {
        let mut v = self.open.get_untracked().unwrap_or_default();
        if let Some(k) = v.iter().position(|x| x == id) {
            v.remove(k);
        } else {
            v.push(id.to_owned());
        }
        self.open.set(v);
    }
}

impl IntoElement for EvalResults {
    fn into_element(self) -> Element {
        let me = Rc::new(self);
        once::component(move || {
            let cx = Cx {
                c: use_chatcn(),
                filter: once::use_model(me.filter.clone()),
                sort: once::use_model(me.sort.clone()),
                open: once::use_model(me.expanded.clone()),
                me: me.clone(),
                rows: Signal::new(Vec::new()),
                width: Signal::new(f32::MAX),
            };
            // Opened ids that left the data are dropped.
            let (prune, ids) = (cx.clone(), cx.clone());
            let _ = gui::watch(
                move || ids.cases().into_iter().map(|c| c.id).collect::<Vec<_>>(),
                move |ids: &Vec<String>, _| {
                    let open = prune.open.get_untracked().unwrap_or_default();
                    let kept: Vec<String> = open.iter().filter(|x| ids.contains(x)).cloned().collect();
                    if kept.len() != open.len() && !prune.open.is_controlled() {
                        prune.open.set(kept);
                    }
                },
            );
            let c = cx.c;
            let (l1, l2) = (cx.clone(), cx.clone());
            let (e1, e2) = (cx.clone(), cx.clone());
            let a = cx.clone();
            let w = cx.width;
            div()
                .named("eval-results")
                .role(Role::Region)
                .aria_label({
                    let cx = cx.clone();
                    move || {
                        let t = crate::read(&cx.me.title);
                        Some(if t.is_empty() { "Eval results".to_owned() } else { t })
                    }
                })
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .min_width(0.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .overflow(Overflow::Hidden)
                .on_measured(move |b| {
                    if (w.get_untracked() - b.width).abs() > 0.5 {
                        w.set(b.width);
                    }
                })
                .child(header(cx.clone()))
                .child(summary(cx.clone()))
                .child(show(
                    move || crate::read(&e1.me.error).is_some(),
                    move || error_banner(e2.clone()),
                ))
                .child(toolbar(cx.clone()))
                .child(
                    show(move || crate::read(&l1.me.loading), move || skeleton(l2.c))
                        .or_else(move || table(cx.clone())),
                )
                .child(announcer("eval-results-announce", move || {
                    let cases = a.cases();
                    if crate::read(&a.me.running) || crate::read(&a.me.loading) || cases.is_empty() {
                        return String::new();
                    }
                    let passed = cases.iter().filter(|c| c.status == EvalStatus::Passed).count();
                    let failed = cases.iter().filter(|c| c.status.failing()).count();
                    format!("{} cases: {passed} passed, {failed} failed", cases.len())
                }))
        })
        .into_element()
    }
}

/// Title, meta, progress and its bar.
fn header(cx: Cx) -> Div {
    let c = cx.c;
    let (t, m, b, p, r) = (cx.clone(), cx.clone(), cx.clone(), cx.clone(), cx.clone());
    let q = cx;
    let progress = move || {
        let cases = p.cases();
        let done = cases.iter().filter(|c| c.status.finished()).count();
        let total = crate::read(&p.me.total).unwrap_or(cases.len()).max(done);
        (done, total)
    };
    let progress = Rc::new(progress);
    let (p1, p2, p3) = (progress.clone(), progress.clone(), progress);
    let running = move || crate::read(&r.me.running);
    div()
        .named("eval-results-header")
        .position(Position::Relative)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .padding_x(16.0)
        .padding_y(12.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .flex_grow(1.0)
                .min_width(0.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .child(
                    text_bound(move || crate::read(&t.me.title))
                        .named("eval-results-title")
                        .text_size(14.0)
                        .font_weight(600),
                )
                .child(
                    text_bound(move || crate::read(&m.me.meta))
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(
            text_bound(move || {
                if !running() {
                    return crate::read(&b.me.baseline)
                        .map_or_else(String::new, |b| format!("Compared with {}", b.label));
                }
                let (d, t) = p1();
                format!("{d} of {t}")
            })
            .named("eval-results-progress-text")
            .text_size(12.0)
            .tabular_nums(true)
            .text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || crate::read(&q.me.running),
            move || {
                let (p2, p3) = (p2.clone(), p3.clone());
                div()
                    .named("eval-results-progress")
                    .role(Role::ProgressIndicator)
                    .aria_label("Run progress")
                    .aria_value_range(move || {
                        let (d, t) = p2();
                        gui::ValueRange::default()
                            .min(0.0)
                            .max(u32::try_from(t).map_or(1.0, f64::from))
                            .now(Some(u32::try_from(d).map_or(0.0, f64::from)))
                            .text(Some(format!("{d} of {t} cases")))
                    })
                    .position(Position::Absolute)
                    .left(0.0)
                    .right(0.0)
                    .bottom(-1.0)
                    .height(2.0)
                    .background(move || c.get().fill)
                    .child(div().height(2.0).background(move || c.get().fg).width(move || {
                        let (d, t) = p3();
                        let share = if t == 0 {
                            0.0
                        } else {
                            u16::try_from(d).map_or(1.0, f32::from) / u16::try_from(t).map_or(1.0, f32::from)
                        };
                        pct(share * 100.0)
                    }))
            },
        ))
}

/// The four figures with their deltas.
fn summary(cx: Cx) -> Div {
    let c = cx.c;
    let figure = |which: EvalFigure, label: &'static str| {
        let (v, d, s) = (cx.clone(), cx.clone(), cx.clone());
        let pick = move |m: &EvalMetrics| match which {
            EvalFigure::PassRate => m.pass_rate,
            EvalFigure::Score => m.avg_score,
            EvalFigure::Cost => m.cost,
            EvalFigure::Duration => m.duration_ms,
        };
        let now = move |cx: &Cx| pick(&eval_figures(&cx.cases(), &crate::read(&cx.me.metrics)));
        let value = move || {
            let cur = crate::read(&v.me.currency);
            now(&v).map_or_else(
                || "-".to_owned(),
                |x| match which {
                    EvalFigure::PassRate => {
                        let p = x * 100.0;
                        if (p - p.round()).abs() < 0.05 {
                            format!("{p:.0}%")
                        } else {
                            format!("{p:.1}%")
                        }
                    }
                    EvalFigure::Score => format!("{x:.2}"),
                    EvalFigure::Cost => format_cost(x, &cur),
                    EvalFigure::Duration => format_time(x),
                },
            )
        };
        let delta = move || {
            let base = crate::read(&d.me.baseline)?;
            eval_delta(which, now(&d)?, pick(&base.metrics)?)
        };
        let delta = Rc::new(delta);
        let (d1, d2, d3) = (delta.clone(), delta.clone(), delta);
        let so_far = move || crate::read(&s.me.running) && matches!(which, EvalFigure::Cost | EvalFigure::Duration);
        div()
            .named("eval-results-figure")
            .role(Role::Group)
            .aria_label(label)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(2.0)
            .min_width(0.0)
            .child(gui::text(label).text_size(12.0).text_color(move || c.get().fg_subtle))
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Baseline)
                    .gap(6.0)
                    .flex_wrap(true)
                    .child(text_bound(value).text_size(18.0).font_weight(600).tabular_nums(true))
                    .child(show(
                        move || d1().is_some(),
                        move || {
                            let (d2, d3) = (d2.clone(), d3.clone());
                            div()
                                .named("eval-results-delta")
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(2.0)
                                .icon_size(12.0)
                                .text_size(12.0)
                                .tabular_nums(true)
                                .text_color(move || {
                                    if d2().is_some_and(|(_, better)| better) {
                                        c.get().status.green.fg
                                    } else {
                                        c.get().status.red.fg
                                    }
                                })
                                .child(dynamic_view(
                                    {
                                        let d = d3.clone();
                                        move || d().is_some_and(|(_, b)| b)
                                    },
                                    |better: &bool| {
                                        icon(if *better { Icon::ArrowUp } else { Icon::ArrowDown }).aria_hidden(true)
                                    },
                                ))
                                .child(text_bound(move || {
                                    d3().map_or_else(String::new, |(w, b)| {
                                        format!("{}{w}", if b { "Better: " } else { "Worse: " })
                                    })
                                }))
                        },
                    ))
                    .child(show(so_far, move || {
                        gui::text("So far")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                    })),
            )
    };
    div()
        .named("eval-results-summary")
        .display(Display::Grid)
        .grid_columns({
            let cx = cx.clone();
            move || gui::style::Tracks::repeat(if cx.narrow() { 2 } else { 4 }, gui::Track::Fr(1.0))
        })
        .gap(16.0)
        .padding(16.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(figure(EvalFigure::PassRate, "Pass rate"))
        .child(figure(EvalFigure::Score, "Average score"))
        .child(figure(EvalFigure::Cost, "Cost"))
        .child(figure(EvalFigure::Duration, "Duration"))
}

/// Why the run stopped, and Resume run.
fn error_banner(cx: Cx) -> Div {
    let c = cx.c;
    let words = cx.clone();
    let retry = cx.me.on_retry.clone();
    div()
        .named("eval-results-error")
        .role(Role::Alert)
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(8.0)
        .padding(12.0)
        .margin_x(16.0)
        .margin_top(12.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().status.red.bg)
        .text_color(move || c.get().status.red.fg)
        .icon_size(14.0)
        .text_size(13.0)
        .child(icon(Icon::CircleAlert).aria_hidden(true).margin_top(2.0))
        .child(text_bound(move || crate::read(&words.me.error).unwrap_or_default()).flex_grow(1.0))
        .when_some(retry, |d, f| {
            d.child(
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("eval-results-retry")
                    .child("Resume run")
                    .on_click(move |_| {
                        let _ = f.call(());
                    }),
            )
        })
}

/// Filter buttons and the pass mark.
fn toolbar(cx: Cx) -> Div {
    let c = cx.c;
    let chip = |f: EvalFilter, label: &'static str| {
        let (on, n, set) = (cx.clone(), cx.clone(), cx.clone());
        let i = Interaction::new();
        let is_on = Rc::new(move || on.filter.get() == Some(f));
        let (o1, o2, o3) = (is_on.clone(), is_on.clone(), is_on);
        div()
            .named("eval-results-filter")
            .interaction(i)
            .role(Role::Button)
            .focusable()
            .aria_label(label)
            .aria_pressed(move || Some(if o1() { Toggled::True } else { Toggled::False }))
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .height(28.0)
            .padding_x(10.0)
            .radius(move || c.get().radius.md)
            .text_size(13.0)
            .font_weight(500)
            .cursor(Cursor::Pointer)
            .text_color(move || if o2() { c.get().fg } else { c.get().fg_muted })
            .background(move || {
                if o3() {
                    Some(c.get().fill_active)
                } else {
                    i.hovered().then(|| c.get().fill_hover)
                }
            })
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| set.filter.set(f))
            .child(gui::text(label))
            .child(
                text_bound(move || {
                    let cases = n.cases();
                    match f {
                        EvalFilter::All => cases.len(),
                        EvalFilter::Passed => cases.iter().filter(|c| c.status == EvalStatus::Passed).count(),
                        EvalFilter::Failed => cases.iter().filter(|c| c.status.failing()).count(),
                    }
                    .to_string()
                })
                .tabular_nums(true)
                .text_color(move || c.get().fg_subtle),
            )
    };
    let t = cx.clone();
    div()
        .named("eval-results-toolbar")
        .role(Role::Toolbar)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .padding_x(16.0)
        .padding_y(10.0)
        .child(chip(EvalFilter::All, "All"))
        .child(chip(EvalFilter::Passed, "Passed"))
        .child(chip(EvalFilter::Failed, "Failed"))
        .child(div().flex_grow(1.0))
        .child(
            text_bound(move || crate::read(&t.me.threshold).map_or_else(String::new, |v| format!("Pass at {v:.2}")))
                .named("eval-results-threshold")
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle),
        )
}

/// The grid columns: number, input, expected, output, score, latency, result; narrow folds expected and output.
fn columns(narrow: bool) -> Vec<gui::Track> {
    use gui::Track::{Fr, Px};
    if narrow {
        vec![Px(32.0), Fr(1.0), Px(52.0), Px(68.0), Px(72.0)]
    } else {
        vec![Px(32.0), Fr(1.2), Fr(1.0), Fr(1.0), Px(52.0), Px(68.0), Px(72.0)]
    }
}

/// A sortable header: a button that says its order.
fn sort_head(cx: &Cx, label: &'static str, key: EvalSortKey) -> Div {
    let c = cx.c;
    let (on, set) = (cx.clone(), cx.clone());
    let i = Interaction::new();
    let is_on = move || on.sort.get().is_some_and(|s| s.key == key);
    let order = {
        let cx = cx.clone();
        move || {
            let s = cx.sort.get().unwrap_or_default();
            if s.key != key {
                return "not sorted".to_owned();
            }
            let natural = match key {
                EvalSortKey::Index => "ascending",
                EvalSortKey::Score => "ascending",
                EvalSortKey::Latency => "descending",
            };
            let other = if natural == "ascending" {
                "descending"
            } else {
                "ascending"
            };
            format!("sorted {}", if s.reversed { other } else { natural })
        }
    };
    div()
        .named("eval-results-sort")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(label)
        .aria_description(order)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(2.0)
        .cursor(Cursor::Pointer)
        .icon_size(12.0)
        .text_color(move || {
            if is_on() || i.hovered() {
                c.get().fg
            } else {
                c.get().fg_subtle
            }
        })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            let s = set.sort.get_untracked().unwrap_or_default();
            let next = if s.key == key {
                EvalSort {
                    key,
                    reversed: !s.reversed,
                }
            } else {
                EvalSort::by(key)
            };
            set.sort.set(next);
        })
        .child(gui::text(label))
        .child(icon(Icon::ArrowUpDown).aria_hidden(true))
}

/// The cases table.
fn table(cx: Cx) -> Element {
    let c = cx.c;
    let (n1, n2, n3) = (cx.clone(), cx.clone(), cx.clone());
    let cell = |words: &'static str| div().role(Role::ColumnHeader).child(gui::text(words));
    let head = div()
        .named("eval-results-head")
        .role(Role::Row)
        .display(Display::Grid)
        .grid_columns(move || columns(n1.narrow()))
        .column_gap(12.0)
        .padding_x(16.0)
        .padding_y(8.0)
        .border_top(1.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || c.get().fg_subtle)
        .child(
            div()
                .role(Role::ColumnHeader)
                .child(sort_head(&cx, "Case", EvalSortKey::Index)),
        )
        .child(cell("Input"))
        .child(cell("Expected").display(move || if n2.narrow() { Display::None } else { Display::Block }))
        .child(cell("Output").display(move || if n3.narrow() { Display::None } else { Display::Block }))
        .child(
            div()
                .role(Role::ColumnHeader)
                .child(sort_head(&cx, "Score", EvalSortKey::Score)),
        )
        .child(
            div()
                .role(Role::ColumnHeader)
                .child(sort_head(&cx, "Latency", EvalSortKey::Latency)),
        )
        .child(cell("Result"));
    // Arrow keys and Home/End move between the cases shown.
    let nav = cx.clone();
    let keys = move |ev: &KeyEvent| {
        let shown: Vec<String> = gui::untrack(|| nav.shown()).into_iter().map(|c| c.id).collect();
        let rows = nav.rows.get_untracked();
        let at = rows.iter().find(|(_, h)| h.is_focused()).map(|(id, _)| id.clone());
        let Some(at) = at.and_then(|id| shown.iter().position(|x| *x == id)) else {
            return false;
        };
        let last = shown.len().saturating_sub(1);
        let to = match ev.key {
            Key::Named(NamedKey::ArrowDown) => at.saturating_add(1).min(last),
            Key::Named(NamedKey::ArrowUp) => at.saturating_sub(1),
            Key::Named(NamedKey::Home) => 0,
            Key::Named(NamedKey::End) => last,
            _ => return false,
        };
        if let Some(id) = shown.get(to)
            && let Some((_, h)) = rows.iter().find(|(x, _)| x == id)
        {
            h.focus();
        }
        true
    };
    let (e1, e2) = (cx.clone(), cx.clone());
    let list = cx.clone();
    let body = div()
        .named("eval-results-body")
        .role(Role::RowGroup)
        .on_key_down(keys)
        .child(each(move || list.shown(), |c: &EvalCase| c.id.clone(), {
            let cx = cx.clone();
            move |row| case_row(cx.clone(), row)
        }))
        .child(show(
            move || e1.cases().is_empty(),
            move || {
                let e2 = e2.clone();
                div()
                    .named("eval-results-empty")
                    .padding(24.0)
                    .text_align(TextAlign::Center)
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
                    .child(text_bound(move || crate::read(&e2.me.empty)))
            },
        ));
    let scroll = div().child(head).child(body).role(Role::Table).aria_label("Cases");
    match cx.me.max_height {
        Some(h) => scroll.max_height(h).overflow_y(Overflow::Scroll).into_element(),
        None => scroll.into_element(),
    }
}

/// A pass, fail or error badge: hue, icon and word.
fn badge(c: ChatcnHandle, status: EvalStatus) -> Div {
    let (glyph, word): (Option<Icon>, &str) = match status {
        EvalStatus::Queued => (None, "Queued"),
        EvalStatus::Running => (None, "Running"),
        EvalStatus::Passed => (Some(Icon::CircleCheck), "Pass"),
        EvalStatus::Failed => (Some(Icon::CircleX), "Fail"),
        EvalStatus::Errored => (Some(Icon::TriangleAlert), "Error"),
    };
    let d = div()
        .named("eval-results-badge")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .icon_size(12.0)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || match status {
            EvalStatus::Passed => c.get().status.green.fg,
            EvalStatus::Failed | EvalStatus::Errored => c.get().status.red.fg,
            _ => c.get().fg_subtle,
        });
    let d = match (glyph, status) {
        (Some(g), _) => d.child(icon(g).aria_hidden(true)),
        (None, EvalStatus::Running) => d.child(shadcn::spinner().size(12.0)),
        _ => d,
    };
    d.child(gui::text(word))
}

/// A case: its row (one button) and, opened, its details.
fn case_row(cx: Cx, row: Row<EvalCase, String>) -> Div {
    let c = cx.c;
    let id = row.key();
    let focus = FocusHandle::new();
    let joined = id.clone();
    let rows = cx.rows;
    gui::component::on_mounted(move || {
        if rows.is_alive() {
            rows.update(|v| v.push((joined, focus)));
        }
    });
    let gone = id.clone();
    gui::on_cleanup(move || {
        if rows.is_alive() {
            rows.update(|v| v.retain(|(x, _)| *x != gone));
        }
    });
    let (o1, o2, t) = (cx.clone(), cx.clone(), cx.clone());
    let open_id = id.clone();
    let open = Rc::new(move || o1.open.get().is_some_and(|v| v.contains(&open_id)));
    let (op1, op2) = (open.clone(), open);
    let (n1, n2, n3) = (cx.clone(), cx.clone(), cx.clone());
    let i = Interaction::new();
    let index = {
        let cx = cx.clone();
        let id = id.clone();
        move || {
            cx.cases()
                .iter()
                .position(|c| c.id == id)
                .map_or_else(String::new, |k| k.saturating_add(1).to_string())
        }
    };
    let quiet = move |f: fn(&EvalCase) -> Option<String>| {
        text_bound(move || row.with_item(|c| f(c).unwrap_or_default()))
            .text_size(13.0)
            .line_clamp(2)
            .min_width(0.0)
    };
    let swap = move || {
        dynamic_view(
            move || row.with_item(|c| c.status),
            move |s: &EvalStatus| {
                let b = badge(c, *s);
                if s.finished() && !motion::reduced() {
                    b.animation(motion::fade_in(motion::FAST))
                } else {
                    b
                }
            },
        )
    };
    let tid = id.clone();
    div()
        .named("eval-results-case")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .named("eval-results-row")
                .interaction(i)
                .track_focus(focus)
                .role(Role::Button)
                .focusable()
                .aria_expanded(move || Some(op1()))
                .aria_label(move || Some(row.with_item(|c| c.input.clone())))
                .display(Display::Grid)
                .grid_columns(move || columns(n1.narrow()))
                .column_gap(12.0)
                .align_items(Align::Start)
                .padding_x(16.0)
                .padding_y(10.0)
                .cursor(Cursor::Pointer)
                .background(move || i.hovered().then(|| c.get().fill_hover))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| t.toggle(&tid))
                .on_key_down({
                    move |ev: &KeyEvent| match &ev.key {
                        Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Space) => {
                            cx.toggle(&id);
                            true
                        }
                        Key::Character(ch) if ch == " " => {
                            cx.toggle(&id);
                            true
                        }
                        _ => false,
                    }
                })
                .child(
                    text_bound(index)
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle),
                )
                .child(quiet(|c| Some(c.input.clone())))
                .child(
                    quiet(|c| c.expected.clone())
                        .display(move || if n2.narrow() { Display::None } else { Display::Block }),
                )
                .child(
                    quiet(|c| match c.status {
                        EvalStatus::Running => Some("Generating\u{2026}".to_owned()),
                        EvalStatus::Errored => c.error_text.clone().or_else(|| c.output.clone()),
                        _ => c.output.clone(),
                    })
                    .display(move || if n3.narrow() { Display::None } else { Display::Block }),
                )
                .child(
                    text_bound(move || {
                        row.with_item(|c| c.score.map_or_else(|| "-".to_owned(), |s| format!("{s:.2}")))
                    })
                    .named("eval-results-score")
                    .text_size(13.0)
                    .tabular_nums(true),
                )
                .child(
                    text_bound(move || row.with_item(|c| c.latency_ms.map_or_else(|| "-".to_owned(), format_time)))
                        .text_size(13.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_muted),
                )
                .child(swap()),
        )
        .child(show(move || op2(), move || details(o2.clone(), row)))
}

/// An opened case: input, expected, output and the grader's reasoning.
fn details(cx: Cx, row: Row<EvalCase, String>) -> Div {
    let c = cx.c;
    let block = move |label: &'static str, f: fn(&EvalCase) -> Option<String>| {
        show(
            move || row.with_item(|c| f(c).is_some()),
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(
                        gui::text(label)
                            .text_size(12.0)
                            .font_weight(500)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(text_bound(move || row.with_item(|c| f(c).unwrap_or_default())).text_size(13.0))
            },
        )
    };
    let th = cx;
    let scored = move || {
        row.with_item(|case| {
            let score = case.score?;
            let mark = crate::read(&th.me.threshold);
            Some(match mark {
                Some(m) if score < m => format!("Scored {score:.2}, below the {m:.2} pass mark"),
                Some(m) => format!("Scored {score:.2}, at or above the {m:.2} pass mark"),
                None => format!("Scored {score:.2}"),
            })
        })
    };
    let has_reasoning = move || row.with_item(|c| c.reasoning.is_some() || c.grader.is_some());
    div()
        .named("eval-results-details")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .padding_x(16.0)
        .padding_bottom(14.0)
        .padding_left(60.0)
        .child(block("Input", |c| Some(c.input.clone())))
        .child(block("Expected", |c| c.expected.clone()))
        .child(block("Output", |c| c.output.clone().or_else(|| c.error_text.clone())))
        .child(show(has_reasoning, move || {
            let scored = scored.clone();
            div()
                .named("eval-results-reasoning")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .padding(12.0)
                .radius(move || c.get().radius.md)
                .background(move || c.get().inset)
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .text_size(12.0)
                        .child(gui::text("Grader reasoning").font_weight(500))
                        .child(
                            text_bound(move || row.with_item(|c| c.grader.clone().unwrap_or_default()))
                                .font_family(move || c.mono())
                                .text_color(move || c.get().fg_subtle),
                        ),
                )
                .child(
                    text_bound(move || scored().unwrap_or_default())
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(text_bound(move || row.with_item(|c| c.reasoning.clone().unwrap_or_default())).text_size(13.0))
        }))
}

/// Skeleton rows in the final layout; skeletons do not shimmer.
fn skeleton(c: ChatcnHandle) -> Element {
    (0..4)
        .fold(
            div()
                .named("eval-results-skeleton")
                .aria_label("Loading cases")
                .role(Role::Status),
            |d, _| {
                d.child(
                    div()
                        .display(Display::Flex)
                        .gap(12.0)
                        .padding_x(16.0)
                        .padding_y(12.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .child(
                            div()
                                .width(20.0)
                                .height(12.0)
                                .radius(4.0)
                                .background(move || c.get().fill),
                        )
                        .child(
                            div()
                                .flex_grow(1.0)
                                .height(12.0)
                                .radius(4.0)
                                .background(move || c.get().fill),
                        )
                        .child(
                            div()
                                .width(52.0)
                                .height(12.0)
                                .radius(4.0)
                                .background(move || c.get().fill),
                        ),
                )
            },
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(id: &str, status: EvalStatus, score: Option<f64>, latency: Option<f64>) -> EvalCase {
        EvalCase::new(id, id).status(status).score(score).latency_ms(latency)
    }

    #[test]
    fn worst_first_sorts_and_missing_figures_go_last() {
        let cases = vec![
            case("a", EvalStatus::Passed, Some(0.9), Some(1_800.0)),
            case("b", EvalStatus::Failed, Some(0.1), Some(1_300.0)),
            case("c", EvalStatus::Running, None, None),
            case("d", EvalStatus::Errored, None, Some(4_000.0)),
        ];
        let ids = |v: Vec<EvalCase>| v.into_iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(
            ids(eval_order(&cases, EvalFilter::All, EvalSort::by(EvalSortKey::Score))),
            ["b", "a", "c", "d"]
        );
        assert_eq!(
            ids(eval_order(&cases, EvalFilter::All, EvalSort::by(EvalSortKey::Latency))),
            ["d", "a", "b", "c"]
        );
        assert_eq!(
            ids(eval_order(&cases, EvalFilter::Failed, EvalSort::default())),
            ["b", "d"]
        );
        let rev = EvalSort {
            key: EvalSortKey::Score,
            reversed: true,
        };
        assert_eq!(ids(eval_order(&cases, EvalFilter::All, rev)), ["a", "b", "c", "d"]);
    }

    #[test]
    fn figures_come_from_finished_cases_and_deltas_know_which_way_is_good() {
        let cases = vec![
            case("a", EvalStatus::Passed, Some(0.9), None).cost(Some(0.01)),
            case("b", EvalStatus::Failed, Some(0.5), None).cost(Some(0.02)),
            case("c", EvalStatus::Queued, None, None),
        ];
        let f = eval_figures(&cases, &EvalMetrics::default());
        assert_eq!(f.pass_rate, Some(0.5));
        assert!(f.avg_score.is_some_and(|s| (s - 0.7).abs() < 1e-9));
        assert!(f.duration_ms.is_none(), "never guessed");
        assert_eq!(
            eval_delta(EvalFigure::PassRate, 0.667, 0.6),
            Some(("+6.7\u{a0}pts".to_owned(), true))
        );
        assert_eq!(
            eval_delta(EvalFigure::Cost, 0.042, 0.045),
            Some(("-6.7%".to_owned(), true))
        );
        assert_eq!(
            eval_delta(EvalFigure::Duration, 41_600.0, 36_000.0),
            Some(("+16%".to_owned(), false))
        );
        assert_eq!(eval_delta(EvalFigure::Score, 0.7, 0.7), None);
    }
}
