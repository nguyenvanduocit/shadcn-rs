//! A finding with its supporting comparison, confidence and source query.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Element, Role, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::{AnnotationPoint, DataValueFormat, format_amount};
use crate::content::{CodeBlockProps, code_block};
use crate::generative_ui::{CardVariant, ChartDatum, ChartProps, ChartSeries, ChartType, chart};
use crate::theme::use_chatcn;

/// How conclusive the finding is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InsightConfidence {
    /// More evidence is needed.
    Low,
    /// Suggestive evidence.
    #[default]
    Medium,
    /// Strong evidence.
    High,
}

impl InsightConfidence {
    fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }
    fn bars(self) -> u8 {
        match self {
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
        }
    }
}

/// A supporting number.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct InsightNumber {
    /// Unique label.
    pub label: String,
    /// Formatted value, including any meaningful sign.
    pub value: String,
    /// Explain the value or its comparison period.
    pub note: Option<String>,
    /// Whether the change is favorable.
    pub good: Option<bool>,
}

impl InsightNumber {
    /// Provide a label and preformatted value.
    #[must_use]
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            note: None,
            good: None,
        }
    }
    setters!(note: Option<String>, good: Option<bool>);
}

/// The finding and its supporting evidence.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct InsightCardProps {
    /// Finding.
    pub title: String,
    /// Suggested interpretation or action.
    pub summary: String,
    /// Ordered time series.
    pub series: Vec<AnnotationPoint>,
    /// First index in the comparison period.
    pub change_at: Option<usize>,
    /// Format of the comparison levels.
    pub format: DataValueFormat,
    /// Supporting metrics.
    pub numbers: Vec<InsightNumber>,
    /// Confidence level.
    pub confidence: InsightConfidence,
    /// Evidence supporting this confidence.
    pub confidence_reason: String,
    /// Source query, if supplied.
    pub query: Option<String>,
    /// Query language.
    pub query_language: String,
    /// Query caption.
    pub query_meta: Option<String>,
    /// The finding is still arriving.
    pub streaming: bool,
    /// Waiting for the analysis.
    pub loading: bool,
    /// A failed analysis.
    pub error: Option<String>,
}

impl Default for InsightCardProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            summary: String::new(),
            series: Vec::new(),
            change_at: None,
            format: DataValueFormat::default(),
            numbers: Vec::new(),
            confidence: InsightConfidence::default(),
            confidence_reason: String::new(),
            query: None,
            query_language: "sql".into(),
            query_meta: None,
            streaming: false,
            loading: false,
            error: None,
        }
    }
}

impl InsightCardProps {
    setters!(
        title: String, summary: String, series: Vec<AnnotationPoint>, change_at: Option<usize>, format: DataValueFormat,
        numbers: Vec<InsightNumber>, confidence: InsightConfidence, confidence_reason: String, query: Option<String>,
        query_language: String, query_meta: Option<String>, streaming: bool, loading: bool, error: Option<String>,
    );
}

fn mean(points: &[AnnotationPoint]) -> Option<f64> {
    let mut mean = 0.0;
    let mut count = 0_usize;
    for point in points.iter().filter(|point| point.y.is_finite()) {
        count = count.saturating_add(1);
        mean += (point.y - mean) / super::parts::fl(count);
    }
    (count != 0).then_some(mean)
}

fn chart_props(p: &InsightCardProps) -> ChartProps {
    let boundary = p.change_at.unwrap_or_default().min(p.series.len());
    let (before, after) = p.series.split_at(boundary);
    let before_mean = mean(before);
    let after_mean = mean(after);
    let data = p
        .series
        .iter()
        .enumerate()
        .map(|(i, point)| {
            ChartDatum::new(
                point.x.clone(),
                if i < boundary {
                    vec![Some(point.y), None, before_mean, None]
                } else {
                    vec![None, Some(point.y), None, after_mean]
                },
            )
        })
        .collect();
    let levels = match (before_mean, after_mean) {
        (Some(before), Some(after)) => format!(
            "Baseline {} · After change {}",
            format_amount(before, &p.format, ""),
            format_amount(after, &p.format, "")
        ),
        _ => String::new(),
    };
    ChartProps::new(ChartType::Line, data)
        .height(112.0)
        .description(Some(levels))
        .variant(CardVariant::Plain)
        .series(
            ["Baseline", "After change", "Baseline average", "After change average"]
                .into_iter()
                .map(ChartSeries::new)
                .collect(),
        )
}

/// An insight card with a query disclosure and optional actions.
#[must_use]
pub struct InsightCard {
    props: gui::value::Value<InsightCardProps>,
    query: Bind<bool>,
    retry: Option<Callback<()>>,
    actions: Option<std::rc::Rc<dyn Fn() -> Element>>,
}

/// Show the evidence behind a finding.
pub fn insight_card<M>(props: impl IntoValue<InsightCardProps, M>) -> InsightCard {
    InsightCard {
        props: props.into_value(),
        query: Bind::default_value(false),
        retry: None,
        actions: None,
    }
}

impl InsightCard {
    /// Bind the query disclosure.
    pub fn query_open(mut self, model: impl Into<gui::Model<bool>>) -> Self {
        self.query = self.query.with_model(model);
        self
    }
    /// Set the query's initial visibility.
    pub fn default_query_open(mut self, value: bool) -> Self {
        self.query = self.query.with_default(value);
        self
    }
    /// Hear changes to query visibility.
    pub fn on_query_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.query = self.query.on_change(f);
        self
    }
    /// Request a retry after failure.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.retry = Some(Callback::new(move |()| f()));
        self
    }
    /// Add application actions below the evidence.
    pub fn actions<E: IntoElement>(mut self, build: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(std::rc::Rc::new(move || build().into_element()));
        self
    }
}

impl IntoElement for InsightCard {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let open = once::use_model(self.query.clone());
            let c = use_chatcn();
            let ready = move || data.with(|p| !p.loading && p.error.is_none());
            let retry = self.retry;
            let can_retry = retry.is_some();
            div()
                .named("insight-card")
                .role(Role::Article)
                .aria_label(move || Some(data.with(|p| p.title.clone())))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .padding(12.0)
                .background(move || c.get().card)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.md)
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            if p.streaming {
                                format!("{} ▍", p.title)
                            } else {
                                p.title.clone()
                            }
                        })
                    })
                    .font_weight(600),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            if let Some(error) = &p.error {
                                error.clone()
                            } else if p.loading {
                                "Analyzing data".into()
                            } else {
                                p.summary.clone()
                            }
                        })
                    })
                    .role(Role::Status),
                )
                .child(show(
                    move || can_retry && data.with(|p| p.error.is_some()),
                    move || {
                        let retry = retry.clone();
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .child(text("Retry"))
                            .on_click(move |_| {
                                if let Some(retry) = &retry {
                                    let _called = retry.call(());
                                }
                            })
                    },
                ))
                .child(show(ready, move || {
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .child(show(
                            move || data.with(|p| !p.series.is_empty()),
                            move || chart(move || data.with(chart_props)),
                        ))
                        .child(div().display(Display::Flex).gap(10.0).child(each(
                            move || data.with(|p| p.numbers.clone()),
                            |number| number.label.clone(),
                            move |number| {
                                div()
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .padding(6.0)
                                    .child(text_bound(move || number.with_item(|n| n.label.clone())))
                                    .child(
                                        text_bound(move || number.with_item(|n| n.value.clone()))
                                            .tabular_nums(true)
                                            .text_color(move || {
                                                number.with_item(|n| match n.good {
                                                    Some(true) => c.get().status.green.fg,
                                                    Some(false) => c.get().status.red.fg,
                                                    None => c.get().fg,
                                                })
                                            }),
                                    )
                                    .child(text_bound(move || {
                                        number.with_item(|n| n.note.clone().unwrap_or_default())
                                    }))
                            },
                        )))
                        .child(
                            text_bound(move || {
                                data.with(|p| {
                                    format!(
                                        "{} confidence · {} of 3 · {}",
                                        p.confidence.label(),
                                        p.confidence.bars(),
                                        p.confidence_reason
                                    )
                                })
                            })
                            .named("insight-card-confidence")
                            .text_color(move || {
                                if data.with(|p| p.confidence == InsightConfidence::Low) {
                                    c.get().status.amber.fg
                                } else {
                                    c.get().fg_muted
                                }
                            }),
                        )
                        .child(show(
                            move || data.with(|p| p.query.is_some()),
                            move || {
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("insight-card-query")
                                    .aria_expanded(move || Some(open.get().unwrap_or_default()))
                                    .child(text_bound(move || {
                                        if open.get().unwrap_or_default() {
                                            "Hide query".into()
                                        } else {
                                            "Show query".into()
                                        }
                                    }))
                                    .on_click(move |_| open.set(!open.get_untracked().unwrap_or_default()))
                            },
                        ))
                        .child(show(
                            move || open.get().unwrap_or_default() && data.with(|p| p.query.is_some()),
                            move || {
                                div().named("insight-card-source").child(code_block(
                                    CodeBlockProps::default()
                                        .code(move || data.with(|p| p.query.clone().unwrap_or_default()))
                                        .language(move || data.with(|p| p.query_language.clone()))
                                        .filename(move || data.with(|p| p.query_meta.clone())),
                                ))
                            },
                        ))
                }))
                .child(self.actions.map(|build| build()))
        })
        .into_element()
    }
}
