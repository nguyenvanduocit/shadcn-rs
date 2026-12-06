//! Experiment summary: one experiment at a glance. The heading and a line, each metric's average with its change
//! against the baseline (a description list), the cost, and the improved, held and regressed split as a bar with the
//! counts beside it in words, so the words carry it and the bar is hidden from assistive tech.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, Role, div, icon, text_bound};

use super::scores_parts::{Change, ScoreFormat, by_key, change_chip, keys, rise_glyph};
use crate::data::parts::{fl, px32};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One aggregate score of an experiment.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SummaryMetric {
    /// What it measures; also its key.
    pub label: String,
    /// The average now.
    pub value: f64,
    /// The baseline's average; `None` before there is one.
    pub baseline: Option<f64>,
    /// How it reads.
    pub format: ScoreFormat,
}

impl SummaryMetric {
    /// `label` at `value` against `baseline`.
    #[must_use]
    pub fn new(label: impl Into<String>, value: f64, baseline: Option<f64>) -> Self {
        Self {
            label: label.into(),
            value,
            baseline,
            format: ScoreFormat::default(),
        }
    }
    setters!(format: ScoreFormat);
}

/// An experiment summary's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ExperimentSummaryProps {
    /// The heading.
    pub name: String,
    /// One line under it.
    pub detail: String,
    /// The aggregate scores.
    pub metrics: Vec<SummaryMetric>,
    /// Cases that got better.
    pub improved: usize,
    /// Cases that held.
    pub unchanged: usize,
    /// Cases that got worse.
    pub regressed: usize,
    /// The run's cost, preformatted.
    pub cost: Option<String>,
    /// The cost's change, preformatted.
    pub cost_delta: Option<String>,
}

impl ExperimentSummaryProps {
    setters!(
        name: String,
        detail: String,
        metrics: Vec<SummaryMetric>,
        improved: usize,
        unchanged: usize,
        regressed: usize,
        cost: Option<String>,
        cost_delta: Option<String>
    );

    /// Every case.
    #[must_use]
    pub fn cases(&self) -> usize {
        self.improved
            .saturating_add(self.unchanged)
            .saturating_add(self.regressed)
    }

    /// A share of the cases, 0 to 100.
    fn share(&self, n: usize) -> f32 {
        let all = self.cases();
        if all == 0 { 0.0 } else { px32(fl(n) / fl(all) * 100.0) }
    }
}

/// A summary of one experiment (a value or a closure; every field may change while mounted).
pub fn experiment_summary<M>(props: impl IntoValue<ExperimentSummaryProps, M>) -> Element {
    let source = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&source));
        div()
            .named("experiment-summary")
            .role(Role::Region)
            .aria_label(move || Some(data.with(|p| p.name.clone())).filter(|n| !n.is_empty()))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(
                        text_bound(move || data.with(|p| p.name.clone()))
                            .named("experiment-summary-name")
                            .role(Role::Heading)
                            .text_size(14.0)
                            .font_weight(600)
                            .text_color(move || c.get().fg),
                    )
                    .child(show(
                        move || data.with(|p| !p.detail.is_empty()),
                        move || {
                            text_bound(move || data.with(|p| p.detail.clone()))
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted)
                        },
                    )),
            )
            .child(metrics(c, data))
            .child(split(c, data))
            .into_element()
    })
    .into_element()
}

/// One term and its value in the metrics list.
fn cell(c: ChatcnHandle, label: impl Fn() -> String + 'static, body: gui::Div) -> gui::Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .min_width(0.0)
        .child(
            text_bound(label)
                .role(Role::Term)
                .text_size(12.0)
                .line_clamp(1)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            body.role(Role::Definition)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0),
        )
}

fn metrics(c: ChatcnHandle, data: Computed<ExperimentSummaryProps>) -> gui::Div {
    let figure = move |read: Box<dyn Fn() -> String>| {
        text_bound(read)
            .text_size(18.0)
            .font_weight(600)
            .tabular_nums(true)
            .text_color(move || c.get().fg)
    };
    div()
        .named("experiment-summary-metrics")
        .role(Role::DescriptionList)
        .display(Display::Grid)
        .grid_columns(gui::style::Tracks::repeat(4, gui::Track::Fr(1.0)))
        .gap(16.0)
        .child(each(
            move || data.with(|p| keys(p.metrics.iter().map(|m| m.label.as_str()))),
            Clone::clone,
            move |row| {
                let key = row.key();
                let m = Computed::new(move || {
                    data.with(|p| {
                        by_key(&p.metrics, &key, |m| m.label.as_str())
                            .cloned()
                            .unwrap_or_default()
                    })
                });
                cell(
                    c,
                    move || m.with(|m| m.label.clone()),
                    div()
                        .named("experiment-summary-metric")
                        .child(figure(Box::new(move || m.with(|m| m.format.score(m.value)))))
                        .child(show(
                            move || m.with(|m| m.baseline.is_some()),
                            move || {
                                change_chip(
                                    c,
                                    move || m.with(|m| m.baseline.map(|b| Change::of(&m.format, m.value, b))),
                                    || true,
                                )
                            },
                        )),
                )
            },
        ))
        .child(show(
            move || data.with(|p| p.cost.is_some()),
            move || {
                cell(
                    c,
                    || "Cost".to_owned(),
                    div()
                        .named("experiment-summary-cost")
                        .child(figure(Box::new(move || {
                            data.with(|p| p.cost.clone().unwrap_or_default())
                        })))
                        .child(
                            text_bound(move || data.with(|p| p.cost_delta.clone().unwrap_or_default()))
                                .text_size(12.0)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                        ),
                )
            },
        ))
}

/// A count's mark: rising or not, and its colour.
type Glyph = (bool, fn(&crate::theme::ChatcnTokens) -> gui::Color);

fn split(c: ChatcnHandle, data: Computed<ExperimentSummaryProps>) -> gui::Div {
    let segment = move |w: Box<dyn Fn() -> f32>, color: fn(&crate::theme::ChatcnTokens) -> gui::Color| {
        div()
            .height(pct(100.0))
            .width(move || pct(w()))
            .radius(3.0)
            .background(move || color(&c.get()))
    };
    let count = move |n: fn(&ExperimentSummaryProps) -> usize, word: &'static str, glyph: Option<Glyph>| {
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(4.0)
            .icon_size(12.0)
            .when_some(glyph, |d, (up, tint)| {
                d.child(
                    div()
                        .aria_hidden(true)
                        .text_color(move || tint(&c.get()))
                        .child(icon(rise_glyph(up))),
                )
            })
            .child(
                text_bound(move || data.with(|p| n(p).to_string()))
                    .font_weight(600)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg),
            )
            .child(gui::text(word))
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            div()
                .named("experiment-summary-bar")
                .aria_hidden(true)
                .display(Display::Flex)
                .justify_content(Justify::Between)
                .gap(2.0)
                .height(5.0)
                .radius(3.0)
                .background(move || c.get().fill)
                .child(segment(Box::new(move || data.with(|p| p.share(p.improved))), |t| {
                    t.status.green.fg
                }))
                .child(segment(Box::new(move || data.with(|p| p.share(p.regressed))), |t| {
                    t.status.red.fg
                })),
        )
        .child(
            div()
                .named("experiment-summary-split")
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::Center)
                .gap(16.0)
                .text_size(12.0)
                .text_color(move || c.get().fg_muted)
                .child(count(|p| p.improved, "improved", Some((true, |t| t.status.green.fg))))
                .child(count(|p| p.unchanged, "held", None))
                .child(count(|p| p.regressed, "regressed", Some((false, |t| t.status.red.fg))))
                .child(text_bound(move || data.with(|p| format!("of {} cases", p.cases())))),
        )
}
