//! Forecast chart: history as a solid line, the model's forecast dashed after it with its 80% and 95% bands, which
//! fade toward the far end so they read as less certain further out. The headline sums the forecast over the horizon
//! against the same number of days of history, with the summed bounds as its range. Left/Right move a crosshair a
//! day; Home and End go to the first history day and the last forecast day. The horizon is a toggle group. `Bars`
//! draws a bar per day, the forecast hatched with its 80% range as a whisker. While `forecasting`, the old forecast
//! steps back.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Computed, Element, Role, Signal, Toggled, text_bound};

use super::parts::{
    CardOf, ChartCommon, Charted, Swatch, TextTable, Walk, canvas, card_of, chart_card, chart_color, fill, fl,
    format_amount, label_at, legend, on_focus, plot_box, px32, rounded, stroke,
};
use crate::theme::use_chatcn;

/// A day of history.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct HistoryPoint {
    /// Epoch milliseconds.
    pub t: i64,
    /// The value.
    pub value: f64,
}

impl HistoryPoint {
    /// `value` at `t`.
    #[must_use]
    pub fn new(t: i64, value: f64) -> Self {
        Self { t, value }
    }
}

/// A forecast day with its 80% and 95% ranges.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ForecastPoint {
    /// Epoch milliseconds.
    pub t: i64,
    /// The expected value.
    pub value: f64,
    /// The 80% range.
    pub lo: f64,
    /// See [`Self::lo`].
    pub hi: f64,
    /// The 95% range.
    pub lo95: f64,
    /// See [`Self::lo95`].
    pub hi95: f64,
}

impl ForecastPoint {
    /// `value` at `t` with its 80% (`lo`, `hi`) and 95% (`lo95`, `hi95`) ranges.
    #[must_use]
    pub fn new(t: i64, value: f64, lo: f64, hi: f64, lo95: f64, hi95: f64) -> Self {
        Self {
            t,
            value,
            lo,
            hi,
            lo95,
            hi95,
        }
    }
}

/// How days are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ForecastVariant {
    /// A line with bands.
    #[default]
    Line,
    /// A bar per day.
    Bars,
}

/// A forecast chart's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ForecastChartProps {
    /// The history, oldest first.
    pub history: Vec<HistoryPoint>,
    /// The forecast, as long as the longest horizon.
    pub forecast: Vec<ForecastPoint>,
    /// The horizon choices in steps (7, 14, 30 when empty).
    pub horizons: Vec<usize>,
    /// How many history points to show (42 when `None`).
    pub history_window: Option<usize>,
    /// How days are drawn.
    pub variant: ForecastVariant,
    /// The model reruns: the old forecast steps back.
    pub forecasting: bool,
    /// The model's name.
    pub model: String,
    /// Caption and states.
    pub chart: ChartCommon,
}

impl ForecastChartProps {
    setters!(
        history: Vec<HistoryPoint>,
        forecast: Vec<ForecastPoint>,
        horizons: Vec<usize>,
        history_window: Option<usize>,
        variant: ForecastVariant,
        forecasting: bool,
        model: String,
    );
    common_setters!();

    fn horizon_choices(&self) -> Vec<usize> {
        if self.horizons.is_empty() {
            vec![7, 14, 30]
        } else {
            self.horizons.clone()
        }
    }

    fn shown_history(&self) -> &[HistoryPoint] {
        let k = self.history_window.unwrap_or(42);
        let n = self.history.len();
        self.history.get(n.saturating_sub(k)..).unwrap_or(&[])
    }
}

impl Charted for ForecastChartProps {
    fn chart(&self) -> &ChartCommon {
        &self.chart
    }
}

/// The calendar day of epoch milliseconds `t`, as `Mar 18` (UTC; proleptic Gregorian).
#[must_use]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "an i64 millisecond timestamp bounds the day count, and the civil-date algorithm reduces it to one 400-year era"
)]
pub fn short_date(t: i64) -> String {
    let days = t.div_euclid(86_400_000);
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let names = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let name = usize::try_from(m - 1)
        .ok()
        .and_then(|i| names.get(i))
        .copied()
        .unwrap_or("");
    format!("{name} {d}")
}

/// The horizon total, the same days of history before it, and the summed 80% bounds.
#[must_use]
pub fn forecast_total(p: &ForecastChartProps, horizon: usize) -> Option<(f64, Option<f64>, f64, f64)> {
    let f = p.forecast.get(..horizon.min(p.forecast.len()))?;
    if f.is_empty() {
        return None;
    }
    let sum = f.iter().map(|x| x.value).sum();
    let lo = f.iter().map(|x| x.lo).sum();
    let hi = f.iter().map(|x| x.hi).sum();
    let n = p.history.len();
    let before = (n >= f.len()).then(|| p.history.iter().skip(n.saturating_sub(f.len())).map(|x| x.value).sum());
    Some((sum, before, lo, hi))
}

/// A forecast chart being built.
#[must_use = "a chart does nothing until placed"]
pub struct ForecastChart {
    props: Rc<gui::value::Value<ForecastChartProps>>,
    horizon: Bind<Option<usize>>,
}

/// The forecast chart of `props` (a value or a closure; every field may change while mounted).
pub fn forecast_chart<M>(props: impl IntoValue<ForecastChartProps, M>) -> ForecastChart {
    ForecastChart {
        props: Rc::new(props.into_value()),
        horizon: Bind::default_value(None),
    }
}

impl ForecastChart {
    /// The horizon is the caller's (`None` takes the first choice).
    pub fn horizon(mut self, m: impl Into<gui::Model<Option<usize>>>) -> Self {
        self.horizon = self.horizon.with_model(m);
        self
    }

    /// The horizon at the start.
    pub fn default_horizon(mut self, h: usize) -> Self {
        self.horizon = self.horizon.with_default(Some(h));
        self
    }

    /// Hears the horizon change.
    pub fn on_horizon_change(mut self, f: impl Fn(Option<usize>) + 'static) -> Self {
        self.horizon = self.horizon.on_change(f);
        self
    }
}

fn fmt(p: &ForecastChartProps, v: f64) -> String {
    format_amount(v, &p.chart.value_format, &p.chart.unit)
}

/// What a day index (history window then forecast) reads.
fn readout(p: &ForecastChartProps, horizon: usize, i: Option<usize>) -> String {
    let hist = p.shown_history();
    let Some(i) = i else {
        return "Left and Right move a day".to_owned();
    };
    if let Some(h) = hist.get(i) {
        return format!("{}: {}", short_date(h.t), fmt(p, h.value));
    }
    let k = i.saturating_sub(hist.len());
    match p.forecast.get(k).filter(|_| k < horizon) {
        Some(f) => format!(
            "{}: forecast {}, 80% range {} to {}, 95% range {} to {}",
            short_date(f.t),
            fmt(p, f.value),
            fmt(p, f.lo),
            fmt(p, f.hi),
            fmt(p, f.lo95),
            fmt(p, f.hi95)
        ),
        None => String::new(),
    }
}

impl IntoElement for ForecastChart {
    fn into_element(self) -> Element {
        let source = self.props;
        let bind = self.horizon;
        once::component(move || {
            let c = use_chatcn();
            let src = source.clone();
            let data = Computed::new(move || crate::read(&src));
            let chosen = once::use_model(bind);
            // The horizon, clamped to what the forecast has.
            let horizon = Computed::new(move || {
                let first = data.with(|p| p.horizon_choices().first().copied().unwrap_or(7));
                let h = chosen.get().flatten().unwrap_or(first);
                data.with(|p| h.min(p.forecast.len()))
            });
            let size = Signal::new((0.0_f32, 0.0_f32));
            let walk = Walk::new();
            let at = walk.active;
            let days = Computed::new(move || data.with(|p| p.shown_history().len()).saturating_add(horizon.get()));
            let _ = gui::watch(
                move || days.get(),
                move |&n, _| {
                    if at.get_untracked().is_some_and(|i| i >= n) {
                        at.set(None);
                    }
                },
            );
            let card = card_of(
                c,
                data,
                source,
                CardOf {
                    name: names!("forecast-chart"),
                    height: 260.0,
                    empty: |p| p.history.len() < 2,
                    headline: Rc::new(move |p| {
                        let h = horizon.get();
                        let (sum, before, lo, hi) = forecast_total(p, h)?;
                        let change = before.filter(|b| *b > 0.0).map(|b| {
                            let d = (sum - b) / b * 100.0;
                            format!(
                                ", {}{:.0}% on the {h} days before",
                                if d >= 0.0 { "+" } else { "-" },
                                d.abs()
                            )
                        });
                        Some((
                            fmt(p, sum),
                            format!(
                                "next {h} days{}, range {} to {}",
                                change.unwrap_or_default(),
                                fmt(p, lo),
                                fmt(p, hi)
                            ),
                        ))
                    }),
                    readout: Rc::new(move || data.with(|p| readout(p, horizon.get(), at.get()))),
                    table: Rc::new(|p: &ForecastChartProps| TextTable {
                        head: ["Day", "Value", "80% low", "80% high", "95% low", "95% high"]
                            .map(String::from)
                            .to_vec(),
                        end: vec![false, true, true, true, true, true],
                        rows: p
                            .history
                            .iter()
                            .map(|h| {
                                vec![
                                    short_date(h.t),
                                    fmt(p, h.value),
                                    String::new(),
                                    String::new(),
                                    String::new(),
                                    String::new(),
                                ]
                            })
                            .chain(p.forecast.iter().map(|f| {
                                vec![
                                    short_date(f.t),
                                    fmt(p, f.value),
                                    fmt(p, f.lo),
                                    fmt(p, f.hi),
                                    fmt(p, f.lo95),
                                    fmt(p, f.hi95),
                                ]
                            }))
                            .collect(),
                    }),
                },
            );
            let horizons = gui::div()
                .named("forecast-chart-horizons")
                .role(Role::Group)
                .aria_label("Forecast horizon")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(12.0)
                .child(gui::div().display(Display::Flex).gap(2.0).child(each(
                    move || data.with(ForecastChartProps::horizon_choices),
                    |h| *h,
                    move |row| {
                        let h = row.key();
                        let i = Interaction::new();
                        let on = move || horizon.get() == h;
                        gui::div()
                            .named("forecast-chart-horizon")
                            .interaction(i)
                            .role(Role::Button)
                            .focusable()
                            .aria_pressed(move || Some(if on() { Toggled::True } else { Toggled::False }))
                            .padding_x(8.0)
                            .height(24.0)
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
                            .on_click(move |_| chosen.set(Some(h)))
                            .child(gui::text(format!("{h} days")))
                    },
                )))
                .child(legend(
                    c,
                    move || {
                        vec![
                            ("History".to_owned(), Swatch::Palette(1)),
                            ("Forecast".to_owned(), Swatch::Muted),
                            ("80% and 95% range".to_owned(), Swatch::Ramp(1, 20)),
                        ]
                    },
                    "",
                ));
            chart_card(card, Some(horizons), move || plot(data, horizon, size, walk))
        })
        .into_element()
    }
}

const AXIS: f32 = 18.0;

fn plot(
    data: Computed<ForecastChartProps>,
    horizon: Computed<usize>,
    size: Signal<(f32, f32)>,
    walk: Walk,
) -> gui::Div {
    let c = use_chatcn();
    let at = walk.active;
    let height = move || data.with(|p| p.chart.height.unwrap_or(260.0));
    let figs = canvas(move || {
        let t = c.get();
        let (w, _) = size.get();
        let ph = height() - AXIS - 4.0;
        let h = horizon.get();
        let mut out = Vec::new();
        data.with(|p| {
            let hist = p.shown_history();
            let fc = p.forecast.get(..h.min(p.forecast.len())).unwrap_or(&[]);
            let n = hist.len().saturating_add(fc.len());
            if n < 2 {
                return;
            }
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for v in hist
                .iter()
                .map(|x| x.value)
                .chain(fc.iter().flat_map(|f| [f.lo95, f.hi95, f.value]))
            {
                if v.is_finite() {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
            let lo = if p.variant == ForecastVariant::Bars {
                lo.min(0.0)
            } else {
                lo
            };
            let pad = (hi - lo).max(1e-9) * 0.08;
            let (lo, hi) = (
                lo - if p.variant == ForecastVariant::Bars { 0.0 } else { pad },
                hi + pad,
            );
            let x = |i: usize| (px32(fl(i)) + 0.5) / px32(fl(n)) * w;
            let y = |v: f64| px32((hi - v) / (hi - lo)) * ph + 4.0;
            let pal = chart_color(&t, 1);
            let back = if p.forecasting { 0.35 } else { 1.0 };
            let k0 = hist.len();
            let fx = |j: usize| x(k0.saturating_add(j));
            if p.variant == ForecastVariant::Line {
                // Bands from the last history point, 95% then 80%, fading toward the far end.
                for (outer, alpha) in [(true, 0.12), (false, 0.22)] {
                    if fc.is_empty() {
                        break;
                    }
                    let last = hist.last().map(|h| (x(k0.saturating_sub(1)), y(h.value)));
                    let mut b = gui::Path::builder();
                    let mut first = true;
                    if let Some((lx, ly)) = last {
                        b = b.move_to(lx, ly);
                        first = false;
                    }
                    for (j, f) in fc.iter().enumerate() {
                        let v = if outer { f.hi95 } else { f.hi };
                        b = if first {
                            b.move_to(fx(j), y(v))
                        } else {
                            b.line_to(fx(j), y(v))
                        };
                        first = false;
                    }
                    for (j, f) in fc.iter().enumerate().rev() {
                        let v = if outer { f.lo95 } else { f.lo };
                        b = b.line_to(fx(j), y(v));
                    }
                    let x0 = last.map_or(fx(0), |l| l.0);
                    out.push(super::parts::fill_across(
                        b.close(),
                        x0,
                        fx(fc.len().saturating_sub(1)),
                        pal.opacity(alpha * back),
                        pal.opacity(alpha * 0.35 * back),
                    ));
                }
                let mut hl = gui::Path::builder();
                for (i, hp) in hist.iter().enumerate() {
                    hl = if i == 0 {
                        hl.move_to(x(i), y(hp.value))
                    } else {
                        hl.line_to(x(i), y(hp.value))
                    };
                }
                out.push(stroke(hl, pal, 2.0, None));
                if !fc.is_empty() {
                    let mut fl_ = gui::Path::builder();
                    if let Some(hp) = hist.last() {
                        fl_ = fl_.move_to(x(k0.saturating_sub(1)), y(hp.value));
                    }
                    for (j, f) in fc.iter().enumerate() {
                        fl_ = if j == 0 && hist.is_empty() {
                            fl_.move_to(fx(j), y(f.value))
                        } else {
                            fl_.line_to(fx(j), y(f.value))
                        };
                    }
                    out.push(stroke(fl_, pal.opacity(back), 2.0, Some(&[5.0, 4.0])));
                }
            } else {
                let bw = (w / px32(fl(n)) * 0.7).max(1.0);
                let base = y(lo.max(0.0));
                for (i, hp) in hist.iter().enumerate() {
                    let top = y(hp.value);
                    out.push(fill(
                        rounded(x(i) - bw / 2.0, top, bw, (base - top).max(1.0), 2.0),
                        t.card.mix_oklab(pal, 0.7),
                    ));
                }
                for (j, f) in fc.iter().enumerate() {
                    let top = y(f.value);
                    let r = rounded(fx(j) - bw / 2.0, top, bw, (base - top).max(1.0), 2.0);
                    out.push(fill(r, pal.opacity(0.15 * back)));
                    out.push(stroke(
                        rounded(fx(j) - bw / 2.0, top, bw, (base - top).max(1.0), 2.0),
                        pal.opacity(back),
                        1.0,
                        Some(&[2.0, 2.0]),
                    ));
                    out.push(stroke(
                        gui::Path::builder().move_to(fx(j), y(f.hi)).line_to(fx(j), y(f.lo)),
                        t.fg_muted.opacity(back),
                        1.0,
                        None,
                    ));
                }
            }
            // Today: the seam between history and forecast.
            if !hist.is_empty() && !fc.is_empty() {
                let xt = (x(k0.saturating_sub(1)) + fx(0)) / 2.0;
                out.push(stroke(
                    gui::Path::builder().move_to(xt, 0.0).line_to(xt, ph + 4.0),
                    t.border,
                    1.0,
                    Some(&[2.0, 3.0]),
                ));
            }
            if let Some(i) = at.get().filter(|i| *i < n) {
                let v = hist
                    .get(i)
                    .map(|h| h.value)
                    .or_else(|| fc.get(i.saturating_sub(k0)).map(|f| f.value));
                out.push(stroke(
                    gui::Path::builder().move_to(x(i), 0.0).line_to(x(i), ph + 4.0),
                    t.fg_muted,
                    1.0,
                    None,
                ));
                if let Some(v) = v {
                    out.push(fill(gui::Path::circle(x(i), y(v), 7.0), pal.opacity(0.2)));
                    out.push(fill(gui::Path::circle(x(i), y(v), 3.5), pal));
                }
            }
        });
        out
    })
    .position(Position::Absolute)
    .left(0.0)
    .top(0.0)
    .size(pct(100.0))
    .pass_through();
    let today = show(
        move || data.with(|p| !p.history.is_empty() && !p.forecast.is_empty()) && horizon.get() > 0,
        move || {
            label_at(
                move || {
                    let n = data.with(|p| p.shown_history().len()).saturating_add(horizon.get());
                    let k0 = data.with(|p| p.shown_history().len());
                    px32(fl(k0)) / px32(fl(n.max(1))) * size.get().0 - 22.0
                },
                move || 0.0,
            )
            .named("forecast-chart-today")
            .padding_x(6.0)
            .radius(8.0)
            .text_size(11.0)
            .background(move || c.get().fill_active)
            .text_color(move || c.get().fg_muted)
            .child(gui::text("Today"))
        },
    );
    let axis = label_at(move || 0.0, move || height() - AXIS + 2.0)
        .width(pct(100.0))
        .display(Display::Flex)
        .justify_content(Justify::Between)
        .text_size(11.0)
        .text_color(move || c.get().fg_subtle)
        .child(text_bound(move || {
            data.with(|p| p.shown_history().first().map(|h| short_date(h.t)).unwrap_or_default())
        }))
        .child(text_bound(move || {
            data.with(|p| {
                let h = horizon.get();
                p.forecast
                    .get(h.saturating_sub(1))
                    .map(|f| short_date(f.t))
                    .or_else(|| p.history.last().map(|x| short_date(x.t)))
                    .unwrap_or_default()
            })
        }));
    let i = Interaction::new();
    on_focus(i, move || {
        if at.get_untracked().is_none() {
            at.set(data.with(|p| p.shown_history().len()).checked_sub(1));
        }
    });
    super::parts::draw_in(
        plot_box(
            "forecast-chart-plot",
            c,
            size,
            move || {
                data.with(|p| {
                    let last = p.history.last().map(|h| fmt(p, h.value)).unwrap_or_default();
                    let h = horizon.get();
                    let total = forecast_total(p, h)
                        .map(|(s, _, lo, hi)| {
                            format!("; next {h} days {}, range {} to {}", fmt(p, s), fmt(p, lo), fmt(p, hi))
                        })
                        .unwrap_or_default();
                    format!(
                        "{}. Last value {last}{total}.",
                        if p.chart.title.is_empty() {
                            "Forecast"
                        } else {
                            &p.chart.title
                        }
                    )
                })
            },
            i,
        )
        .height(height)
        .on_pointer_move(move |e| {
            let n = gui::untracked(|| days_of(data, horizon));
            let h = super::parts::slot(e.x - e.bounds.x, e.bounds.width, n);
            if at.get_untracked() != h {
                at.set(h);
            }
        })
        .on_hover(move |on| {
            if !on {
                at.set(None);
            }
        })
        .on_key_down(move |e| {
            let n = gui::untracked(|| days_of(data, horizon));
            let from = gui::untracked(|| data.with(|p| p.shown_history().len())).saturating_sub(1);
            if matches!(
                e.key,
                gui::Key::Named(gui::NamedKey::ArrowUp | gui::NamedKey::ArrowDown)
            ) {
                return false;
            }
            walk.key(e, n, from)
        })
        .child(figs)
        .child(today)
        .child(axis),
        0.9,
    )
}

/// The day count of a horizon, kept for the plot's keys.
fn days_of(data: Computed<ForecastChartProps>, horizon: Computed<usize>) -> usize {
    data.with(|p| p.shown_history().len()).saturating_add(horizon.get())
}
