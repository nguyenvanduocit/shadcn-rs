//! Chart: bars (grouped, stacked, horizontal, negative), lines and areas (monotone or straight, with gaps), and
//! proportions (a pill bar or a gapped donut), quiet until pointed at. A headline number with a delta chip sits
//! above the plot; a real table carries the same data, hidden until the table toggle shows it.
//!
//! The plot is one Tab stop: the arrows move between categories and show their values in the tooltip, Home and End
//! go to the ends, Escape hides it. The plot is labelled with a summary of range and peaks. Series never rest on hue
//! alone: lines carry dashes and marker shapes, and every chart has a legend or direct labels and the table. Bars
//! rest at 62 % of their colour (92 % in dark) and take the full colour when pointed at. The plot fades in once on
//! mount and never replays; reduced motion keeps only that fade. Keyboard moves are instant.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Bounds, Callback, Color, Computed, Div, Element, Figure, Model, Role, Signal, Toggled, div, drawing, figures,
    icon, text_bound,
};

use crate::agents::parts::arc;
use crate::generative_ui::parts::{
    CardVariant, Curve, F, GoodDirection, NumberFormat, block, card_of, chart_color, delta_chip, fcount,
    format_compact, format_delta, format_number, narrow, quiet_text, rbox, title_text, trace,
};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a chart draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ChartType {
    /// Bars.
    #[default]
    Bar,
    /// Lines.
    Line,
    /// Areas fading to the baseline.
    Area,
    /// Shares of a whole: a pill bar or a donut.
    Proportion,
}

impl ChartType {
    /// The type a name gives (`"area"`), for specs.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "bar" => Some(Self::Bar),
            "line" => Some(Self::Line),
            "area" => Some(Self::Area),
            "proportion" | "pie" | "donut" => Some(Self::Proportion),
            _ => None,
        }
    }

    fn noun(self) -> &'static str {
        match self {
            Self::Bar => "Bar chart",
            Self::Line => "Line chart",
            Self::Area => "Area chart",
            Self::Proportion => "Proportions",
        }
    }
}

/// A series: the field it reads and its name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ChartSeries {
    /// The value field (`value`).
    pub key: String,
    /// Its name in the legend; the key when `None`.
    pub label: Option<String>,
}

impl ChartSeries {
    /// The series reading `key`.
    #[must_use]
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: None,
        }
    }

    setters!(label: Option<String>);

    /// Its name.
    #[must_use]
    pub fn name(&self) -> String {
        self.label.clone().unwrap_or_else(|| self.key.clone())
    }
}

/// One category: its label and one value per series (none is a gap).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChartDatum {
    /// The category (`Nov 1`).
    pub label: String,
    /// One value per series, in series order; `None` is a gap.
    pub values: Vec<Option<f64>>,
}

// Values come from data: a non-finite one reads as a gap (`ChartDatum::new`), so equality is total.
impl Eq for ChartDatum {}

impl ChartDatum {
    /// The category `label` with `values` (non-finite values read as gaps).
    #[must_use]
    pub fn new(label: impl Into<String>, values: Vec<Option<f64>>) -> Self {
        Self {
            label: label.into(),
            values: values.into_iter().map(|v| v.filter(|f| f.is_finite())).collect(),
        }
    }

    /// The category `label` with one value.
    #[must_use]
    pub fn one(label: impl Into<String>, value: f64) -> Self {
        Self::new(label, vec![Some(value)])
    }

    fn get(&self, s: usize) -> Option<f64> {
        self.values.get(s).copied().flatten()
    }
}

/// The one number above the plot.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChartHeadline {
    /// The number, formatted like the values.
    pub value: f64,
    /// A signed change, a fraction (percent) by default.
    pub delta: Option<f64>,
    /// How the change is written.
    pub delta_format: NumberFormat,
    /// What it compares with.
    pub label: Option<String>,
    /// Which way is good.
    pub good_direction: GoodDirection,
}

impl ChartHeadline {
    /// A headline of `value`.
    #[must_use]
    pub fn new(value: f64) -> Self {
        Self {
            value,
            delta: None,
            delta_format: NumberFormat::Percent,
            label: None,
            good_direction: GoodDirection::Up,
        }
    }

    setters!(delta: Option<f64>, delta_format: NumberFormat, label: Option<String>, good_direction: GoodDirection);
}

/// Bars standing or lying.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ChartLayout {
    /// Columns.
    #[default]
    Vertical,
    /// Rows, the value at each tip: for long names and rankings.
    Horizontal,
}

/// How a proportion draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ProportionStyle {
    /// A pill bar with labelled rows.
    #[default]
    Bar,
    /// Gapped arcs with the total in the centre.
    Donut,
}

/// When columns carry their value at the cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ValueLabels {
    /// When they all fit.
    #[default]
    Auto,
    /// Always.
    All,
    /// Never.
    None,
}

/// The plot, or its table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ChartView {
    /// The plot.
    #[default]
    Chart,
    /// The table.
    Table,
}

/// What a chart shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChartProps {
    /// What it draws.
    pub chart_type: ChartType,
    /// The caption.
    pub title: Option<String>,
    /// A line under the caption.
    pub description: Option<String>,
    /// A line under the plot ("Source: gateway usage logs").
    pub footer: Option<String>,
    /// The categories.
    pub data: Vec<ChartDatum>,
    /// The series, up to six; one `value` series when empty.
    pub series: Vec<ChartSeries>,
    /// The big number above the plot.
    pub headline: Option<ChartHeadline>,
    /// Bars standing or lying.
    pub layout: ChartLayout,
    /// Stack bar series.
    pub stacked: bool,
    /// How lines and areas bend.
    pub curve: Curve,
    /// How a proportion draws.
    pub proportion_style: ProportionStyle,
    /// The plot's height in px.
    pub height: f32,
    /// How values are written.
    pub format: NumberFormat,
    /// A unit after values (`M`, `s`).
    pub unit: Option<String>,
    /// The currency for money.
    pub currency: String,
    /// A fixed value range, for streaming.
    pub domain: Option<(f64, f64)>,
    /// Slots reserved while points stream.
    pub expected_count: Option<usize>,
    /// When columns carry their value.
    pub value_labels: ValueLabels,
    /// A category kept at full colour.
    pub highlight: Option<String>,
    /// What a reader hears for the plot; generated when `None`.
    pub summary: Option<String>,
    /// Skeletons in the shape of the type.
    pub loading: bool,
    /// Points still arriving.
    pub streaming: bool,
    /// What went wrong; the table offers the data that came.
    pub error: Option<String>,
    /// What no data says.
    pub empty: Option<String>,
    /// In a card, or plain.
    pub variant: CardVariant,
}

impl Default for ChartProps {
    fn default() -> Self {
        Self {
            chart_type: ChartType::Bar,
            title: None,
            description: None,
            footer: None,
            data: Vec::new(),
            series: Vec::new(),
            headline: None,
            layout: ChartLayout::Vertical,
            stacked: false,
            curve: Curve::Smooth,
            proportion_style: ProportionStyle::Bar,
            height: 200.0,
            format: NumberFormat::Number,
            unit: None,
            currency: String::new(),
            domain: None,
            expected_count: None,
            value_labels: ValueLabels::Auto,
            highlight: None,
            summary: None,
            loading: false,
            streaming: false,
            error: None,
            empty: None,
            variant: CardVariant::Card,
        }
    }
}

impl ChartProps {
    /// A `chart_type` chart of `data`.
    #[must_use]
    pub fn new(chart_type: ChartType, data: Vec<ChartDatum>) -> Self {
        Self {
            chart_type,
            data,
            ..Self::default()
        }
    }

    setters!(
        chart_type: ChartType,
        title: Option<String>,
        description: Option<String>,
        footer: Option<String>,
        data: Vec<ChartDatum>,
        series: Vec<ChartSeries>,
        headline: Option<ChartHeadline>,
        layout: ChartLayout,
        stacked: bool,
        curve: Curve,
        proportion_style: ProportionStyle,
        height: f32,
        format: NumberFormat,
        unit: Option<String>,
        currency: String,
        domain: Option<(f64, f64)>,
        expected_count: Option<usize>,
        value_labels: ValueLabels,
        highlight: Option<String>,
        summary: Option<String>,
        loading: bool,
        streaming: bool,
        error: Option<String>,
        empty: Option<String>,
        variant: CardVariant,
    );

    /// The series drawn: as given (six at most), or one `value` series.
    #[must_use]
    pub fn shown_series(&self) -> Vec<ChartSeries> {
        if self.series.is_empty() {
            vec![ChartSeries::new("value")]
        } else {
            self.series.iter().take(6).cloned().collect()
        }
    }

    /// `v` as the chart writes it, with its unit: `53.5 M`, `$412`, `71%`.
    #[must_use]
    pub fn value_words(&self, v: f64) -> String {
        let n = format_number(v, self.format, &self.currency);
        match &self.unit {
            Some(u) if u.chars().next().is_some_and(char::is_alphanumeric) => format!("{n} {u}"),
            Some(u) => format!("{n}{u}"),
            None => n,
        }
    }

    /// A tick: compact from a thousand up.
    fn tick_words(&self, v: f64) -> String {
        if v.abs() >= 1_000.0 && self.format != NumberFormat::Currency {
            let n = format_compact(v);
            return match &self.unit {
                Some(u) => format!("{n} {u}"),
                None => n,
            };
        }
        if self.format == NumberFormat::Percent {
            return format!("{}%", crate::generative_ui::parts::grouped(v * 100.0, 0, true));
        }
        self.value_words(v)
    }

    /// The slots the plot keeps: one per category, or `expected_count` while points stream.
    fn slots(&self) -> usize {
        self.data.len().max(self.expected_count.unwrap_or(0))
    }

    /// The value range drawn and its ticks.
    fn scale(&self) -> (f64, f64, Vec<f64>) {
        let s = self.shown_series().len();
        let stacked = self.stacked && self.chart_type == ChartType::Bar;
        let (mut lo, mut hi) = (0.0_f64, 0.0_f64);
        for d in &self.data {
            if stacked {
                let up: f64 = (0..s).filter_map(|i| d.get(i)).filter(|v| *v > 0.0).sum();
                let down: f64 = (0..s).filter_map(|i| d.get(i)).filter(|v| *v < 0.0).sum();
                hi = hi.max(up);
                lo = lo.min(down);
            } else {
                for v in (0..s).filter_map(|i| d.get(i)) {
                    hi = hi.max(v);
                    lo = lo.min(v);
                }
            }
        }
        if let Some((a, b)) = self.domain.filter(|(a, b)| b > a) {
            let step = nice_step((b - a) / 4.0);
            let first = (a / step).ceil() * step;
            let ticks = (0..=16)
                .map(|k| first + f64::from(k) * step)
                .take_while(|t| *t <= b + step * 1e-9)
                .collect();
            return (a, b, ticks);
        }
        if hi <= lo {
            hi = lo + 1.0;
        }
        let step = nice_step((hi - lo) / 4.0);
        let lo = (lo / step).floor() * step;
        let hi = (hi / step).ceil() * step;
        let ticks = (0..=16)
            .map(|k| lo + f64::from(k) * step)
            .take_while(|t| *t <= hi + step * 1e-9)
            .collect();
        (lo, hi, ticks)
    }

    /// What the plot is, in one sentence: type, count, range and peak.
    #[must_use]
    pub fn summary_words(&self) -> String {
        if let Some(s) = &self.summary {
            return s.clone();
        }
        let name = self.title.clone().unwrap_or_else(|| self.chart_type.noun().to_owned());
        let series = self.shown_series();
        let mut out = format!("{name}: {} of {} categories", self.chart_type.noun(), self.data.len());
        if series.len() > 1 {
            let names: Vec<String> = series.iter().map(ChartSeries::name).collect();
            out.push_str(&format!(", series {}", names.join(", ")));
        }
        let pts: Vec<(&str, f64)> = self
            .data
            .iter()
            .filter_map(|d| d.get(0).map(|v| (d.label.as_str(), v)))
            .collect();
        let low = pts.iter().min_by(|a, b| a.1.total_cmp(&b.1));
        let high = pts.iter().max_by(|a, b| a.1.total_cmp(&b.1));
        if let (Some(l), Some(h)) = (low, high) {
            out.push_str(&format!(
                ". Range {} ({}) to {} ({})",
                self.value_words(l.1),
                l.0,
                self.value_words(h.1),
                h.0
            ));
        }
        out.push('.');
        out
    }

    /// The highlighted category's slot.
    fn highlight_at(&self) -> Option<usize> {
        let h = self.highlight.as_ref()?;
        self.data.iter().position(|d| &d.label == h)
    }

    /// Each category's share of the total, for proportions (from the first series, negatives as zero).
    fn shares(&self) -> Vec<f64> {
        let total: f64 = self.data.iter().filter_map(|d| d.get(0)).map(|v| v.max(0.0)).sum();
        self.data
            .iter()
            .map(|d| {
                if total > 0.0 {
                    d.get(0).unwrap_or(0.0).max(0.0) / total
                } else {
                    0.0
                }
            })
            .collect()
    }

    /// The tooltip's words for slot `at`: its label, then each series' value.
    fn slot_words(&self, at: usize) -> Option<(String, Vec<(String, String)>)> {
        let d = self.data.get(at)?;
        let rows = self
            .shown_series()
            .iter()
            .enumerate()
            .map(|(i, s)| {
                (
                    s.name(),
                    d.get(i).map_or_else(|| "No data".to_owned(), |v| self.value_words(v)),
                )
            })
            .collect();
        Some((d.label.clone(), rows))
    }
}

/// A step of 1, 2, 2.5 or 5 times a power of ten at least `raw`.
fn nice_step(raw: f64) -> f64 {
    if !(raw.is_finite() && raw > 0.0) {
        return 1.0;
    }
    let p = 10_f64.powf(raw.log10().floor());
    let f = raw / p;
    let m = if f <= 1.0 {
        1.0
    } else if f <= 2.0 {
        2.0
    } else if f <= 2.5 {
        2.5
    } else if f <= 5.0 {
        5.0
    } else {
        10.0
    };
    m * p
}

/// A chart being built: the table toggle is the caller's (`view`) or its own (`default_view`).
#[must_use]
pub struct Chart {
    props: Value<ChartProps>,
    view: Bind<ChartView>,
}

/// A chart showing `props` (a value, or a closure).
pub fn chart<M>(props: impl IntoValue<ChartProps, M>) -> Chart {
    Chart {
        props: props.into_value(),
        view: Bind::default(),
    }
}

impl Chart {
    /// Whether the table shows is the caller's, both ways.
    pub fn view(mut self, view: impl Into<Model<ChartView>>) -> Self {
        self.view = self.view.with_model(view);
        self
    }

    /// The view to start in, kept by the chart.
    pub fn default_view(mut self, view: ChartView) -> Self {
        self.view = self.view.with_default(view);
        self
    }

    /// Hears each change of view.
    pub fn on_view_change(mut self, f: impl Into<Callback<ChartView>>) -> Self {
        self.view = self.view.on_change(f);
        self
    }
}

/// What the body shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Body {
    Loading(ChartType, ProportionStyle),
    Failed,
    Empty,
    Table,
    Plot(ChartType, ChartLayout, ProportionStyle),
}

impl IntoElement for Chart {
    fn into_element(self) -> Element {
        let Self { props, view } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let view = once::use_model(view);
            let table_on = move || view.get().unwrap_or_default() == ChartView::Table;
            let active: Signal<Option<usize>> = Signal::new(None);
            // A slot pointed at drops when the data no longer has it.
            let _prune = gui::watch(
                move || data.with(|p| p.data.len()),
                move |n: &usize, _| {
                    if active.get_untracked().is_some_and(|a| a >= *n) {
                        active.set(None);
                    }
                },
            );
            let plain = move || data.with(|p| p.variant == CardVariant::Plain);
            let body = move || {
                data.with(|p| {
                    if p.loading {
                        Body::Loading(p.chart_type, p.proportion_style)
                    } else if p.error.is_some() {
                        Body::Failed
                    } else if p.data.is_empty() && p.expected_count.unwrap_or(0) == 0 {
                        Body::Empty
                    } else if table_on() {
                        Body::Table
                    } else {
                        Body::Plot(p.chart_type, p.layout, p.proportion_style)
                    }
                })
            };
            let toggle = div()
                .named("chart-table-toggle")
                .role(Role::Button)
                .aria_label(Some("Show table".to_owned()))
                .aria_pressed(move || Some(if table_on() { Toggled::True } else { Toggled::False }))
                .focusable()
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .size(24.0)
                .flex_shrink(0.0)
                .radius(move || c.get().radius.sm)
                .cursor(Cursor::Pointer)
                .background(move || table_on().then(|| c.get().fill_active))
                .text_color(move || if table_on() { c.get().fg } else { c.get().fg_subtle })
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .child(icon(gui::Icon::Table).size(14.0).aria_hidden(true))
                .on_click(move |_| {
                    let next = if table_on() { ChartView::Chart } else { ChartView::Table };
                    view.set(next);
                })
                .on_key_down(move |ev| {
                    if ev.is(gui::NamedKey::Enter) || ev.is(gui::NamedKey::Space) {
                        let next = if gui::untrack(table_on) {
                            ChartView::Chart
                        } else {
                            ChartView::Table
                        };
                        view.set(next);
                        true
                    } else {
                        false
                    }
                });
            let header = div()
                .named("chart-header")
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(8.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(show(
                            move || data.with(|p| p.title.is_some()),
                            move || {
                                title_text(c, "chart-title", move || {
                                    data.with(|p| p.title.clone().unwrap_or_default())
                                })
                            },
                        ))
                        .child(show(
                            move || data.with(|p| p.description.is_some()),
                            move || {
                                quiet_text(c, "chart-description", move || {
                                    data.with(|p| p.description.clone().unwrap_or_default())
                                })
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| !p.loading && !p.data.is_empty()),
                    move || toggle.clone(),
                ));
            let headline = show(
                move || data.with(|p| p.headline.is_some()),
                move || headline_row(c, data, move || data.with(|p| p.loading)),
            );
            let content = div()
                .named("chart-body")
                .child(dynamic_view(body, move |b: &Body| match *b {
                    Body::Loading(t, s) => loading(c, data, t, s).into_element(),
                    Body::Failed => failed(c, data).into_element(),
                    Body::Empty => text_bound(move || {
                        data.with(|p| p.empty.clone().unwrap_or_else(|| "No data to show yet".to_owned()))
                    })
                    .named("chart-empty")
                    .padding_y(32.0)
                    .text_align(TextAlign::Center)
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
                    .into_element(),
                    Body::Table => data_table(c, data, true).into_element(),
                    Body::Plot(t, layout, style) => div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(12.0)
                        .child(match t {
                            ChartType::Proportion => match style {
                                ProportionStyle::Bar => proportion_bar_view(c, data, active).into_element(),
                                ProportionStyle::Donut => donut_view(c, data, active).into_element(),
                            },
                            ChartType::Bar if layout == ChartLayout::Horizontal => {
                                horizontal_bars(c, data, active).into_element()
                            }
                            _ => plot(c, data, active).into_element(),
                        })
                        .child(legend(c, data, t))
                        // The table is always there for readers, hidden from sight.
                        .child(data_table(c, data, false))
                        .into_element(),
                }));
            card_of(c, "chart", plain, 16.0)
                .role(Role::Figure)
                .aria_label(move || data.with(|p| p.title.clone()))
                // Still loading or streaming in (`aria-busy`).
                .aria_busy(move || data.with(|p| p.loading || p.streaming))
                .gap(12.0)
                .min_width(0.0)
                .child(header)
                .child(headline)
                .child(content)
                .child(show(
                    move || data.with(|p| p.footer.is_some()),
                    move || {
                        text_bound(move || data.with(|p| p.footer.clone().unwrap_or_default()))
                            .named("chart-footer")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                ))
        })
        .into_element()
    }
}

/// The headline: the big number, its unit, the delta chip and what it compares with.
fn headline_row(c: ChatcnHandle, data: Computed<ChartProps>, loading: impl Fn() -> bool + Copy + 'static) -> Div {
    div()
        .named("chart-headline")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .child(dynamic_view(loading, move |&l: &bool| {
            if l {
                return block(c, Some(140.0), 30.0).into_element();
            }
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            p.headline
                                .as_ref()
                                .map(|h| format_number(h.value, p.format, &p.currency))
                                .unwrap_or_default()
                        })
                    })
                    .named("chart-headline-value")
                    .text_size(30.0)
                    .font_weight(600)
                    .tabular_nums(true),
                )
                .child(show(
                    move || data.with(|p| p.unit.is_some()),
                    move || {
                        text_bound(move || data.with(|p| p.unit.clone().unwrap_or_default()))
                            .text_size(14.0)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(show(
                    move || data.with(|p| p.headline.as_ref().is_some_and(|h| h.delta.is_some())),
                    move || {
                        delta_chip(c, "chart-headline-delta", move || {
                            data.with(|p| {
                                let h = p.headline.clone().unwrap_or_else(|| ChartHeadline::new(0.0));
                                let d = h.delta.unwrap_or(0.0);
                                let words = if h.delta_format == NumberFormat::Percent {
                                    format_delta(d)
                                } else {
                                    let n = format_number(d.abs(), h.delta_format, &p.currency);
                                    if d < 0.0 { format!("-{n}") } else { format!("+{n}") }
                                };
                                (d, words, h.good_direction)
                            })
                        })
                    },
                ))
                .child(
                    text_bound(move || {
                        data.with(|p| p.headline.as_ref().and_then(|h| h.label.clone()).unwrap_or_default())
                    })
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
                )
                .into_element()
        }))
}

/// The plot's tint for slot `at` of series `s`: full when pointed at or highlighted (or nothing is), the resting
/// tint otherwise.
fn tint(c: ChatcnHandle, s: usize, at: usize, active: Option<usize>, highlight: Option<usize>) -> Color {
    let base = chart_color(c, s);
    let rest = if c.get().dark { 0.92 } else { 0.62 };
    let focus = active.or(highlight);
    match focus {
        Some(f) if f == at => base,
        Some(_) => base.opacity(rest * 0.55),
        None => base.opacity(rest),
    }
}

/// The geometry a plot draws: computed from the props, the slot pointed at and the palette, laid into the drawn
/// box when painted.
#[derive(Clone, Debug, PartialEq)]
struct PlotPicture {
    kind: ChartType,
    stacked: bool,
    curve: Curve,
    slots: usize,
    lo: f64,
    hi: f64,
    ticks: Vec<f64>,
    /// Per category, per series.
    values: Vec<Vec<Option<f64>>>,
    /// Per category, per series: the fill.
    fills: Vec<Vec<Color>>,
    /// Per series: the line colour.
    lines: Vec<Color>,
    grid: Color,
    axis: Color,
    active: Option<usize>,
}

impl PlotPicture {
    fn y(&self, v: f64, h: f32) -> f32 {
        let span = if self.hi > self.lo { self.hi - self.lo } else { 1.0 };
        narrow((self.hi - v) / span) * h
    }

    fn path(origin: (f32, f32), path: gui::PathBuilder, style: gui::PathStyle) -> gui::scene::Item {
        gui::scene::Item::Path {
            origin,
            path: path.build(),
            style,
        }
    }
}

impl gui::chunk::Picture for PlotPicture {
    fn draw(&self, area: Bounds, _scale: f32, _key: u64, out: &mut Vec<gui::scene::Item>) {
        let (w, h) = (area.width, area.height);
        let o = (area.x, area.y);
        let n = self.slots.max(1);
        let sw = w / fcount(n);
        let solid = |c: Color| gui::PathStyle::fill(gui::scene::Gradient::Solid(c));
        let line = |c: Color, width: f32, dash: Option<Vec<f32>>| {
            let mut s = gui::Stroke::round(width);
            s.dash = dash.map(|a| gui::Dash::default().array(a));
            gui::PathStyle::stroke(gui::scene::Gradient::Solid(c), s)
        };
        for t in &self.ticks {
            let y = self.y(*t, h);
            let dash = (t.abs() > f64::EPSILON).then(|| vec![2.0, 3.0]);
            let color = if dash.is_some() { self.grid } else { self.axis };
            out.push(Self::path(
                o,
                gui::Path::builder().move_to(0.0, y).line_to(w, y),
                line(color, 1.0, dash),
            ));
        }
        let base = self.y(0.0_f64.clamp(self.lo, self.hi), h);
        if let (Some(a), true) = (self.active, matches!(self.kind, ChartType::Line | ChartType::Area)) {
            let x = (fcount(a) + 0.5) * sw;
            out.push(Self::path(
                o,
                gui::Path::builder().move_to(x, 0.0).line_to(x, h),
                line(self.axis, 1.0, None),
            ));
        }
        match self.kind {
            ChartType::Bar => {
                let s = self.lines.len().max(1);
                let group = (sw * 0.62).min(if self.stacked { 40.0 } else { 28.0 * fcount(s) });
                let bw = if self.stacked {
                    group
                } else {
                    ((group - 2.0 * fcount(s.saturating_sub(1))) / fcount(s)).max(1.0)
                };
                let r = (bw / 2.0).min(4.0);
                for (i, row) in self.values.iter().enumerate() {
                    let x0 = fcount(i) * sw + (sw - group) / 2.0;
                    let (mut up, mut down) = (0.0_f64, 0.0_f64);
                    for (j, v) in row.iter().enumerate() {
                        let Some(v) = *v else { continue };
                        let fill = self.fills.get(i).and_then(|f| f.get(j)).copied().unwrap_or(self.axis);
                        let (x, from, to) = if self.stacked {
                            let (a, b) = if v >= 0.0 {
                                let a = up;
                                up += v;
                                (a, up)
                            } else {
                                let a = down;
                                down += v;
                                (a, down)
                            };
                            (x0, a, b)
                        } else {
                            (x0 + fcount(j) * (bw + 2.0), 0.0, v)
                        };
                        let (ya, yb) = (self.y(from, h), self.y(to, h));
                        let (top, mut bh) = (ya.min(yb), (ya - yb).abs());
                        let mut top = top;
                        if self.stacked && bh > 3.0 {
                            top += 1.0;
                            bh -= 2.0;
                        }
                        out.push(Self::path(o, rbox(x, top, bw, bh.max(1.0), r), solid(fill)));
                    }
                }
            }
            ChartType::Line | ChartType::Area => {
                for (j, color) in self.lines.iter().enumerate() {
                    let pts: Vec<Option<(f32, f32)>> = self
                        .values
                        .iter()
                        .enumerate()
                        .map(|(i, row)| {
                            row.get(j)
                                .copied()
                                .flatten()
                                .map(|v| ((fcount(i) + 0.5) * sw, self.y(v, h)))
                        })
                        .collect();
                    for run in pts.split(Option::is_none) {
                        let run: Vec<(f32, f32)> = run.iter().flatten().copied().collect();
                        if run.is_empty() {
                            continue;
                        }
                        if self.kind == ChartType::Area && run.len() > 1 {
                            let (fx, lx) = (run.first().map_or(0.0, |p| p.0), run.last().map_or(0.0, |p| p.0));
                            let shape = trace(gui::Path::builder(), &run, self.curve, true)
                                .line_to(lx, base)
                                .line_to(fx, base)
                                .close();
                            out.push(Self::path(
                                o,
                                shape,
                                crate::generative_ui::parts::fade_fill(*color, 0.32, 0.0, base.max(1.0)),
                            ));
                        }
                        if run.len() == 1 {
                            if let Some(&(x, y)) = run.first() {
                                out.push(Self::path(o, gui::Path::circle(x, y, 2.0), solid(*color)));
                            }
                        } else {
                            let dash = match j % 6 {
                                2 | 5 => Some(vec![6.0, 4.0]),
                                3 => Some(vec![0.5, 3.5]),
                                _ => None,
                            };
                            out.push(Self::path(
                                o,
                                trace(gui::Path::builder(), &run, self.curve, true),
                                line(*color, 1.75, dash),
                            ));
                        }
                    }
                    if let Some(Some((x, y))) = self.active.and_then(|a| pts.get(a)).copied() {
                        out.push(Self::path(o, marker(j, x, y, 4.0), solid(*color)));
                    }
                }
            }
            ChartType::Proportion => {}
        }
    }
}

/// A line's marker: circle, square, diamond, triangle by series.
fn marker(series: usize, x: f32, y: f32, r: f32) -> gui::PathBuilder {
    match series % 4 {
        1 => rbox(x - r * 0.85, y - r * 0.85, r * 1.7, r * 1.7, 1.0),
        2 => gui::Path::builder()
            .move_to(x, y - r)
            .line_to(x + r, y)
            .line_to(x, y + r)
            .line_to(x - r, y)
            .close(),
        3 => gui::Path::builder()
            .move_to(x, y - r)
            .line_to(x + r, y + r * 0.8)
            .line_to(x - r, y + r * 0.8)
            .close(),
        _ => gui::Path::circle(x, y, r),
    }
}

/// The slot under a pointer at window x `px` over `b`, out of `n`.
fn slot_at(px: f32, b: Bounds, n: usize) -> Option<usize> {
    if n == 0 || b.width <= 0.0 {
        return None;
    }
    let share = ((px - b.x) / b.width).clamp(0.0, 0.9999);
    usize::try_from(crate::generative_ui::parts::whole(f64::from(
        (share * fcount(n)).floor(),
    )))
    .ok()
}

/// The arrows, Home, End and Escape on a plot of `n()` slots.
fn plot_keys(active: Signal<Option<usize>>, n: impl Fn() -> usize + 'static) -> impl Fn(&gui::KeyEvent) -> bool {
    move |ev| {
        let n = gui::untrack(&n);
        if n == 0 {
            return false;
        }
        let last = n.saturating_sub(1);
        let now = active.get_untracked();
        let next = if ev.is(gui::NamedKey::ArrowRight) || ev.is(gui::NamedKey::ArrowDown) {
            Some(now.map_or(0, |a| a.saturating_add(1).min(last)))
        } else if ev.is(gui::NamedKey::ArrowLeft) || ev.is(gui::NamedKey::ArrowUp) {
            Some(now.map_or(last, |a| a.saturating_sub(1)))
        } else if ev.is(gui::NamedKey::Home) {
            Some(0)
        } else if ev.is(gui::NamedKey::End) {
            Some(last)
        } else if ev.is(gui::NamedKey::Escape) {
            if now.is_none() {
                return false;
            }
            active.set(None);
            return true;
        } else {
            return false;
        };
        active.set(next);
        true
    }
}

/// Columns, lines or areas: the y ticks, the drawn plot, the category labels and the tooltip.
fn plot(c: ChatcnHandle, data: Computed<ChartProps>, active: Signal<Option<usize>>) -> Div {
    let gutter = 44.0;
    let height = move || data.with(|p| p.height.max(48.0));
    let n = move || data.with(ChartProps::slots);
    let picture = move || {
        let p = data.get();
        let (lo, hi, ticks) = p.scale();
        let t = c.get();
        let series = p.shown_series().len();
        let hl = p.highlight_at();
        let a = active.get();
        gui::chunk::Drawing::new(PlotPicture {
            kind: p.chart_type,
            stacked: p.stacked,
            curve: p.curve,
            slots: p.slots(),
            lo,
            hi,
            ticks,
            values: p.data.iter().map(|d| (0..series).map(|s| d.get(s)).collect()).collect(),
            fills: (0..p.data.len())
                .map(|i| (0..series).map(|s| tint(c, s, i, a, hl)).collect())
                .collect(),
            lines: (0..series).map(|s| chart_color(c, s)).collect(),
            grid: t.border,
            axis: t.border_strong,
            active: a,
        })
    };
    let ticks = move || data.with(|p| p.scale().2.into_iter().map(F).collect::<Vec<_>>());
    let cap_labels = move || {
        data.with(|p| {
            let fits = p.data.len() <= 10 && p.shown_series().len() == 1 && !p.stacked;
            p.chart_type == ChartType::Bar
                && match p.value_labels {
                    ValueLabels::All => true,
                    ValueLabels::None => false,
                    ValueLabels::Auto => fits,
                }
        })
    };
    let plot_box = div()
        .named("chart-plot")
        .role(Role::Image)
        .aria_label(move || Some(data.with(ChartProps::summary_words)))
        .focusable()
        .position(Position::Relative)
        .flex_grow(1.0)
        .min_width(0.0)
        .height(height)
        .cursor(Cursor::Default)
        .ring(move || None::<Ring>)
        .animation(motion::fade_in(0.42))
        .on_pointer_move(move |ev| {
            let at =
                slot_at(ev.x, ev.bounds, gui::untrack(n)).filter(|a| *a < gui::untrack(|| data.with(|p| p.data.len())));
            if active.get_untracked() != at {
                active.set(at);
            }
        })
        .on_hover(move |on| {
            if !on {
                active.set(None);
            }
        })
        .on_key_down(plot_keys(active, move || data.with(|p| p.data.len())))
        .child(
            drawing(picture)
                .position(Position::Absolute)
                .inset(0.0)
                .aria_hidden(true),
        )
        .child(show(cap_labels, move || {
            div()
                .position(Position::Absolute)
                .inset(0.0)
                .aria_hidden(true)
                .pass_through()
                .child(each(
                    move || {
                        data.with(|p| {
                            p.data
                                .iter()
                                .enumerate()
                                .map(|(i, d)| (i, d.clone()))
                                .collect::<Vec<_>>()
                        })
                    },
                    |(i, _)| *i,
                    move |row| {
                        let top = move || {
                            data.with(|p| {
                                let (lo, hi, _) = p.scale();
                                let v = row.with_item(|(_, d)| d.get(0).unwrap_or(0.0));
                                let span = if hi > lo { hi - lo } else { 1.0 };
                                narrow((hi - v.max(0.0)) / span) * p.height.max(48.0) - 18.0
                            })
                        };
                        text_bound(move || {
                            data.with(|p| {
                                row.with_item(|(_, d)| d.get(0).map(|v| p.value_words(v)).unwrap_or_default())
                            })
                        })
                        .named("chart-cap-label")
                        .position(Position::Absolute)
                        .left(move || {
                            let n = fcount(n().max(1));
                            pct(fcount(row.with_item(|(i, _)| *i)) / n * 100.0)
                        })
                        .width(move || pct(100.0 / fcount(n().max(1))))
                        .top(top)
                        .text_align(TextAlign::Center)
                        .text_size(11.0)
                        .tabular_nums(true)
                        .font_weight(move || {
                            if active.get() == Some(row.with_item(|(i, _)| *i)) {
                                600
                            } else {
                                400
                            }
                        })
                        .text_color(move || c.get().fg_muted)
                    },
                ))
        }))
        .child(tooltip(c, data, active, n));
    div()
        .named("chart-plot-area")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(
            div()
                .display(Display::Flex)
                .child(
                    div()
                        .named("chart-y-axis")
                        .aria_hidden(true)
                        .position(Position::Relative)
                        .width(gutter)
                        .flex_shrink(0.0)
                        .height(height)
                        .child(each(
                            ticks,
                            |t: &F| t.0.to_bits(),
                            move |row| {
                                text_bound(move || data.with(|p| p.tick_words(row.with_item(|t| t.0))))
                                    .named("chart-tick")
                                    .position(Position::Absolute)
                                    .right(8.0)
                                    .top(move || {
                                        data.with(|p| {
                                            let (lo, hi, _) = p.scale();
                                            let span = if hi > lo { hi - lo } else { 1.0 };
                                            narrow((hi - row.with_item(|t| t.0)) / span) * p.height.max(48.0) - 7.0
                                        })
                                    })
                                    .text_size(11.0)
                                    .tabular_nums(true)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        )),
                )
                .child(plot_box),
        )
        .child(
            div()
                .named("chart-x-axis")
                .aria_hidden(true)
                .position(Position::Relative)
                .margin_left(gutter)
                .height(16.0)
                .child(each(
                    move || {
                        data.with(|p| {
                            let n = p.data.len();
                            let every = n.div_ceil(8).max(1);
                            p.data
                                .iter()
                                .enumerate()
                                .filter(|(i, _)| i.checked_rem(every) == Some(0) || i.saturating_add(1) == n)
                                .map(|(i, d)| (i, d.label.clone()))
                                .collect::<Vec<_>>()
                        })
                    },
                    |(i, _)| *i,
                    move |row| {
                        text_bound(move || row.with_item(|(_, l)| l.clone()))
                            .named("chart-x-label")
                            .position(Position::Absolute)
                            .left(move || pct(fcount(row.with_item(|(i, _)| *i)) / fcount(n().max(1)) * 100.0))
                            .width(move || pct(100.0 / fcount(n().max(1))))
                            .text_align(TextAlign::Center)
                            .text_size(11.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        )
}

/// The tooltip card over slot `active`, mirroring the table's row.
fn tooltip(
    c: ChatcnHandle,
    data: Computed<ChartProps>,
    active: Signal<Option<usize>>,
    n: impl Fn() -> usize + Copy + 'static,
) -> gui::component::Show {
    show(
        move || active.get().is_some(),
        move || {
            let words = move || active.get().and_then(|a| data.with(|p| p.slot_words(a)));
            div()
                .named("chart-tooltip")
                .aria_hidden(true)
                .pass_through()
                .position(Position::Absolute)
                .top(4.0)
                .left(move || {
                    let a = fcount(active.get().unwrap_or(0));
                    let n = fcount(n().max(1));
                    let share = (a + 0.5) / n;
                    pct((share * 100.0).min(70.0))
                })
                .margin_left(8.0)
                .min_width(120.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .padding_x(10.0)
                .padding_y(8.0)
                .radius(move || c.get().radius.md)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
                .text_size(12.0)
                .animation(motion::fade_in(motion::TOOLTIP))
                .child(
                    text_bound(move || words().map(|w| w.0).unwrap_or_default())
                        .named("chart-tooltip-label")
                        .font_weight(500),
                )
                .child(
                    text_bound(move || {
                        words()
                            .map(|w| {
                                w.1.iter()
                                    .map(|(s, v)| if w.1.len() > 1 { format!("{s}  {v}") } else { v.clone() })
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            })
                            .unwrap_or_default()
                    })
                    .named("chart-tooltip-values")
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_muted),
                )
        },
    )
}

/// Horizontal bars: a row per category, its name, the bar and the value at its tip (stacked segments split by
/// 2 px gaps).
fn horizontal_bars(c: ChatcnHandle, data: Computed<ChartProps>, active: Signal<Option<usize>>) -> Div {
    div()
        .named("chart-plot")
        .role(Role::Image)
        .aria_label(move || Some(data.with(ChartProps::summary_words)))
        .focusable()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .animation(motion::fade_in(0.42))
        .on_key_down(plot_keys(active, move || data.with(|p| p.data.len())))
        .on_hover(move |on| {
            if !on {
                active.set(None);
            }
        })
        .child(each(
            move || {
                data.with(|p| {
                    p.data
                        .iter()
                        .enumerate()
                        .map(|(i, d)| (i, d.clone()))
                        .collect::<Vec<_>>()
                })
            },
            |(i, _)| *i,
            move |row| {
                let at = move || row.with_item(|(i, _)| *i);
                let segments = move || {
                    data.with(|p| {
                        let (lo, hi, _) = p.scale();
                        let span = (hi.max(0.0) - lo.min(0.0)).max(f64::EPSILON);
                        let s = p.shown_series().len();
                        row.with_item(|(_, d)| {
                            (0..s)
                                .filter_map(|j| d.get(j).map(|v| (j, F(narrow(v.abs() / span * 100.0).into()))))
                                .collect::<Vec<_>>()
                        })
                    })
                };
                div()
                    .named("chart-hbar-row")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(10.0)
                    .on_hover(move |on| {
                        if on {
                            active.set(Some(gui::untrack(at)));
                        }
                    })
                    .child(
                        text_bound(move || row.with_item(|(_, d)| d.label.clone()))
                            .named("chart-hbar-label")
                            .width(96.0)
                            .flex_shrink(0.0)
                            .line_clamp(1)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        div()
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .gap(2.0)
                                    .flex_grow(1.0)
                                    .min_width(0.0)
                                    .child(each(
                                        segments,
                                        |(j, _)| *j,
                                        move |seg| {
                                            div()
                                                .named("chart-hbar")
                                                .height(14.0)
                                                .radius(4.0)
                                                .width(move || pct(narrow(seg.with_item(|(_, w)| w.0))))
                                                .background(move || {
                                                    let hl = data.with(ChartProps::highlight_at);
                                                    tint(c, seg.with_item(|(j, _)| *j), at(), active.get(), hl)
                                                })
                                                .transition(Properties::COLORS)
                                                .duration_ms(motion::FAST * 1000.0)
                                        },
                                    ))
                                    .child(
                                        text_bound(move || {
                                            data.with(|p| {
                                                let total: f64 =
                                                    row.with_item(|(_, d)| d.values.iter().flatten().sum());
                                                p.value_words(total)
                                            })
                                        })
                                        .named("chart-hbar-value")
                                        .flex_shrink(0.0)
                                        .text_size(12.0)
                                        .tabular_nums(true)
                                        .text_color(move || c.get().fg),
                                    ),
                            ),
                    )
            },
        ))
}

/// One share of a proportion: its name, value and colour.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ProportionItem {
    /// Its name.
    pub label: String,
    /// Its value (negatives count as zero).
    pub value: f64,
    /// Its colour; the next chart colour when `None`.
    pub color: Option<Color>,
}

impl ProportionItem {
    /// A share named `label` of `value`.
    #[must_use]
    pub fn new(label: impl Into<String>, value: f64) -> Self {
        Self {
            label: label.into(),
            value,
            color: None,
        }
    }

    setters!(color: Option<Color>);
}

/// What a proportion bar or donut shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ProportionProps {
    /// The shares.
    pub items: Vec<ProportionItem>,
    /// How values are written.
    pub format: NumberFormat,
    /// The currency for money.
    pub currency: String,
    /// A share kept at full colour.
    pub highlight: Option<String>,
    /// Draw the bar or ring alone, without the labelled rows.
    pub hide_labels: bool,
    /// Shares still arriving.
    pub streaming: bool,
    /// The donut's side in px (160 by default).
    pub size: Option<f32>,
    /// The donut's ring in px (12 by default).
    pub thickness: Option<f32>,
    /// The word over the donut's total ("Total").
    pub total_label: Option<String>,
}

impl ProportionProps {
    /// Shares of `items`.
    #[must_use]
    pub fn new(items: Vec<ProportionItem>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }

    setters!(
        items: Vec<ProportionItem>,
        format: NumberFormat,
        currency: String,
        highlight: Option<String>,
        hide_labels: bool,
        streaming: bool,
        size: Option<f32>,
        thickness: Option<f32>,
        total_label: Option<String>,
    );

    fn chart(&self) -> ChartProps {
        ChartProps::new(
            ChartType::Proportion,
            self.items
                .iter()
                .map(|i| ChartDatum::one(i.label.clone(), i.value))
                .collect(),
        )
        .format(self.format)
        .currency(self.currency.clone())
        .highlight(self.highlight.clone())
    }
}

/// A proportion bar on its own, for meters and breakdowns.
pub fn proportion_bar<M>(props: impl IntoValue<ProportionProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let source = Computed::new(move || crate::read(&props));
        let data = Computed::new(move || source.with(ProportionProps::chart));
        let hide = move || source.with(|p| p.hide_labels);
        proportion_bar_parts(c, data, Signal::new(None), hide)
    })
    .into_element()
}

/// A proportion donut on its own.
pub fn proportion_donut<M>(props: impl IntoValue<ProportionProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let source = Computed::new(move || crate::read(&props));
        let data = Computed::new(move || source.with(ProportionProps::chart));
        let geometry = move || {
            source.with(|p| {
                (
                    p.size.unwrap_or(160.0),
                    p.thickness.unwrap_or(12.0),
                    p.total_label.clone().unwrap_or_else(|| "Total".to_owned()),
                    p.hide_labels,
                )
            })
        };
        donut_parts(c, data, Signal::new(None), geometry)
    })
    .into_element()
}

fn proportion_bar_view(c: ChatcnHandle, data: Computed<ChartProps>, active: Signal<Option<usize>>) -> Div {
    proportion_bar_parts(c, data, active, || false)
}

/// The pill bar and its rows: a dot, the name and the percent.
fn proportion_bar_parts(
    c: ChatcnHandle,
    data: Computed<ChartProps>,
    active: Signal<Option<usize>>,
    hide_labels: impl Fn() -> bool + 'static,
) -> Div {
    let items = move || {
        data.with(|p| {
            p.shares()
                .into_iter()
                .zip(&p.data)
                .enumerate()
                .map(|(i, (s, d))| (i, d.label.clone(), F(s)))
                .collect::<Vec<_>>()
        })
    };
    div()
        .named("chart-plot")
        .role(Role::Image)
        .aria_label(move || Some(data.with(ChartProps::summary_words)))
        .focusable()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(14.0)
        .on_key_down(plot_keys(active, move || data.with(|p| p.data.len())))
        .child(
            div()
                .named("chart-proportion-bar")
                .aria_hidden(true)
                .display(Display::Flex)
                .gap(2.0)
                .height(10.0)
                .child(each(
                    items,
                    |(i, _, _)| *i,
                    move |row| {
                        div()
                            .named("chart-proportion-segment")
                            .height(10.0)
                            .radius(999.0)
                            .flex_grow(move || narrow(row.with_item(|(_, _, s)| s.0)))
                            .flex_basis(0.0)
                            .background(move || {
                                let i = row.with_item(|(i, _, _)| *i);
                                tint(c, i, i, active.get(), data.with(ChartProps::highlight_at))
                            })
                            .on_hover(move |on| active.set(on.then(|| row.item_untracked().0)))
                    },
                )),
        )
        .child(show(move || !hide_labels(), move || share_rows(c, data, active)))
}

/// One row per share: a dot, its name, and its percent; pointing at a row lights its share.
fn share_rows(c: ChatcnHandle, data: Computed<ChartProps>, active: Signal<Option<usize>>) -> Div {
    div()
        .named("chart-share-rows")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(each(
            move || {
                data.with(|p| {
                    p.shares()
                        .into_iter()
                        .zip(&p.data)
                        .enumerate()
                        .map(|(i, (s, d))| (i, d.label.clone(), F(s)))
                        .collect::<Vec<_>>()
                })
            },
            |(i, _, _)| *i,
            move |row| {
                let at = move || row.with_item(|(i, _, _)| *i);
                div()
                    .named("chart-share-row")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .text_size(13.0)
                    .on_hover(move |on| active.set(on.then(|| row.item_untracked().0)))
                    .child(
                        div()
                            .aria_hidden(true)
                            .size(8.0)
                            .radius(999.0)
                            .flex_shrink(0.0)
                            .background(move || chart_color(c, at())),
                    )
                    .child(
                        text_bound(move || row.with_item(|(_, l, _)| l.clone()))
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        text_bound(move || {
                            let s = row.with_item(|(_, _, s)| s.0);
                            format!(
                                "{}%",
                                crate::generative_ui::parts::grouped((s * 100.0).round(), 0, true)
                            )
                        })
                        .named("chart-share-percent")
                        .tabular_nums(true)
                        .font_weight(move || if active.get() == Some(at()) { 600 } else { 500 }),
                    )
            },
        ))
}

fn donut_view(c: ChatcnHandle, data: Computed<ChartProps>, active: Signal<Option<usize>>) -> Div {
    donut_parts(c, data, active, || (160.0, 12.0, "Total".to_owned(), false))
}

/// The donut: gapped round-capped arcs, the pointed share swelling; its label, value and share (or the total) in the
/// centre; rows beside it.
fn donut_parts(
    c: ChatcnHandle,
    data: Computed<ChartProps>,
    active: Signal<Option<usize>>,
    geometry: impl Fn() -> (f32, f32, String, bool) + Copy + 'static,
) -> Div {
    let center = move || {
        data.with(|p| {
            let total: f64 = p.data.iter().filter_map(|d| d.get(0)).map(|v| v.max(0.0)).sum();
            match active.get().and_then(|a| p.data.get(a).map(|d| (a, d))) {
                Some((a, d)) => {
                    let share = p.shares().get(a).copied().unwrap_or(0.0);
                    (
                        d.label.clone(),
                        p.value_words(d.get(0).unwrap_or(0.0)),
                        format!(
                            "{}%",
                            crate::generative_ui::parts::grouped((share * 100.0).round(), 0, true)
                        ),
                    )
                }
                None => (geometry().2, p.value_words(total), String::new()),
            }
        })
    };
    div()
        .named("chart-plot")
        .role(Role::Image)
        .aria_label(move || Some(data.with(ChartProps::summary_words)))
        .focusable()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(24.0)
        .on_key_down(plot_keys(active, move || data.with(|p| p.data.len())))
        .child(
            div()
                .named("chart-donut")
                .position(Position::Relative)
                .flex_shrink(0.0)
                .size(move || geometry().0)
                .animation(motion::fade_in(0.42))
                .child(dynamic_view(
                    move || {
                        let (size, thick, _, _) = geometry();
                        let shares: Vec<F> = data.with(ChartProps::shares).into_iter().map(F).collect();
                        let colors: Vec<[u8; 4]> = (0..shares.len()).map(|i| chart_color(c, i).to_rgba8()).collect();
                        (shares, colors, active.get(), F(f64::from(size)), F(f64::from(thick)))
                    },
                    move |(shares, colors, a, size, thick): &(Vec<F>, Vec<[u8; 4]>, Option<usize>, F, F)| {
                        let size = narrow(size.0);
                        let thick = narrow(thick.0);
                        let colors: Vec<Color> =
                            gui::untrack(|| (0..colors.len()).map(|i| chart_color(c, i)).collect());
                        let figs = donut_figures(shares, &colors, *a, size, thick);
                        figures(figs).size(size).aria_hidden(true)
                    },
                ))
                .child(
                    div()
                        .named("chart-donut-center")
                        .aria_hidden(true)
                        .pass_through()
                        .position(Position::Absolute)
                        .inset(0.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .gap(2.0)
                        .child(
                            text_bound(move || center().0)
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                        )
                        .child(
                            text_bound(move || center().1)
                                .named("chart-donut-value")
                                .text_size(18.0)
                                .font_weight(600)
                                .tabular_nums(true),
                        )
                        .child(
                            text_bound(move || center().2)
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle),
                        ),
                ),
        )
        .child(show(
            move || !geometry().3,
            move || share_rows(c, data, active).flex_grow(1.0).min_width(0.0),
        ))
}

/// The donut's arcs: round caps, a gap between, the active one thicker.
fn donut_figures(shares: &[F], colors: &[Color], active: Option<usize>, size: f32, thick: f32) -> Vec<Figure> {
    let r = (size - thick) / 2.0 - 2.0;
    let circ = std::f32::consts::TAU * r.max(1.0);
    // A cap eats half the ring's thickness at each end; keep a 2 px gap on top.
    let pad = (thick + 3.0) / circ / 2.0;
    let mut from = 0.0_f32;
    let mut out = Vec::new();
    for (i, s) in shares.iter().enumerate() {
        let share = narrow(s.0);
        let to = from + share;
        if share > 0.0 {
            let (a, b) = if share > pad * 2.0 {
                (from + pad, to - pad)
            } else {
                let mid = (from + to) / 2.0;
                (mid, mid + 0.0005)
            };
            let color = colors.get(i).copied().unwrap_or(Color::BLACK);
            let width = if active == Some(i) { thick * 1.3 } else { thick };
            let style = gui::PathStyle::stroke(gui::scene::Gradient::Solid(color), gui::Stroke::round(width));
            out.push(Figure::new(arc(size / 2.0, size / 2.0, r, a, b).build(), style));
        }
        from = to;
    }
    out
}

/// The legend: from two series up for bars, and for lines and areas (whose ends are labelled when there is room).
fn legend(c: ChatcnHandle, data: Computed<ChartProps>, t: ChartType) -> gui::component::Show {
    show(
        move || t != ChartType::Proportion && data.with(|p| p.shown_series().len() > 1),
        move || {
            div()
                .named("chart-legend")
                .display(Display::Flex)
                .flex_wrap(true)
                .gap(14.0)
                .padding_left(44.0)
                .child(each(
                    move || data.with(|p| p.shown_series().into_iter().enumerate().collect::<Vec<_>>()),
                    |(i, _)| *i,
                    move |row| {
                        let i = move || row.with_item(|(i, _)| *i);
                        div()
                            .named("chart-legend-item")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .width(move || if t == ChartType::Bar { 8.0 } else { 14.0 })
                                    .height(move || if t == ChartType::Bar { 8.0 } else { 2.0 })
                                    .radius(2.0)
                                    .background(move || chart_color(c, i())),
                            )
                            .child(text_bound(move || row.with_item(|(_, s)| s.name())))
                    },
                ))
        },
    )
}

/// The data as a real table: a caption, a column per series and a row per category. Hidden from sight (but read)
/// unless `visible`.
fn data_table(c: ChatcnHandle, data: Computed<ChartProps>, visible: bool) -> Div {
    let cell = move |w: gui::Text, header: bool| {
        w.padding_x(8.0)
            .padding_y(6.0)
            .text_size(12.0)
            .tabular_nums(true)
            .font_weight(if header { 500 } else { 400 })
            .text_color(move || if header { c.get().fg_muted } else { c.get().fg })
            .flex_grow(1.0)
            .flex_basis(0.0)
    };
    let table = div()
        .named(if visible { "chart-table" } else { "chart-table-hidden" })
        .role(Role::Table)
        .aria_label(move || Some(data.with(|p| p.title.clone().unwrap_or_else(|| p.chart_type.noun().to_owned()))))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .role(Role::Row)
                .display(Display::Flex)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(cell(text_bound(|| "Category".to_owned()), true).role(Role::ColumnHeader))
                .child(each(
                    move || data.with(|p| p.shown_series().into_iter().enumerate().collect::<Vec<_>>()),
                    |(i, _)| *i,
                    move |row| {
                        cell(text_bound(move || row.with_item(|(_, s)| s.name())), true).role(Role::ColumnHeader)
                    },
                )),
        )
        .child(each(
            move || {
                data.with(|p| {
                    p.data
                        .iter()
                        .enumerate()
                        .map(|(i, d)| (i, d.clone()))
                        .collect::<Vec<_>>()
                })
            },
            |(i, _)| *i,
            move |row| {
                div()
                    .named("chart-table-row")
                    .role(Role::Row)
                    .display(Display::Flex)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(
                        cell(text_bound(move || row.with_item(|(_, d)| d.label.clone())), false).role(Role::RowHeader),
                    )
                    .child(each(
                        move || data.with(|p| (0..p.shown_series().len()).collect::<Vec<_>>()),
                        |s| *s,
                        move |col| {
                            cell(
                                text_bound(move || {
                                    let s = col.item();
                                    data.with(|p| {
                                        row.with_item(|(_, d)| {
                                            d.get(s).map_or_else(|| "\u{2014}".to_owned(), |v| p.value_words(v))
                                        })
                                    })
                                }),
                                false,
                            )
                            .role(Role::Cell)
                        },
                    ))
            },
        ));
    if visible {
        table
    } else {
        table
            .position(Position::Absolute)
            .size(1.0)
            .overflow(Overflow::Hidden)
            .opacity(0.0)
            .pass_through()
    }
}

/// Skeletons at the final size, in the shape of the type.
fn loading(c: ChatcnHandle, data: Computed<ChartProps>, t: ChartType, style: ProportionStyle) -> Div {
    let h = move || data.with(|p| p.height.max(48.0));
    let shape = match (t, style) {
        (ChartType::Proportion, ProportionStyle::Donut) => div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(24.0)
            .child(
                div()
                    .size(160.0)
                    .radius(999.0)
                    .border(12.0)
                    .border_color(move || c.get().fill_hover),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(10.0)
                    .flex_grow(1.0)
                    .children((0..4).map(|_| block(c, None, 12.0))),
            ),
        (ChartType::Proportion, ProportionStyle::Bar) => div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(block(c, None, 10.0).radius(999.0))
            .children((0..4).map(|_| block(c, None, 12.0))),
        (ChartType::Bar, _) => div()
            .display(Display::Flex)
            .align_items(Align::End)
            .gap(12.0)
            .height(h)
            .padding_left(44.0)
            .children([0.55_f32, 0.8, 0.4, 0.7, 0.9, 0.5, 0.65].into_iter().map(move |f| {
                block(c, None, 1.0)
                    .flex_grow(1.0)
                    .flex_basis(0.0)
                    .height(move || h() * f)
            })),
        _ => div().height(h).padding_left(44.0).child(block(c, None, 1.0).height(h)),
    };
    div()
        .named("chart-loading")
        .aria_label(Some("Loading chart".to_owned()))
        .role(Role::Status)
        .child(shape)
}

/// The error: an icon and words, and the data that came as a table.
fn failed(c: ChatcnHandle, data: Computed<ChartProps>) -> Div {
    div()
        .named("chart-error")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .child(
            div()
                .role(Role::Alert)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .text_size(13.0)
                .child(
                    icon(gui::Icon::CircleAlert)
                        .size(14.0)
                        .aria_hidden(true)
                        .text_color(move || c.get().status.red.fg),
                )
                .child(
                    text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                        .named("chart-error-text")
                        .text_color(move || c.get().fg_muted),
                ),
        )
        .child(show(
            move || data.with(|p| !p.data.is_empty()),
            move || data_table(c, data, true),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_picks_nice_ticks_and_a_fixed_domain_holds() {
        let p = ChartProps::new(
            ChartType::Bar,
            vec![ChartDatum::one("a", 268.0), ChartDatum::one("b", -40.0)],
        );
        let (lo, hi, ticks) = p.scale();
        assert_eq!((lo, hi), (-100.0, 300.0));
        assert_eq!(ticks, vec![-100.0, 0.0, 100.0, 200.0, 300.0]);
        let q = p.domain(Some((0.0, 6.0)));
        assert_eq!(q.scale().0, 0.0);
        assert_eq!(q.scale().1, 6.0);
        assert!(q.summary_words().contains("Range -40 (b) to 268 (a)"));
    }

    #[test]
    fn non_finite_values_read_as_gaps() {
        let d = ChartDatum::new("a", vec![Some(f64::NAN), Some(1.0)]);
        assert_eq!(d.values, vec![None, Some(1.0)]);
    }
}
