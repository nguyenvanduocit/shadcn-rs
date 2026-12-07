//! Stat card: a figure with a delta chip, a sparkline (or bars) and a target meter; a group splits cards with
//! hairlines instead of nesting them.
//!
//! The chip carries an arrow and a hidden Up or Down, so its meaning never rests on colour; the sparkline is hidden
//! from readers and replaced by one sentence with its first and last values; the target is a meter whose value
//! reads "74% of $2,500 October budget". Figures update in place; the sparkline fades in once on mount, and never
//! again when the values change.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Color, Computed, Div, Element, Figure, Role, div, figures, text_bound};

use crate::generative_ui::parts::{
    CardVariant, Curve, F, GoodDirection, NumberFormat, block, card_of, chart_color, delta_chip, fade_fill, fcount,
    format_delta, format_number, narrow, rbox, trace,
};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The figure: a number formatted with the card's format, or text as given.
#[derive(Clone, Debug, PartialEq)]
pub enum StatValue {
    /// A number.
    Number(f64),
    /// Text shown as is ("Healthy").
    Text(String),
}

impl From<f64> for StatValue {
    fn from(v: f64) -> Self {
        Self::Number(v)
    }
}

impl From<&str> for StatValue {
    fn from(v: &str) -> Self {
        Self::Text(v.to_owned())
    }
}

/// The change beside the figure: a signed value, a percent unless `format` says otherwise.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct StatDelta {
    /// The signed change (`-0.31` is down 31%).
    pub value: f64,
    /// How it is written; a signed percent by default.
    pub format: NumberFormat,
    /// What it compares with ("vs last week").
    pub label: Option<String>,
}

impl StatDelta {
    /// A change of `value`, as a percent.
    #[must_use]
    pub fn new(value: f64) -> Self {
        Self {
            value,
            format: NumberFormat::Percent,
            label: None,
        }
    }

    setters!(format: NumberFormat, label: Option<String>);

    /// The change as written, its sign in front: `+18.4%`, `-12`.
    #[must_use]
    pub fn words(&self, currency: &str) -> String {
        if self.format == NumberFormat::Percent {
            return format_delta(self.value);
        }
        let n = format_number(self.value.abs(), self.format, currency);
        if self.value > 0.0 {
            format!("+{n}")
        } else if self.value < 0.0 {
            format!("-{n}")
        } else {
            n
        }
    }
}

/// A goal or limit the figure moves toward.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct StatTarget {
    /// The goal.
    pub value: f64,
    /// Its name ("October budget").
    pub label: Option<String>,
}

impl StatTarget {
    /// A goal of `value`.
    #[must_use]
    pub fn new(value: f64) -> Self {
        Self { value, label: None }
    }

    setters!(label: Option<String>);
}

/// How the trend draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TrendStyle {
    /// A line fading to its baseline under a haloed end dot.
    #[default]
    Line,
    /// One rounded bar per period, the latest in full colour.
    Bars,
}

/// The card's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum StatCardSize {
    /// The figure at 24 px.
    #[default]
    Default,
    /// The figure at 32 px.
    Lg,
}

/// What a stat card shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct StatCardProps {
    /// What the figure is ("p95 latency").
    pub label: String,
    /// The figure; none while it streams.
    pub value: Option<StatValue>,
    /// How a number is written.
    pub format: NumberFormat,
    /// A unit after the figure ("ms").
    pub unit: Option<String>,
    /// The currency for money (`USD` when empty).
    pub currency: String,
    /// The change.
    pub delta: Option<StatDelta>,
    /// Which way is good: picks green or red for the change and past the target.
    pub good_direction: GoodDirection,
    /// The trend, oldest first.
    pub trend: Vec<f64>,
    /// How the trend draws.
    pub trend_style: TrendStyle,
    /// A goal or limit, as a meter. Needs a number.
    pub target: Option<StatTarget>,
    /// One quiet line.
    pub hint: Option<String>,
    /// The size.
    pub size: StatCardSize,
    /// A skeleton at the final size.
    pub loading: bool,
    /// Still arriving: the figure is a skeleton until it comes.
    pub streaming: bool,
    /// In a card, or plain.
    pub variant: CardVariant,
}

impl StatCardProps {
    /// A card for `label` showing `value`.
    #[must_use]
    pub fn new(label: impl Into<String>, value: impl Into<StatValue>) -> Self {
        Self {
            label: label.into(),
            value: Some(value.into()),
            ..Self::default()
        }
    }

    setters!(
        label: String,
        value: Option<StatValue>,
        format: NumberFormat,
        unit: Option<String>,
        currency: String,
        delta: Option<StatDelta>,
        good_direction: GoodDirection,
        trend: Vec<f64>,
        trend_style: TrendStyle,
        target: Option<StatTarget>,
        hint: Option<String>,
        size: StatCardSize,
        loading: bool,
        streaming: bool,
        variant: CardVariant,
    );

    /// The figure as shown: `$1,840`, `121`, `Healthy`; empty while it has none.
    #[must_use]
    pub fn figure(&self) -> String {
        match &self.value {
            Some(StatValue::Number(v)) => format_number(*v, self.format, &self.currency),
            Some(StatValue::Text(t)) => t.clone(),
            None => String::new(),
        }
    }

    fn number(&self) -> Option<f64> {
        match self.value {
            Some(StatValue::Number(v)) => Some(v),
            _ => None,
        }
    }

    /// The target meter's words: "74% of $2,500 October budget".
    #[must_use]
    pub fn target_words(&self) -> Option<String> {
        let t = self.target.as_ref()?;
        let v = self.number()?;
        let share = if t.value == 0.0 { 0.0 } else { v / t.value };
        let goal = format_number(t.value, self.format, &self.currency);
        let pct = format!(
            "{}%",
            crate::generative_ui::parts::grouped((share * 100.0).round(), 0, true)
        );
        Some(match &t.label {
            Some(l) => format!("{pct} of {goal} {l}"),
            None => format!("{pct} of {goal}"),
        })
    }

    /// The sentence that stands in for the trend: "Trend from 1.1M to 1.3M over 12 points".
    #[must_use]
    pub fn trend_words(&self) -> Option<String> {
        let first = self.trend.first()?;
        let last = self.trend.last()?;
        Some(format!(
            "Trend from {} to {} over {} points",
            format_number(*first, self.format, &self.currency),
            format_number(*last, self.format, &self.currency),
            self.trend.len()
        ))
    }
}

/// A stat card showing `props` (a value or a closure).
pub fn stat_card<M>(props: impl IntoValue<StatCardProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let plain = move || data.with(|p| p.variant == CardVariant::Plain);
        let lg = move || data.with(|p| p.size == StatCardSize::Lg);
        let loading = move || data.with(|p| p.loading);
        let has_value = move || data.with(|p| p.value.is_some());
        let has_trend = move || data.with(|p| p.trend.len() > 1);
        let has_delta = move || data.with(|p| p.delta.is_some());
        let has_target = move || data.with(|p| p.target.is_some() && p.number().is_some());
        let has_hint = move || data.with(|p| p.hint.is_some());
        let body = move || {
            let figure_row = div()
                .named("stat-card-row")
                .display(Display::Flex)
                .align_items(Align::End)
                .gap(12.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Baseline)
                        .gap(4.0)
                        .flex_shrink(0.0)
                        .child(dynamic_view(has_value, move |&v: &bool| {
                            if v {
                                text_bound(move || data.with(StatCardProps::figure))
                                    .named("stat-card-value")
                                    .text_size(move || if lg() { 32.0 } else { 24.0 })
                                    .line_height(LineHeight::Relative(1.15))
                                    .font_weight(600)
                                    .tabular_nums(true)
                                    .into_element()
                            } else {
                                block(c, Some(88.0), 24.0)
                                    .named("stat-card-value-skeleton")
                                    .into_element()
                            }
                        }))
                        .child(show(
                            move || data.with(|p| p.unit.is_some() && p.value.is_some()),
                            move || {
                                text_bound(move || data.with(|p| p.unit.clone().unwrap_or_default()))
                                    .named("stat-card-unit")
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg_muted)
                            },
                        )),
                )
                .child(show(has_trend, move || {
                    div()
                        .named("stat-card-trend")
                        .role(Role::Image)
                        .aria_label(move || data.with(StatCardProps::trend_words))
                        .flex_grow(1.0)
                        .display(Display::Flex)
                        .justify_content(Justify::End)
                        .animation(motion::fade_in(0.64))
                        .child(dynamic_view(
                            move || {
                                data.with(|p| {
                                    (
                                        p.trend.iter().map(|v| F(*v)).collect::<Vec<_>>(),
                                        p.trend_style,
                                        chart_color(c, 0).to_rgba8(),
                                    )
                                })
                            },
                            move |(vals, style, _): &(Vec<F>, TrendStyle, [u8; 4])| {
                                let values: Vec<f64> = vals.iter().map(|f| f.0).collect();
                                let color = gui::untrack(|| chart_color(c, 0));
                                let (w, h) = (92.0, 30.0);
                                let figs = match style {
                                    TrendStyle::Line => spark_line_figures(&values, w, h, color, true, Curve::Smooth),
                                    TrendStyle::Bars => spark_bar_figures(&values, w, h, color),
                                };
                                figures(figs).width(w).height(h).aria_hidden(true)
                            },
                        ))
                }));
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(
                    text_bound(move || data.with(|p| p.label.clone()))
                        .named("stat-card-label")
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(figure_row)
                .child(show(has_delta, move || {
                    div()
                        .named("stat-card-delta-row")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .child(delta_chip(c, "stat-card-delta", move || {
                            data.with(|p| {
                                p.delta.as_ref().map_or((0.0, String::new(), p.good_direction), |d| {
                                    (d.value, d.words(&p.currency), p.good_direction)
                                })
                            })
                        }))
                        .child(
                            text_bound(move || {
                                data.with(|p| p.delta.as_ref().and_then(|d| d.label.clone()).unwrap_or_default())
                            })
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle),
                        )
                }))
                .child(show(has_target, move || target_meter(c, data)))
                .child(show(has_hint, move || {
                    text_bound(move || data.with(|p| p.hint.clone().unwrap_or_default()))
                        .named("stat-card-hint")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                }))
        };
        card_of(c, "stat-card", plain, 16.0)
            // Still loading or streaming in (`aria-busy`).
            .aria_busy(move || data.with(|p| p.loading || p.streaming))
            .min_width(0.0)
            .flex_grow(1.0)
            .flex_basis(0.0)
            .child(dynamic_view(loading, move |&l: &bool| {
                if l {
                    skeleton(c, data).into_element()
                } else {
                    body().into_element()
                }
            }))
    })
    .into_element()
}

/// The skeleton at the final size: label, figure, chip, and the target track when there is one.
fn skeleton(c: ChatcnHandle, data: Computed<StatCardProps>) -> Div {
    div()
        .named("stat-card-loading")
        .aria_label(Some("Loading".to_owned()))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .child(block(c, Some(84.0), 12.0))
        .child(block(c, Some(112.0), 26.0))
        .child(block(c, Some(124.0), 18.0))
        .child(show(
            move || data.with(|p| p.target.is_some()),
            move || block(c, None, 6.0),
        ))
}

/// The target track: a meter, filled toward the goal; past it the fill turns green or red and the goal is a tick.
fn target_meter(c: ChatcnHandle, data: Computed<StatCardProps>) -> Div {
    let share = move || {
        data.with(|p| match (p.number(), p.target.as_ref()) {
            (Some(v), Some(t)) if t.value > 0.0 => narrow((v / t.value).max(0.0)),
            _ => 0.0,
        })
    };
    let over = move || share() > 1.0;
    let fill = move || {
        let t = c.get();
        if over() {
            match data.with(|p| p.good_direction) {
                GoodDirection::Up => t.status.green.fg,
                GoodDirection::Down => t.status.red.fg,
                GoodDirection::Neutral => t.fg_muted,
            }
        } else {
            chart_color(c, 0)
        }
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(
            div()
                .named("stat-card-target")
                .role(Role::Meter)
                .aria_label(move || data.with(|p| Some(format!("{} target", p.label))))
                .aria_value(move || data.with(|p| p.target_words().unwrap_or_default()))
                .position(Position::Relative)
                .height(6.0)
                .radius(999.0)
                .background(move || c.get().fill_hover)
                .child(
                    div()
                        .named("stat-card-target-fill")
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .radius(999.0)
                        .width(move || pct(share().min(1.0) * 100.0))
                        .background(fill)
                        .animation(motion::fade_in(0.64)),
                )
                .child(show(over, move || {
                    div()
                        .named("stat-card-target-tick")
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .top(-2.0)
                        .bottom(-2.0)
                        .width(2.0)
                        .radius(1.0)
                        .left(move || pct((1.0 / share().max(1.0)) * 100.0))
                        .background(move || c.get().fg)
                })),
        )
        .child(
            text_bound(move || data.with(|p| p.target_words().unwrap_or_default()))
                .named("stat-card-target-words")
                .aria_hidden(true)
                .text_size(12.0)
                .tabular_nums(true)
                .text_color(move || c.get().fg_muted),
        )
}

/// Stat cards side by side, split by hairlines in one card. Give it plain cards.
pub fn stat_card_group(cards: impl IntoIterator<Item = Element>) -> Div {
    let c = use_chatcn();
    let mut row = div()
        .named("stat-card-group")
        .role(Role::Group)
        .display(Display::Flex)
        .flex_wrap(true)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.xl)
        .background(move || c.get().card)
        .overflow(Overflow::Hidden)
        .text_color(move || c.get().fg);
    for (i, card) in cards.into_iter().enumerate() {
        row = row.child(
            div()
                .named("stat-card-cell")
                .flex_grow(1.0)
                .flex_basis(0.0)
                .min_width(160.0)
                .padding(16.0)
                .border_left(if i == 0 { 0.0 } else { 1.0 })
                .border_color(move || c.get().border)
                .child(card),
        );
    }
    row
}

/// A sparkline: `values` oldest first, drawn `width`×`height`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SparklineProps {
    /// The values, oldest first.
    pub values: Vec<f64>,
    /// Fill the area under the line, fading to the baseline.
    pub area: bool,
    /// The colour; the first chart colour when `None`.
    pub color: Option<Color>,
    /// Straight segments unless smooth.
    pub curve: Curve,
    /// Width in px.
    pub width: f32,
    /// Height in px.
    pub height: f32,
}

impl SparklineProps {
    /// A line through `values`, 92×30.
    #[must_use]
    pub fn new(values: Vec<f64>) -> Self {
        Self {
            values,
            area: false,
            color: None,
            curve: Curve::Linear,
            width: 92.0,
            height: 30.0,
        }
    }

    setters!(values: Vec<f64>, area: bool, color: Option<Color>, curve: Curve, width: f32, height: f32);
}

/// A sparkline for tables and lists, hidden from readers (say what it shows beside it).
#[must_use]
pub fn sparkline(props: &SparklineProps) -> Div {
    let c = use_chatcn();
    let color = props.color.unwrap_or_else(|| gui::untrack(|| chart_color(c, 0)));
    div().named("sparkline").aria_hidden(true).child(
        figures(spark_line_figures(
            &props.values,
            props.width,
            props.height,
            color,
            props.area,
            props.curve,
        ))
        .width(props.width)
        .height(props.height),
    )
}

/// Spark bars for tables and lists: one rounded bar per value, the latest in full colour.
#[must_use]
pub fn spark_bars(values: &[f64], color: Option<Color>, width: f32, height: f32) -> Div {
    let c = use_chatcn();
    let color = color.unwrap_or_else(|| gui::untrack(|| chart_color(c, 0)));
    div().named("spark-bars").aria_hidden(true).child(
        figures(spark_bar_figures(values, width, height, color))
            .width(width)
            .height(height),
    )
}

/// The points of `values` in a `w`×`h` box, the end dot's room kept free.
fn spark_points(values: &[f64], w: f32, h: f32) -> Vec<(f32, f32)> {
    let finite: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    let lo = finite.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = if hi > lo { hi - lo } else { 1.0 };
    let n = fcount(finite.len().saturating_sub(1).max(1));
    let pad = 5.0;
    finite
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = (w - pad) * fcount(i) / n;
            let y = pad + (1.0 - narrow((v - lo) / span)) * (h - 2.0 * pad);
            (x, y)
        })
        .collect()
}

/// The line, its fading area and the haloed end dot.
fn spark_line_figures(values: &[f64], w: f32, h: f32, color: Color, area: bool, curve: Curve) -> Vec<Figure> {
    let pts = spark_points(values, w, h);
    let mut out = Vec::new();
    if pts.len() < 2 {
        return out;
    }
    if area {
        let first_x = pts.first().map_or(0.0, |p| p.0);
        let last_x = pts.last().map_or(w, |p| p.0);
        let shape = trace(gui::Path::builder(), &pts, curve, true)
            .line_to(last_x, h)
            .line_to(first_x, h)
            .close()
            .build();
        out.push(Figure::new(shape, fade_fill(color, 0.28, 0.0, h)));
    }
    out.push(trace(gui::Path::builder(), &pts, curve, true).stroke(color, 1.5));
    if let Some(&(x, y)) = pts.last() {
        out.push(gui::Path::circle(x, y, 4.5).fill(color.opacity(0.25)));
        out.push(gui::Path::circle(x, y, 2.25).fill(color));
    }
    out
}

/// One rounded bar per value, the latest in full colour and the rest a tint.
fn spark_bar_figures(values: &[f64], w: f32, h: f32, color: Color) -> Vec<Figure> {
    let n = values.len();
    if n == 0 {
        return Vec::new();
    }
    let gap = 2.0;
    let bw = ((w - gap * (fcount(n) - 1.0)) / fcount(n)).max(1.0);
    let hi = values.iter().copied().filter(|v| v.is_finite()).fold(0.0_f64, f64::max);
    values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let share = if hi > 0.0 && v.is_finite() {
                narrow((v / hi).max(0.0))
            } else {
                0.0
            };
            let bh = (share * h).max(2.0);
            let x = fcount(i) * (bw + gap);
            let ink = if i.saturating_add(1) == n {
                color
            } else {
                color.opacity(0.45)
            };
            rbox(x, h - bh, bw, bh, (bw / 2.0).min(2.0)).fill(ink)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_and_trend_words_read_like_the_page() {
        let p = StatCardProps::new("Inference spend", 1850.0)
            .format(NumberFormat::Currency)
            .target(Some(StatTarget::new(2500.0).label(Some("October budget".to_owned()))))
            .trend(vec![1.0, 2.0]);
        assert_eq!(p.target_words().as_deref(), Some("74% of $2,500 October budget"));
        assert_eq!(p.figure(), "$1,850");
        assert_eq!(p.trend_words().as_deref(), Some("Trend from $1 to $2 over 2 points"));
        assert_eq!(StatDelta::new(-0.31).words(""), "-31%");
    }
}
