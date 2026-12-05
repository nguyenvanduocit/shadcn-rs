//! Histogram chart: the raw values, binned. Bin widths are always round (1, 2, 2.5 or 5 times a power of ten),
//! starting near the Freedman–Diaconis rule; the slider steps through the round widths from coarse to fine. Median,
//! mean and percentile lines carry their values in pills above the plot, stepping to a second row when two would
//! touch. A target draws a red line and hatches its bad side, and the readout says what share is past it.
//! `Density` steps the bins back under a smoothed density curve. Arrows walk the bins; Home/End go to the ends.
//! Binning is one pass over the values and the percentiles one sort per change of data, so a million values cost
//! no per-value nodes.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Computed, Element, Role, Signal, text_bound};

use super::parts::{
    CardOf, ChartCommon, Charted, TextTable, Walk, canvas, card_of, chart_card, chart_color, fill, fl, format_amount,
    format_share, label_at, on_focus, plot_box, px32, rounded, stroke,
};
use crate::theme::use_chatcn;

/// A statistic marked on the plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HistogramMarker {
    /// The mean.
    Mean,
    /// The median.
    Median,
    /// The 90th percentile.
    P90,
    /// The 95th percentile.
    P95,
    /// The 99th percentile.
    P99,
}

impl HistogramMarker {
    fn name(self) -> &'static str {
        match self {
            Self::Mean => "mean",
            Self::Median => "median",
            Self::P90 => "p90",
            Self::P95 => "p95",
            Self::P99 => "p99",
        }
    }
}

/// Which side of a target is bad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TargetSide {
    /// Above it (a latency).
    #[default]
    Above,
    /// Below it (a conversion).
    Below,
}

/// A limit with its bad side hatched.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct HistogramTarget {
    /// Where it is.
    pub value: f64,
    /// Its name (`the 800 ms target`).
    pub label: Option<String>,
    /// Its bad side.
    pub bad: TargetSide,
}

impl HistogramTarget {
    /// A target at `value`.
    #[must_use]
    pub fn new(value: f64) -> Self {
        Self {
            value,
            label: None,
            bad: TargetSide::Above,
        }
    }

    setters!(label: Option<String>, bad: TargetSide);
}

/// How bins are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum HistogramVariant {
    /// Bars.
    #[default]
    Bars,
    /// Quiet bars under a smoothed density curve.
    Density,
}

/// A histogram's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct HistogramChartProps {
    /// The raw values; non-finite ones are dropped.
    pub values: Vec<f64>,
    /// The statistics marked (median and p90 when empty).
    pub markers: Vec<HistogramMarker>,
    /// A limit.
    pub target: Option<HistogramTarget>,
    /// How bins are drawn.
    pub variant: HistogramVariant,
    /// One statistic set large under the title.
    pub headline_stat: Option<HistogramMarker>,
    /// Hide the bin width slider.
    pub fixed_bins: bool,
    /// Caption and states.
    pub chart: ChartCommon,
}

impl HistogramChartProps {
    setters!(
        values: Vec<f64>,
        markers: Vec<HistogramMarker>,
        target: Option<HistogramTarget>,
        variant: HistogramVariant,
        headline_stat: Option<HistogramMarker>,
        fixed_bins: bool,
    );
    common_setters!();
}

impl Charted for HistogramChartProps {
    fn chart(&self) -> &ChartCommon {
        &self.chart
    }
}

/// The finite values, sorted.
#[must_use]
pub fn sorted_values(values: &[f64]) -> Vec<f64> {
    let mut v: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    v.sort_by(f64::total_cmp);
    v
}

/// The `q` quantile (0 to 1) of sorted values, linearly interpolated.
#[must_use]
pub fn quantile(sorted: &[f64], q: f64) -> Option<f64> {
    let n = sorted.len();
    if n == 0 {
        return None;
    }
    let pos = q.clamp(0.0, 1.0) * fl(n.saturating_sub(1));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::as_conversions,
        reason = "a position inside the slice, floored"
    )]
    let i = pos.floor() as usize;
    let f = pos - pos.floor();
    let a = sorted.get(i).copied()?;
    let b = sorted.get(i.saturating_add(1)).copied().unwrap_or(a);
    Some(a + (b - a) * f)
}

/// The statistic `m` of sorted values.
#[must_use]
pub fn statistic(sorted: &[f64], m: HistogramMarker) -> Option<f64> {
    match m {
        HistogramMarker::Mean => (!sorted.is_empty()).then(|| sorted.iter().sum::<f64>() / fl(sorted.len())),
        HistogramMarker::Median => quantile(sorted, 0.5),
        HistogramMarker::P90 => quantile(sorted, 0.9),
        HistogramMarker::P95 => quantile(sorted, 0.95),
        HistogramMarker::P99 => quantile(sorted, 0.99),
    }
}

/// The round width (1, 2, 2.5 or 5 times a power of ten) nearest `x`.
#[must_use]
pub fn round_width(x: f64) -> f64 {
    if !(x.is_finite() && x > 0.0) {
        return 1.0;
    }
    let p = 10_f64.powf(x.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0]
        .iter()
        .map(|m| m * p)
        .min_by(|a, b| (a / x).ln().abs().total_cmp(&(b / x).ln().abs()))
        .unwrap_or(p)
}

/// The round widths worth offering for sorted values, coarse to fine, and the one nearest the
/// Freedman–Diaconis rule.
#[must_use]
pub fn round_widths(sorted: &[f64]) -> (Vec<f64>, f64) {
    let (Some(lo), Some(hi)) = (sorted.first(), sorted.last()) else {
        return (vec![1.0], 1.0);
    };
    let span = (hi - lo).max(1e-9);
    let iqr = quantile(sorted, 0.75).unwrap_or(0.0) - quantile(sorted, 0.25).unwrap_or(0.0);
    let fd = if iqr > 0.0 {
        2.0 * iqr / fl(sorted.len()).cbrt()
    } else {
        span / 10.0
    };
    let start = round_width(fd);
    // From about 4 bins to about 120, every round width between.
    let coarse = round_width(span / 4.0);
    let fine = round_width(span / 120.0);
    let mut out = Vec::new();
    let mut w = coarse;
    let mut guard = 0_usize;
    while w >= fine * 0.999 && guard < 40 {
        out.push(w);
        let p = 10_f64.powf(w.log10().floor());
        let m = w / p;
        w = if m > 4.9 {
            2.5 * p
        } else if m > 2.4 {
            2.0 * p
        } else if m > 1.9 {
            p
        } else {
            5.0 * p / 10.0
        };
        guard = guard.saturating_add(1);
    }
    if !out.iter().any(|v| (v - start).abs() < 1e-12 * start.abs().max(1.0)) {
        out.push(start);
        out.sort_by(|a, b| b.total_cmp(a));
    }
    (out, start)
}

/// A bin: `[lo, hi)` and how many values fall in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HistogramBin {
    /// Its start.
    pub lo: f64,
    /// Its end.
    pub hi: f64,
    /// Its count.
    pub count: usize,
}

/// The most bins a histogram draws; a finer width is widened to fit.
pub const MAX_BINS: usize = 10_000;

/// The width `histogram_bins` actually uses for `width` over sorted values: `width` itself, or a whole multiple of it
/// when `width` would need more than [`MAX_BINS`] bins (so no value is ever counted in the wrong bin).
#[must_use]
pub fn effective_bin_width(sorted: &[f64], width: f64) -> f64 {
    let width = if width > 0.0 && width.is_finite() { width } else { 1.0 };
    let (Some(lo), Some(hi)) = (sorted.first(), sorted.last()) else {
        return width;
    };
    let span = |w: f64| (((hi - (lo / w).floor() * w) / w).floor() + 1.0).max(1.0);
    let max = fl(MAX_BINS);
    let first = span(width);
    if first <= max {
        return width;
    }
    // A whole multiple of the width, so the bins stay aligned to it; one more step covers the floor's rounding.
    let mut k = (first / max).ceil();
    while span(width * k) > max && k.is_finite() {
        k += 1.0;
    }
    width * k
}

/// Bin sorted values by `width`, aligned to multiples of it (the last bin includes the maximum). A width that would
/// need more than [`MAX_BINS`] bins is widened to [`effective_bin_width`]; read the width back from a bin.
#[must_use]
pub fn histogram_bins(sorted: &[f64], width: f64) -> Vec<HistogramBin> {
    let (Some(lo), Some(hi)) = (sorted.first(), sorted.last()) else {
        return Vec::new();
    };
    let width = effective_bin_width(sorted, width);
    let start = (lo / width).floor() * width;
    let span = ((hi - start) / width).floor() + 1.0;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::as_conversions,
        reason = "a bin count, bounded below"
    )]
    let n = span.clamp(1.0, fl(MAX_BINS)) as usize;
    let mut bins: Vec<HistogramBin> = (0..n)
        .map(|i| HistogramBin {
            lo: start + fl(i) * width,
            hi: start + fl(i.saturating_add(1)) * width,
            count: 0,
        })
        .collect();
    for v in sorted {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::as_conversions,
            reason = "an index, clamped into the bins"
        )]
        let i = (((v - start) / width).floor().max(0.0) as usize).min(n.saturating_sub(1));
        if let Some(b) = bins.get_mut(i) {
            b.count = b.count.saturating_add(1);
        }
    }
    bins
}

/// A Gaussian kernel density of sorted values at `points` evenly spaced points over `[lo, hi]`, with Silverman's
/// bandwidth; each density is scaled to counts per `width`.
#[must_use]
pub fn kernel_density(sorted: &[f64], lo: f64, hi: f64, points: usize, width: f64) -> Vec<(f64, f64)> {
    let n = sorted.len();
    if n < 2 || points < 2 {
        return Vec::new();
    }
    let mean = sorted.iter().sum::<f64>() / fl(n);
    let sd = (sorted.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / fl(n.saturating_sub(1))).sqrt();
    let iqr = quantile(sorted, 0.75).unwrap_or(0.0) - quantile(sorted, 0.25).unwrap_or(0.0);
    let spread = if iqr > 0.0 { sd.min(iqr / 1.34) } else { sd };
    let h = (0.9 * spread * fl(n).powf(-0.2)).max(1e-9);
    // Sampled: at most 4,000 values carry the curve, so a million values stay quick.
    let step = (n / 4_000).max(1);
    let sample: Vec<f64> = sorted.iter().step_by(step).copied().collect();
    let k = fl(sample.len());
    (0..points)
        .map(|i| {
            let x = lo + (hi - lo) * fl(i) / fl(points.saturating_sub(1));
            let d: f64 = sample.iter().map(|v| (-0.5 * ((x - v) / h).powi(2)).exp()).sum::<f64>()
                / (k * h * (2.0 * std::f64::consts::PI).sqrt());
            (x, d * fl(n) * width)
        })
        .collect()
}

/// What the props derive: sorted values, widths, statistics.
#[derive(Clone, Debug, PartialEq)]
struct Derived {
    sorted: Vec<f64>,
    widths: Vec<f64>,
    start: f64,
}

/// A histogram being built.
#[must_use = "a chart does nothing until placed"]
pub struct HistogramChart {
    props: Rc<gui::value::Value<HistogramChartProps>>,
    width: Bind<Option<f64>>,
}

/// The histogram of `props` (a value or a closure; every field may change while mounted).
pub fn histogram_chart<M>(props: impl IntoValue<HistogramChartProps, M>) -> HistogramChart {
    HistogramChart {
        props: Rc::new(props.into_value()),
        width: Bind::default_value(None),
    }
}

impl HistogramChart {
    /// The bin width is the caller's (`None` takes the round width nearest the Freedman–Diaconis rule).
    pub fn bin_width(mut self, m: impl Into<gui::Model<Option<f64>>>) -> Self {
        self.width = self.width.with_model(m);
        self
    }

    /// The bin width at the start.
    pub fn default_bin_width(mut self, w: f64) -> Self {
        self.width = self.width.with_default(Some(w));
        self
    }

    /// Hears the bin width change.
    pub fn on_bin_width_change(mut self, f: impl Fn(Option<f64>) + 'static) -> Self {
        self.width = self.width.on_change(f);
        self
    }
}

fn fmt(p: &HistogramChartProps, v: f64) -> String {
    format_amount(v, &p.chart.value_format, &p.chart.unit)
}

fn past(p: &HistogramChartProps, sorted: &[f64]) -> Option<f64> {
    let t = p.target.as_ref()?;
    let n = sorted
        .iter()
        .filter(|v| {
            if t.bad == TargetSide::Above {
                **v > t.value
            } else {
                **v < t.value
            }
        })
        .count();
    (!sorted.is_empty()).then(|| fl(n) / fl(sorted.len()))
}

impl IntoElement for HistogramChart {
    fn into_element(self) -> Element {
        let source = self.props;
        let bind = self.width;
        once::component(move || {
            let c = use_chatcn();
            let src = source.clone();
            let data = Computed::new(move || crate::read(&src));
            let derived = Computed::new(move || {
                data.with(|p| {
                    let sorted = sorted_values(&p.values);
                    let (widths, start) = round_widths(&sorted);
                    Rc::new(Derived { sorted, widths, start })
                })
            });
            let chosen = once::use_model(bind);
            let width = Computed::new(move || chosen.get().flatten().unwrap_or_else(|| derived.with(|d| d.start)));
            let bins = Computed::new(move || {
                let w = width.get();
                Rc::new(derived.with(|d| histogram_bins(&d.sorted, w)))
            });
            let size = Signal::new((0.0_f32, 0.0_f32));
            let walk = Walk::new();
            let at = walk.active;
            let _ = gui::watch(
                move || bins.with(|b| b.len()),
                move |&n, _| {
                    if at.get_untracked().is_some_and(|i| i >= n) {
                        at.set(None);
                    }
                },
            );
            let readout = move || {
                data.with(|p| {
                    derived.with(|d| {
                        bins.with(|b| match at.get().and_then(|i| Some((i, b.get(i)?))) {
                            Some((i, bin)) => {
                                let upto: usize = b.iter().take(i.saturating_add(1)).map(|b| b.count).sum();
                                format!(
                                    "{} to {}: {} values, {} of all, {} at or below",
                                    fmt(p, bin.lo),
                                    fmt(p, bin.hi),
                                    bin.count,
                                    format_share(fl(bin.count), fl(d.sorted.len())),
                                    format_share(fl(upto), fl(d.sorted.len()))
                                )
                            }
                            None => match (p.target.as_ref(), past(p, &d.sorted)) {
                                (Some(t), Some(s)) => format!(
                                    "{} past {}",
                                    format_share(s, 1.0),
                                    t.label.clone().unwrap_or_else(|| fmt(p, t.value))
                                ),
                                _ => "Point at a bin, or focus the chart and use the arrow keys".to_owned(),
                            },
                        })
                    })
                })
            };
            let card = card_of(
                c,
                data,
                source,
                CardOf {
                    name: names!("histogram-chart"),
                    height: 240.0,
                    empty: |p| p.values.iter().all(|v| !v.is_finite()),
                    headline: Rc::new(move |p| {
                        let m = p.headline_stat?;
                        derived.with(|d| {
                            let v = statistic(&d.sorted, m)?;
                            let past =
                                past(p, &d.sorted).map(|s| format!(", {} past the target", format_share(s, 1.0)));
                            Some((fmt(p, v), format!("{}{}", m.name(), past.unwrap_or_default())))
                        })
                    }),
                    readout: Rc::new(readout),
                    // The same bins as the plot and the readout: the chosen width, widened past MAX_BINS alike.
                    table: Rc::new(move |p: &HistogramChartProps| {
                        let bins = bins.get();
                        let n = fl(bins.iter().map(|b| b.count).sum::<usize>());
                        let mut upto = 0_usize;
                        TextTable {
                            head: vec![
                                "From".into(),
                                "To".into(),
                                "Count".into(),
                                "Share".into(),
                                "At or below".into(),
                            ],
                            end: vec![true, true, true, true, true],
                            rows: bins
                                .iter()
                                .map(|b| {
                                    upto = upto.saturating_add(b.count);
                                    vec![
                                        fmt(p, b.lo),
                                        fmt(p, b.hi),
                                        b.count.to_string(),
                                        format_share(fl(b.count), n),
                                        format_share(fl(upto), n),
                                    ]
                                })
                                .collect(),
                        }
                    }),
                },
            );
            let slider = show(
                move || data.with(|p| !p.fixed_bins) && derived.with(|d| d.widths.len() > 1),
                move || {
                    let idx = move || {
                        let w = width.get();
                        derived.with(|d| {
                            d.widths
                                .iter()
                                .position(|x| (x - w).abs() <= 1e-9 * w.abs().max(1.0))
                                .unwrap_or(0)
                        })
                    };
                    let model = Signal::new(vec![fl(gui::untracked(idx))]);
                    let _ = gui::watch(idx, move |&i, _| {
                        if model.get_untracked().first().copied() != Some(fl(i)) {
                            model.set(vec![fl(i)]);
                        }
                    });
                    let _ = gui::watch(
                        move || model.get().first().copied().unwrap_or(0.0),
                        move |&v, _| {
                            #[expect(
                                clippy::cast_possible_truncation,
                                clippy::cast_sign_loss,
                                clippy::as_conversions,
                                reason = "a slider step as an index"
                            )]
                            let i = v.round().max(0.0) as usize;
                            let w = gui::untracked(|| derived.with(|d| d.widths.get(i).copied()));
                            if let Some(w) = w
                                && gui::untracked(|| width.get()) != w
                            {
                                chosen.set(Some(w));
                            }
                        },
                    );
                    gui::div()
                        .named("histogram-chart-bins")
                        .role(Role::Group)
                        .aria_label(move || Some(data.with(|p| format!("Bin width: {}", fmt(p, width.get())))))
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(10.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .child(gui::text("Bin width"))
                        .child(
                            gui::div().width(160.0).child(
                                shadcn::slider(shadcn::separator::Orientation::Horizontal)
                                    .named("histogram-chart-slider")
                                    .min(0.0)
                                    .max(move || fl(derived.with(|d| d.widths.len()).saturating_sub(1)))
                                    .step(1.0)
                                    .model(model),
                            ),
                        )
                        .child(text_bound(move || data.with(|p| fmt(p, width.get()))).tabular_nums(true))
                },
            );
            chart_card(card, Some(gui::div().child(slider)), move || {
                plot(data, derived, bins, width, size, walk)
            })
        })
        .into_element()
    }
}

/// Room above the plot for the marker pills (two rows).
const PILLS: f32 = 40.0;
const AXIS: f32 = 18.0;

fn plot(
    data: Computed<HistogramChartProps>,
    derived: Computed<Rc<Derived>>,
    bins: Computed<Rc<Vec<HistogramBin>>>,
    width: Computed<f64>,
    size: Signal<(f32, f32)>,
    walk: Walk,
) -> gui::Div {
    let c = use_chatcn();
    let at = walk.active;
    let height = move || data.with(|p| p.chart.height.unwrap_or(240.0));
    // The x scale: from the first bin's start to the last's end (and the target).
    let scale = Computed::new(move || {
        bins.with(|b| {
            let lo = b.first().map_or(0.0, |b| b.lo);
            let hi = b.last().map_or(1.0, |b| b.hi);
            let (lo, hi) = data.with(|p| match &p.target {
                Some(t) => (lo.min(t.value), hi.max(t.value)),
                None => (lo, hi),
            });
            let top = b.iter().map(|b| b.count).max().unwrap_or(1).max(1);
            (lo, hi.max(lo + 1e-9), top)
        })
    });
    let x_of = move |v: f64, w: f32| {
        let (lo, hi, _) = scale.get();
        px32((v - lo) / (hi - lo)) * w
    };
    let figs = canvas(move || {
        let t = c.get();
        let (w, _) = size.get();
        let ph = height() - PILLS - AXIS;
        let (_, _, top) = scale.get();
        let pal = chart_color(&t, 1);
        let mut out = Vec::new();
        let density = data.with(|p| p.variant == HistogramVariant::Density);
        let a = at.get();
        bins.with(|b| {
            for (i, bin) in b.iter().enumerate() {
                let (x0, x1) = (x_of(bin.lo, w), x_of(bin.hi, w));
                let h = px32(fl(bin.count) / fl(top)) * ph;
                let col = if a == Some(i) {
                    pal
                } else if density {
                    t.card.mix_oklab(pal, 0.25)
                } else {
                    t.card.mix_oklab(pal, 0.55)
                };
                if bin.count > 0 {
                    out.push(fill(
                        rounded(x0 + 1.0, PILLS + ph - h, (x1 - x0 - 2.0).max(1.0), h, 3.0),
                        col,
                    ));
                }
            }
        });
        if density {
            let w_bin = width.get();
            let (lo, hi, _) = scale.get();
            let curve = derived.with(|d| kernel_density(&d.sorted, lo, hi, 96, w_bin));
            if curve.len() > 1 {
                let mut path = gui::Path::builder();
                for (k, (x, d)) in curve.iter().enumerate() {
                    let (px, py) = (x_of(*x, w), PILLS + ph - px32(*d / fl(top)) * ph);
                    path = if k == 0 {
                        path.move_to(px, py)
                    } else {
                        path.line_to(px, py)
                    };
                }
                out.push(stroke(path, pal, 2.0, None));
            }
        }
        data.with(|p| {
            if let Some(tg) = &p.target {
                let x = x_of(tg.value, w);
                let red = t.status.red.fg;
                let (from, to) = if tg.bad == TargetSide::Above { (x, w) } else { (0.0, x) };
                let mut hatch = gui::Path::builder();
                let mut k = from - ph;
                while k < to {
                    let (x0, x1) = (k.max(from), (k + ph).min(to));
                    hatch = hatch
                        .move_to(x0, PILLS + ph - (x0 - k))
                        .line_to(x1, PILLS + ph - (x1 - k));
                    k += 8.0;
                }
                out.push(fill(
                    gui::Path::rect(from, PILLS, (to - from).max(0.0), ph),
                    red.opacity(0.06),
                ));
                out.push(stroke(hatch, red.opacity(0.35), 1.0, None));
                out.push(stroke(
                    gui::Path::builder().move_to(x, PILLS - 4.0).line_to(x, PILLS + ph),
                    red,
                    1.5,
                    None,
                ));
            }
            derived.with(|d| {
                for m in markers(p) {
                    if let Some(v) = statistic(&d.sorted, m) {
                        let x = x_of(v, w);
                        out.push(stroke(
                            gui::Path::builder().move_to(x, PILLS - 4.0).line_to(x, PILLS + ph),
                            t.fg_muted,
                            1.0,
                            Some(&[3.0, 3.0]),
                        ));
                    }
                }
            });
        });
        out
    })
    .position(Position::Absolute)
    .left(0.0)
    .top(0.0)
    .size(pct(100.0))
    .pass_through();
    // Marker pills: the second row takes a pill that would touch the one before it.
    let pills = each(
        move || {
            data.with(|p| {
                derived.with(|d| {
                    let mut v: Vec<(String, u64)> = markers(p)
                        .into_iter()
                        .filter_map(|m| {
                            Some((
                                format!("{} {}", m.name(), fmt(p, statistic(&d.sorted, m)?)),
                                statistic(&d.sorted, m)?.to_bits(),
                            ))
                        })
                        .collect();
                    if let Some(t) = &p.target {
                        v.push((
                            t.label.clone().unwrap_or_else(|| format!("target {}", fmt(p, t.value))),
                            t.value.to_bits(),
                        ));
                    }
                    v
                })
            })
        },
        |k| k.clone(),
        move |row| {
            let (label, bits) = row.key();
            let v = f64::from_bits(bits);
            let est = px32(fl(label.chars().count())) * 6.2 + 14.0;
            let place = move || {
                let w = size.get().0;
                let x = (x_of(v, w) - est / 2.0).clamp(0.0, (w - est).max(0.0));
                // Rows by index: an odd pill steps down when it would touch its neighbour.
                let prev = row.index().checked_sub(1).is_some_and(|_| {
                    data.with(|p| {
                        derived.with(|d| {
                            let mut xs: Vec<f64> =
                                markers(p).into_iter().filter_map(|m| statistic(&d.sorted, m)).collect();
                            if let Some(t) = &p.target {
                                xs.push(t.value);
                            }
                            xs.get(row.index().saturating_sub(1))
                                .is_some_and(|pv| (x_of(*pv, w) - x_of(v, w)).abs() < est)
                        })
                    })
                });
                (x, if prev && row.index() % 2 == 1 { 20.0 } else { 0.0 })
            };
            let place = Rc::new(place);
            let (p1, p2) = (place.clone(), place);
            let is_target = data.with(|p| p.target.as_ref().is_some_and(|t| t.value.to_bits() == bits));
            label_at(move || p1().0, move || p2().1)
                .named("histogram-chart-pill")
                .padding_x(6.0)
                .height(18.0)
                .radius(9.0)
                .text_size(11.0)
                .tabular_nums(true)
                .border(1.0)
                .border_color(move || {
                    if is_target {
                        c.get().status.red.border
                    } else {
                        c.get().border
                    }
                })
                .background(move || if is_target { c.get().status.red.bg } else { c.get().card })
                .text_color(move || {
                    if is_target {
                        c.get().status.red.fg
                    } else {
                        c.get().fg_muted
                    }
                })
                .child(gui::text(label))
        },
    );
    let axis = label_at(move || 0.0, move || height() - AXIS + 2.0)
        .width(pct(100.0))
        .display(Display::Flex)
        .justify_content(Justify::Between)
        .text_size(11.0)
        .tabular_nums(true)
        .text_color(move || c.get().fg_subtle)
        .child(text_bound(move || data.with(|p| fmt(p, scale.get().0))))
        .child(text_bound(move || data.with(|p| fmt(p, scale.get().1))));
    let i = Interaction::new();
    on_focus(i, move || {
        if at.get_untracked().is_none() && bins.with(|b| !b.is_empty()) {
            at.set(Some(0));
        }
    });
    super::parts::draw_in(
        plot_box(
            "histogram-chart-plot",
            c,
            size,
            move || {
                data.with(|p| {
                    derived.with(|d| {
                        let med = statistic(&d.sorted, HistogramMarker::Median)
                            .map(|v| fmt(p, v))
                            .unwrap_or_default();
                        format!(
                            "{}. Histogram of {} values from {} to {}, median {med}.",
                            if p.chart.title.is_empty() {
                                "Histogram"
                            } else {
                                &p.chart.title
                            },
                            d.sorted.len(),
                            d.sorted.first().map(|v| fmt(p, *v)).unwrap_or_default(),
                            d.sorted.last().map(|v| fmt(p, *v)).unwrap_or_default(),
                        )
                    })
                })
            },
            i,
        )
        .height(height)
        .on_pointer_move(move |e| {
            let x = e.x - e.bounds.x;
            let (lo, hi, _) = scale.get_untracked();
            let v = lo + f64::from(x / e.bounds.width.max(1.0)) * (hi - lo);
            let h = bins.with(|b| b.iter().position(|bin| v >= bin.lo && v < bin.hi));
            if at.get_untracked() != h {
                at.set(h);
            }
        })
        .on_hover(move |on| {
            if !on {
                at.set(None);
            }
        })
        .on_key_down(move |e| walk.key(e, bins.with(|b| b.len()), 0))
        .child(figs)
        .child(pills)
        .child(axis),
        0.76,
    )
}

fn markers(p: &HistogramChartProps) -> Vec<HistogramMarker> {
    if p.markers.is_empty() {
        vec![HistogramMarker::Median, HistogramMarker::P90]
    } else {
        p.markers.clone()
    }
}
