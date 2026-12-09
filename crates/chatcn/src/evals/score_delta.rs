//! Score delta: a score and its change against a baseline. Inline, as a stat tile with the run history as a sparkline
//! (the baseline dashed across it, the last point in the change colour), or two runs compared metric by metric on
//! tracks (the baseline a hollow dot, now a solid one, the gap coloured by direction; the dots glide over 280 ms when
//! the data changes, at once under reduced motion). Shares read as percent with the change in points; numbers take up
//! to two decimals or fixed `digits`. With `higher_is_better` false the colours and words flip. Every change carries a
//! hidden "better", "worse" or "unchanged"; sparklines and tracks are decorative.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Div, Element, Role, Signal, div, text_bound};

use super::scores_parts::{Change, ScoreFormat, ScoreKind, by_key, change_chip, direction_color, keys};
use crate::data::parts::{canvas, fill, fl, px32, stroke};
use crate::theme::use_chatcn;

/// How large an inline score reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ScoreDeltaSize {
    /// Body text, 15 px.
    #[default]
    Inline,
    /// A display figure, 28 px.
    Display,
}

/// An inline score delta's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ScoreDeltaProps {
    /// Now.
    pub value: f64,
    /// Before; `None` shows the score alone.
    pub baseline: Option<f64>,
    /// How the score and change read.
    pub format: ScoreFormat,
    /// Only the change.
    pub delta_only: bool,
    /// Body or display size.
    pub size: ScoreDeltaSize,
    /// Monospace and gray, with no hue.
    pub mono: bool,
}

/// Setters of a props type's [`ScoreFormat`] fields.
macro_rules! format_setters {
    () => {
        /// Set what the score is.
        #[must_use]
        pub fn kind(mut self, v: ScoreKind) -> Self {
            self.format.kind = v;
            self
        }
        /// Set whether higher is better.
        #[must_use]
        pub fn higher_is_better(mut self, v: bool) -> Self {
            self.format.higher_is_better = v;
            self
        }
        /// Set fixed decimals for a number score.
        #[must_use]
        pub fn digits(mut self, v: u8) -> Self {
            self.format.digits = Some(v);
            self
        }
        /// Set what follows a number score (`" s"`).
        #[must_use]
        pub fn unit(mut self, v: impl Into<String>) -> Self {
            self.format.unit = v.into();
            self
        }
        /// Set what goes before a number score (`"$"`).
        #[must_use]
        pub fn prefix(mut self, v: impl Into<String>) -> Self {
            self.format.prefix = v.into();
            self
        }
    };
}

impl ScoreDeltaProps {
    /// `value` against `baseline`.
    #[must_use]
    pub fn new(value: f64, baseline: Option<f64>) -> Self {
        Self {
            value,
            baseline,
            ..Self::default()
        }
    }
    setters!(
        value: f64,
        baseline: Option<f64>,
        format: ScoreFormat,
        delta_only: bool,
        size: ScoreDeltaSize,
        mono: bool
    );
    format_setters!();

    fn change(&self) -> Option<Change> {
        self.baseline.map(|b| Change::of(&self.format, self.value, b))
    }
}

/// An inline score and its change (a value or a closure; every field may change while mounted).
pub fn score_delta<M>(props: impl IntoValue<ScoreDeltaProps, M>) -> Element {
    let source = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&source));
        div()
            .named("score-delta")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .nowrap(true)
            .tabular_nums(true)
            .font_family(move || {
                if data.with(|p| p.mono) {
                    c.mono()
                } else {
                    c.shadcn().font(shadcn::design::FontRole::Sans)
                }
            })
            .child(show(
                move || data.with(|p| !p.delta_only),
                move || {
                    text_bound(move || data.with(|p| p.format.score(p.value)))
                        .named("score-delta-value")
                        .font_weight(500)
                        .text_size(move || match data.with(|p| p.size) {
                            ScoreDeltaSize::Inline => 15.0,
                            ScoreDeltaSize::Display => 28.0,
                        })
                        .text_color(move || c.get().fg)
                },
            ))
            .child(show(
                move || data.with(|p| p.baseline.is_some()),
                move || {
                    change_chip(
                        c,
                        move || data.with(ScoreDeltaProps::change),
                        move || data.with(|p| !p.mono),
                    )
                    .named("score-delta-change")
                },
            ))
            .into_element()
    })
    .into_element()
}

/// A stat tile's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ScoreDeltaTileProps {
    /// What the score measures.
    pub label: String,
    /// Now.
    pub value: f64,
    /// Before; `None` shows no change.
    pub baseline: Option<f64>,
    /// How the score and change read.
    pub format: ScoreFormat,
    /// Earlier runs, oldest first (the last is usually now); fewer than two draws no sparkline.
    pub history: Vec<f64>,
    /// A line under the sparkline.
    pub caption: String,
}

impl ScoreDeltaTileProps {
    /// A tile named `label` showing `value` against `baseline`.
    #[must_use]
    pub fn new(label: impl Into<String>, value: f64, baseline: Option<f64>) -> Self {
        Self {
            label: label.into(),
            value,
            baseline,
            ..Self::default()
        }
    }
    setters!(
        label: String,
        value: f64,
        baseline: Option<f64>,
        format: ScoreFormat,
        history: Vec<f64>,
        caption: String
    );
    format_setters!();

    fn change(&self) -> Option<Change> {
        self.baseline.map(|b| Change::of(&self.format, self.value, b))
    }

    fn drawable(&self) -> bool {
        self.history.iter().filter(|v| v.is_finite()).count() >= 2
    }
}

/// The sparkline in a box `w`×`h`: the history, the baseline dashed across, the last point in `last`.
fn sparkline(
    p: &ScoreDeltaTileProps,
    w: f32,
    h: f32,
    line: gui::Color,
    dash: gui::Color,
    last: gui::Color,
) -> Vec<gui::Figure> {
    let pts: Vec<f64> = p.history.iter().copied().filter(|v| v.is_finite()).collect();
    if pts.len() < 2 || w <= 4.0 {
        return Vec::new();
    }
    let all = pts.iter().copied().chain(p.baseline.filter(|b| b.is_finite()));
    let (lo, hi) = all.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    let span = if hi > lo { hi - lo } else { 1.0 };
    let pad = 3.0;
    let y = |v: f64| pad + (h - 2.0 * pad) * (1.0 - px32((v - lo) / span));
    let step = (w - 2.0 * pad) / px32(fl(pts.len().saturating_sub(1)));
    let x = |i: usize| pad + step * px32(fl(i));
    let mut out = Vec::new();
    if let Some(b) = p.baseline.filter(|b| b.is_finite()) {
        let path = gui::Path::builder().move_to(0.0, y(b)).line_to(w, y(b));
        out.push(stroke(path, dash, 1.0, Some(&[2.0, 3.0])));
    }
    let mut path = gui::Path::builder();
    for (i, v) in pts.iter().enumerate() {
        path = if i == 0 {
            path.move_to(x(i), y(*v))
        } else {
            path.line_to(x(i), y(*v))
        };
    }
    out.push(stroke(path, line, 1.25, None));
    if let Some(v) = pts.last() {
        out.push(fill(
            gui::Path::circle(x(pts.len().saturating_sub(1)), y(*v), 2.5),
            last,
        ));
    }
    out
}

/// A stat tile: the label, the score, its change, the sparkline of earlier runs and a caption.
pub fn score_delta_tile<M>(props: impl IntoValue<ScoreDeltaTileProps, M>) -> Element {
    let source = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&source));
        let size = Signal::new((0.0_f32, 0.0_f32));
        div()
            .named("score-delta-tile")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .min_width(0.0)
            .child(
                text_bound(move || data.with(|p| p.label.clone()))
                    .named("score-delta-tile-label")
                    .text_size(12.0)
                    .line_clamp(1)
                    .text_color(move || c.get().fg_muted),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .align_items(Align::Start)
                    .gap(2.0)
                    .child(
                        text_bound(move || data.with(|p| p.format.score(p.value)))
                            .named("score-delta-tile-value")
                            .text_size(26.0)
                            .line_height(32.0)
                            .font_weight(500)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg),
                    )
                    .child(show(
                        move || data.with(|p| p.baseline.is_some()),
                        move || {
                            change_chip(c, move || data.with(ScoreDeltaTileProps::change), || true)
                                .named("score-delta-tile-change")
                        },
                    )),
            )
            .child(show(
                move || data.with(ScoreDeltaTileProps::drawable),
                move || {
                    div()
                        .named("score-delta-tile-sparkline")
                        .aria_hidden(true)
                        .position(Position::Relative)
                        .width(pct(100.0))
                        .height(28.0)
                        .on_measured(move |gui::Placed { bounds: b, .. }| {
                            let (w, h) = size.get_untracked();
                            if (w - b.width).abs() > 0.5 || (h - b.height).abs() > 0.5 {
                                size.set((b.width, b.height));
                            }
                        })
                        .child(
                            canvas(move || {
                                let t = c.get();
                                let (w, h) = size.get();
                                data.with(|p| {
                                    let dir = p.change().map_or(super::ScoreDirection::Same, |ch| ch.dir);
                                    let last = if dir == super::ScoreDirection::Same {
                                        t.fg_muted
                                    } else {
                                        direction_color(&t, dir, true)
                                    };
                                    sparkline(p, w, h, t.fg_subtle, t.fg_faint, last)
                                })
                            })
                            .position(Position::Absolute)
                            .left(0.0)
                            .top(0.0)
                            .size(pct(100.0))
                            .pass_through(),
                        )
                },
            ))
            .child(show(
                move || data.with(|p| !p.caption.is_empty()),
                move || {
                    text_bound(move || data.with(|p| p.caption.clone()))
                        .named("score-delta-tile-caption")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                },
            ))
            .into_element()
    })
    .into_element()
}

/// One metric of a comparison.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ScoreDeltaCompareRow {
    /// What it measures; also its key, so labels are unique.
    pub label: String,
    /// The second run's score.
    pub value: f64,
    /// The first run's score.
    pub baseline: f64,
    /// How the score and change read.
    pub format: ScoreFormat,
    /// The track's ends; by default shares share one range and a number runs from zero.
    pub domain: Option<(f64, f64)>,
}

impl ScoreDeltaCompareRow {
    /// `label`: `baseline` in the first run, `value` in the second.
    #[must_use]
    pub fn new(label: impl Into<String>, baseline: f64, value: f64) -> Self {
        Self {
            label: label.into(),
            value,
            baseline,
            ..Self::default()
        }
    }
    setters!(format: ScoreFormat, domain: Option<(f64, f64)>);
    format_setters!();
}

/// Two runs compared metric by metric.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ScoreDeltaCompareProps {
    /// The metrics.
    pub rows: Vec<ScoreDeltaCompareRow>,
    /// Names of the two runs: before, now.
    pub runs: (String, String),
}

impl ScoreDeltaCompareProps {
    setters!(rows: Vec<ScoreDeltaCompareRow>, runs: (String, String));

    /// The track's ends for row `r`.
    fn domain(&self, r: &ScoreDeltaCompareRow) -> (f64, f64) {
        if let Some((a, b)) = r.domain.filter(|(a, b)| b > a) {
            return (a, b);
        }
        let ends = |v: &ScoreDeltaCompareRow| [v.value, v.baseline].into_iter().filter(|x| x.is_finite());
        match r.format.kind {
            ScoreKind::Share => {
                let all = self
                    .rows
                    .iter()
                    .filter(|o| o.format.kind == ScoreKind::Share && o.domain.is_none())
                    .flat_map(ends);
                let (lo, hi) = all.fold((1.0_f64, 0.0_f64), |(a, b), v| (a.min(v), b.max(v)));
                ((lo - 0.1).max(0.0), (hi + 0.05).min(1.0).max(lo + 0.01))
            }
            ScoreKind::Number => {
                let top = ends(r).fold(0.0_f64, f64::max);
                (0.0, if top > 0.0 { top * 1.35 } else { 1.0 })
            }
        }
    }

    /// Where `v` sits on row `r`'s track, 0 to 100.
    fn at(&self, r: &ScoreDeltaCompareRow, v: f64) -> f32 {
        let (a, b) = self.domain(r);
        if !v.is_finite() {
            return 0.0;
        }
        px32(((v - a) / (b - a)).clamp(0.0, 1.0) * 100.0)
    }
}

/// Two runs compared: a legend of the runs, then a row per metric with its track, score and change.
pub fn score_delta_compare<M>(props: impl IntoValue<ScoreDeltaCompareProps, M>) -> Element {
    let source = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&source));
        let legend_dot = move |hollow: bool| {
            div()
                .size(8.0)
                .radius(4.0)
                .border(if hollow { 1.25 } else { 0.0 })
                .border_color(move || c.get().fg_muted)
                .background(move || (!hollow).then(|| c.get().fg))
        };
        div()
            .named("score-delta-compare")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(pct(100.0))
            .child(
                div()
                    .named("score-delta-compare-legend")
                    .display(Display::Flex)
                    .justify_content(Justify::End)
                    .align_items(Align::Center)
                    .gap(12.0)
                    .padding_bottom(8.0)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(5.0)
                            .child(legend_dot(true))
                            .child(text_bound(move || data.with(|p| p.runs.0.clone()))),
                    )
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(5.0)
                            .child(legend_dot(false))
                            .child(text_bound(move || data.with(|p| p.runs.1.clone()))),
                    ),
            )
            .child(
                div()
                    .role(Role::List)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(each(
                        move || data.with(|p| keys(p.rows.iter().map(|r| r.label.as_str()))),
                        Clone::clone,
                        move |row| compare_row(c, data, row),
                    )),
            )
            .into_element()
    })
    .into_element()
}

fn compare_row(
    c: crate::theme::ChatcnHandle,
    data: Computed<ScoreDeltaCompareProps>,
    row: gui::component::Row<(String, u32), (String, u32)>,
) -> Div {
    let key = row.key();
    let item =
        Computed::new(move || data.with(|p| by_key(&p.rows, &key, |r| r.label.as_str()).cloned().unwrap_or_default()));
    let at = move |now: bool| move || item.with(|r| data.with(|p| p.at(r, if now { r.value } else { r.baseline })));
    let dir = move || item.with(|r| Change::of(&r.format, r.value, r.baseline).dir);
    let glide = |d: Div, props: Properties| {
        if crate::motion::reduced() {
            d
        } else {
            d.transition(props)
                .duration_ms(crate::motion::PANEL * 1000.0)
                .ease(crate::motion::EASE_OUT)
        }
    };
    let last = move || data.with(|p| p.rows.len()).saturating_sub(1) == row.index();
    let (a, b) = (at(false), at(true));
    let (a2, b2) = (at(false), at(true));
    let gap = glide(
        div()
            .position(Position::Absolute)
            .top(pct(50.0))
            .margin_top(-1.0)
            .height(2.0)
            .left(move || pct(a().min(b())))
            .width(move || pct((a2() - b2()).abs()))
            .background(move || direction_color(&c.get(), dir(), true)),
        Properties::INSET | Properties::WIDTH,
    );
    let dot = move |now: bool| {
        let x = at(now);
        glide(
            div()
                .position(Position::Absolute)
                .top(pct(50.0))
                .margin_top(-5.0)
                .margin_left(-5.0)
                .size(10.0)
                .radius(5.0)
                .left(move || pct(x()))
                .border(if now { 0.0 } else { 1.25 })
                .border_color(move || c.get().fg_muted)
                .background(move || {
                    let t = c.get();
                    Some(if now {
                        match dir() {
                            super::ScoreDirection::Same => t.fg,
                            d => direction_color(&t, d, true),
                        }
                    } else {
                        t.card
                    })
                }),
            Properties::INSET,
        )
    };
    div()
        .named("score-delta-compare-row")
        .role(Role::ListItem)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(16.0)
        .height(41.0)
        .border_bottom(move || if last() { 0.0 } else { 1.0 })
        .border_color(move || c.get().border)
        .child(
            text_bound(move || item.with(|r| r.label.clone()))
                .width(150.0)
                .flex_shrink(0.0)
                .line_clamp(1)
                .text_size(13.0)
                .text_color(move || c.get().fg),
        )
        .child(
            div()
                .named("score-delta-compare-track")
                .aria_hidden(true)
                .position(Position::Relative)
                .flex_grow(1.0)
                .min_width(40.0)
                .height(12.0)
                .child(
                    div()
                        .position(Position::Absolute)
                        .top(pct(50.0))
                        .left(0.0)
                        .right(0.0)
                        .height(1.0)
                        .background(move || c.get().border),
                )
                .child(gap)
                .child(dot(false))
                .child(dot(true)),
        )
        .child(
            text_bound(move || item.with(|r| r.format.score(r.value)))
                .named("score-delta-compare-value")
                .text_size(13.0)
                .font_weight(500)
                .tabular_nums(true)
                .text_color(move || c.get().fg),
        )
        .child(
            change_chip(
                c,
                move || Some(item.with(|r| Change::of(&r.format, r.value, r.baseline))),
                || true,
            )
            .min_width(64.0)
            .justify_content(Justify::End),
        )
}
