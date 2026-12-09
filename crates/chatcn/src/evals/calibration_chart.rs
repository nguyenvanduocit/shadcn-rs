//! Calibration chart: a reliability diagram. Predicted confidence runs across, accuracy up, in bins; the diagonal is
//! where a calibrated model sits. Each bin's bar stops at its accuracy and the gap to where a calibrated bar would
//! stop (its mean confidence) is hatched and capped with a line: one hatch angle for overconfident, the other for
//! underconfident, so the direction reads without colour. `Curve` draws the reliability curve instead, dots sized by
//! cases and the band between the curve and the diagonal hatched, split where they cross. Bins under `min_count`
//! cases fade and go dashed. A second series (the model after temperature scaling) draws as a line of rings and its
//! error sits beside the first in the readout; with one series the readout gives the worst bin. Below the plot, the
//! cases per bin.
//!
//! The plot is an image with the error in its name; every bin is a focusable button reading its range, cases,
//! confidence, accuracy and a warning when it is too small to trust. Tab moves through them. Bars draw in once over
//! 700 ms (drawn at once under reduced motion); the plot keeps a left to right axis in right to left layouts.
//! [`bin_predictions`], [`expected_calibration_error`] and [`max_calibration_error`] are public for summaries.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Color, Computed, Element, Figure, Role, Signal, div, text_bound};

use crate::data::parts::{
    Card, Names, Swatch, TextTable, canvas, chart_card, chart_color, draw_in, fill, fl, legend, now, px32, rounded,
    stroke,
};
use crate::data::{DataTone, group_number};
use crate::theme::{ChatcnTokens, use_chatcn};

/// One confidence bin.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CalibrationBin {
    /// The bin's low edge, 0 to 1.
    pub lo: f64,
    /// The bin's high edge.
    pub hi: f64,
    /// The mean predicted confidence in it.
    pub confidence: f64,
    /// The share of its cases that were right.
    pub accuracy: f64,
    /// How many cases fell in it.
    pub count: usize,
}

impl CalibrationBin {
    /// Bin `lo..hi` of `count` cases with mean `confidence` and `accuracy`.
    #[must_use]
    pub fn new(lo: f64, hi: f64, confidence: f64, accuracy: f64, count: usize) -> Self {
        Self {
            lo,
            hi,
            confidence,
            accuracy,
            count,
        }
    }

    fn valid(&self) -> bool {
        self.count > 0
            && [self.lo, self.hi, self.confidence, self.accuracy]
                .iter()
                .all(|v| v.is_finite())
            && self.hi > self.lo
    }

    /// Accuracy minus confidence: below zero is overconfident.
    fn gap(&self) -> f64 {
        self.accuracy - self.confidence
    }
}

/// More bins than this are not readable; a larger `n` is capped so a caller cannot ask for a huge allocation.
const MAX_BINS: usize = 1_000;

/// The bin of confidence `c` (0 to 1) among `n`: `floor(c·n)`, the last bin holding 1. Counted in whole steps so a
/// confidence on an edge (0.3 of ten bins) lands in the bin it starts, not the one below by a rounding error.
fn bin_of(c: f64, n: usize) -> usize {
    // `i/n <= c` as `i <= c·n`, the product rounded at 1e-9 so 0.3·10 = 3.0000000000000004 and 0.7·10 =
    // 6.999999999999999 both read as the edge they mean.
    let x = (c * fl(n) * 1e9).round() / 1e9;
    // The count of `i` in `0..n` with `i <= x`, by halving.
    let (mut lo, mut hi) = (0_usize, n);
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        if fl(mid) <= x {
            lo = mid.saturating_add(1);
        } else {
            hi = mid;
        }
    }
    lo.saturating_sub(1)
}

/// `predictions` (confidence 0 to 1, and whether it was right) in `n` equal bins; empty bins are left out.
#[must_use]
pub fn bin_predictions(predictions: &[(f64, bool)], n: usize) -> Vec<CalibrationBin> {
    let n = n.clamp(1, MAX_BINS);
    let width = 1.0 / fl(n);
    let mut sums = vec![(0.0_f64, 0_usize, 0_usize); n];
    for (conf, right) in predictions.iter().filter(|(c, _)| c.is_finite()) {
        let c = conf.clamp(0.0, 1.0);
        let i = bin_of(c, n);
        if let Some(s) = sums.get_mut(i) {
            s.0 += c;
            s.1 = s.1.saturating_add(1);
            s.2 = s.2.saturating_add(usize::from(*right));
        }
    }
    sums.iter()
        .enumerate()
        .filter(|(_, s)| s.1 > 0)
        .map(|(i, s)| {
            CalibrationBin::new(
                fl(i) * width,
                fl(i.saturating_add(1)) * width,
                s.0 / fl(s.1),
                fl(s.2) / fl(s.1),
                s.1,
            )
        })
        .collect()
}

/// The case-weighted mean gap between confidence and accuracy, 0 to 1; `None` without cases.
#[must_use]
pub fn expected_calibration_error(bins: &[CalibrationBin]) -> Option<f64> {
    let all: usize = bins.iter().filter(|b| b.valid()).map(|b| b.count).sum();
    (all > 0).then(|| {
        bins.iter()
            .filter(|b| b.valid())
            .map(|b| fl(b.count) * b.gap().abs())
            .sum::<f64>()
            / fl(all)
    })
}

/// The largest gap of any bin, 0 to 1; `None` without cases.
#[must_use]
pub fn max_calibration_error(bins: &[CalibrationBin]) -> Option<f64> {
    bins.iter()
        .filter(|b| b.valid())
        .map(|b| b.gap().abs())
        .reduce(f64::max)
}

/// A series of bins.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CalibrationSeries {
    /// Unique id.
    pub id: String,
    /// Its name in the legend and readout.
    pub label: String,
    /// Its bins.
    pub bins: Vec<CalibrationBin>,
}

impl CalibrationSeries {
    /// Series `id` named `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, bins: Vec<CalibrationBin>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            bins,
        }
    }

    fn valid(&self) -> Vec<CalibrationBin> {
        self.bins.iter().copied().filter(CalibrationBin::valid).collect()
    }
}

/// How the bins are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CalibrationVariant {
    /// A bar per bin.
    #[default]
    Bars,
    /// The reliability curve with the gap band hatched.
    Curve,
}

/// A calibration chart's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CalibrationChartProps {
    /// The model first; an optional second draws as a line of rings.
    pub series: Vec<CalibrationSeries>,
    /// Bins below it fade and go dashed. Default 20.
    pub min_count: usize,
    /// Bars or a curve.
    pub variant: CalibrationVariant,
    /// Above the readout.
    pub title: String,
    /// Under the legend.
    pub footer: String,
    /// The plot's height, px. Default 280.
    pub height: f32,
    /// Axes with still placeholder bars.
    pub loading: bool,
    /// Why the data failed to load.
    pub error: Option<String>,
    /// Shows a retry beside the error.
    pub on_retry: Option<Callback<()>>,
    /// What the empty chart says.
    pub empty_text: Option<String>,
}

impl Default for CalibrationChartProps {
    fn default() -> Self {
        Self {
            series: Vec::new(),
            min_count: 20,
            variant: CalibrationVariant::Bars,
            title: String::new(),
            footer: String::new(),
            height: 280.0,
            loading: false,
            error: None,
            on_retry: None,
            empty_text: None,
        }
    }
}

impl CalibrationChartProps {
    setters!(
        series: Vec<CalibrationSeries>,
        min_count: usize,
        variant: CalibrationVariant,
        title: String,
        footer: String,
        height: f32,
        loading: bool,
        error: Option<String>,
        empty_text: Option<String>
    );

    /// Show a retry beside the error, calling `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    fn first(&self) -> Vec<CalibrationBin> {
        self.series.first().map(CalibrationSeries::valid).unwrap_or_default()
    }

    fn second(&self) -> Option<&CalibrationSeries> {
        self.series.get(1)
    }

    /// A line on which way the model leans and how many cases.
    fn verdict(&self) -> String {
        let bins = self.first();
        let cases: usize = bins.iter().map(|b| b.count).sum();
        let over: Vec<&CalibrationBin> = bins.iter().filter(|b| b.gap() < -0.02).collect();
        let under: Vec<&CalibrationBin> = bins.iter().filter(|b| b.gap() > 0.02).collect();
        let lean = if over.len() >= under.len() && !over.is_empty() {
            let from = over.iter().map(|b| b.lo).fold(1.0, f64::min);
            format!("Overconfident from {}% confidence up.", pct0(from))
        } else if !under.is_empty() {
            let to = under.iter().map(|b| b.hi).fold(0.0, f64::max);
            format!("Underconfident below {}% confidence.", pct0(to))
        } else {
            "Close to calibrated.".to_owned()
        };
        format!("{lean} {} cases.", group_number(fl(cases), 0))
    }

    fn spoken_bin(&self, b: &CalibrationBin) -> String {
        let gap = b.gap();
        let lean = if gap.abs() < 0.005 {
            "calibrated".to_owned()
        } else if gap < 0.0 {
            format!("overconfident by {} points", pct1(-gap))
        } else {
            format!("underconfident by {} points", pct1(gap))
        };
        let thin = if b.count < self.min_count {
            ", too few cases to trust"
        } else {
            ""
        };
        format!(
            "{}% to {}% confidence: {} cases, mean confidence {}%, accuracy {}%, {lean}{thin}",
            pct0(b.lo),
            pct0(b.hi),
            group_number(fl(b.count), 0),
            pct1(b.confidence),
            pct1(b.accuracy)
        )
    }
}

fn pct0(v: f64) -> String {
    format!("{:.0}", v * 100.0)
}

fn pct1(v: f64) -> String {
    let p = v * 100.0;
    if (p - p.round()).abs() < 0.05 {
        format!("{p:.0}")
    } else {
        format!("{p:.1}")
    }
}

/// The plot's frame inside a box `w`×`h`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    left: f32,
    top: f32,
    w: f32,
    h: f32,
}

impl Frame {
    fn of(w: f32, h: f32) -> Self {
        Self {
            left: 40.0,
            top: 6.0,
            w: (w - 48.0).max(10.0),
            h: (h - 26.0).max(10.0),
        }
    }

    fn x(&self, v: f64) -> f32 {
        self.left + self.w * px32(v.clamp(0.0, 1.0))
    }

    fn y(&self, v: f64) -> f32 {
        self.top + self.h * (1.0 - px32(v.clamp(0.0, 1.0)))
    }
}

/// Hatch strokes in the rectangle `x, y, w, h`, rising to the right when `rising`.
fn hatch(x: f32, y: f32, w: f32, h: f32, rising: bool, color: Color) -> Figure {
    let mut path = gui::Path::builder();
    let mut k = 4.0;
    while k < w + h {
        let (x0, y0) = ((k - h).max(0.0), h.min(k));
        let (x1, y1) = (k.min(w), (k - w).max(0.0));
        let (x0, x1) = if rising { (x0, x1) } else { (w - x0, w - x1) };
        path = path.move_to(x + x0, y + y0).line_to(x + x1, y + y1);
        k += 5.0;
    }
    stroke(path, color, 1.0, None)
}

/// The tones of an over and an underconfident gap.
fn tones(t: &ChatcnTokens) -> (Color, Color) {
    (
        crate::data::parts::tone_color(t, DataTone::Bad),
        crate::data::parts::tone_color(t, DataTone::Warn),
    )
}

fn figures(t: &ChatcnTokens, p: &CalibrationChartProps, f: Frame, hot: Option<usize>, loading: bool) -> Vec<Figure> {
    let mut out = Vec::new();
    for k in 0..5 {
        let y = f.y(fl(k) * 0.25);
        out.push(stroke(
            gui::Path::builder().move_to(f.left, y).line_to(f.left + f.w, y),
            t.border,
            1.0,
            Some(&[1.0, 3.0]),
        ));
    }
    let blue = chart_color(t, 1);
    let (over, under) = tones(t);
    if loading {
        for i in 1..10_usize {
            let (x0, x1) = (f.x(fl(i) * 0.1) + 2.0, f.x(fl(i.saturating_add(1)) * 0.1) - 2.0);
            let top = f.y(fl(i) * 0.1);
            out.push(fill(rounded(x0, top, x1 - x0, f.y(0.0) - top, 2.0), t.fill));
        }
        return out;
    }
    out.push(stroke(
        gui::Path::builder()
            .move_to(f.x(0.0), f.y(0.0))
            .line_to(f.x(1.0), f.y(1.0)),
        t.fg_subtle,
        1.0,
        None,
    ));
    let bins = p.first();
    let dim = |i: usize, c: Color| {
        if hot.is_some_and(|h| h != i) {
            c.opacity(0.35)
        } else {
            c
        }
    };
    match p.variant {
        CalibrationVariant::Bars => {
            for (i, b) in bins.iter().enumerate() {
                let (x0, x1) = (f.x(b.lo) + 2.0, f.x(b.hi) - 2.0);
                let (ya, yc, base) = (f.y(b.accuracy), f.y(b.confidence), f.y(0.0));
                let thin = b.count < p.min_count;
                if thin {
                    out.push(stroke(
                        rounded(x0, ya, x1 - x0, base - ya, 2.0),
                        dim(i, blue),
                        1.0,
                        Some(&[2.0, 2.0]),
                    ));
                } else {
                    let tone = if hot == Some(i) { blue } else { blue.opacity(0.8) };
                    out.push(fill(rounded(x0, ya, x1 - x0, base - ya, 2.0), dim(i, tone)));
                }
                let (top, bottom) = (ya.min(yc), ya.max(yc));
                let tone = if b.gap() < 0.0 { over } else { under };
                if bottom - top > 1.0 {
                    out.push(fill(
                        gui::Path::rect(x0, top, x1 - x0, bottom - top),
                        dim(i, tone.opacity(0.14)),
                    ));
                    out.push(hatch(
                        x0,
                        top,
                        x1 - x0,
                        bottom - top,
                        b.gap() < 0.0,
                        dim(i, tone.opacity(0.55)),
                    ));
                }
                out.push(stroke(
                    gui::Path::builder().move_to(x0, yc).line_to(x1, yc),
                    dim(i, tone),
                    1.5,
                    None,
                ));
            }
        }
        CalibrationVariant::Curve => {
            for pair in bins.windows(2) {
                let [a, b] = pair else { continue };
                let (ga, gb) = (a.gap(), b.gap());
                let mut pieces = vec![(a.confidence, a.accuracy, b.confidence, b.accuracy)];
                if ga * gb < 0.0 {
                    let s = ga / (ga - gb);
                    let (mc, ma) = (
                        a.confidence + (b.confidence - a.confidence) * s,
                        a.accuracy + (b.accuracy - a.accuracy) * s,
                    );
                    pieces = vec![(a.confidence, a.accuracy, mc, ma), (mc, ma, b.confidence, b.accuracy)];
                }
                for (c0, a0, c1, a1) in pieces {
                    let under_side = (a0 - c0) + (a1 - c1) > 0.0;
                    let tone = if under_side { under } else { over };
                    let band = gui::Path::builder()
                        .move_to(f.x(c0), f.y(a0))
                        .line_to(f.x(c1), f.y(a1))
                        .line_to(f.x(c1), f.y(c1))
                        .line_to(f.x(c0), f.y(c0))
                        .close();
                    out.push(fill(band, tone.opacity(0.16)));
                    // Hatch strokes across the band, leaning by the side.
                    let mut x = f.x(c0) + 3.0;
                    while x < f.x(c1) - 1.0 {
                        let s = (x - f.x(c0)) / (f.x(c1) - f.x(c0)).max(1.0);
                        let (cv, av) = (c0 + (c1 - c0) * f64::from(s), a0 + (a1 - a0) * f64::from(s));
                        let lean = if under_side { -3.0 } else { 3.0 };
                        out.push(stroke(
                            gui::Path::builder().move_to(x, f.y(cv)).line_to(x + lean, f.y(av)),
                            tone.opacity(0.6),
                            1.0,
                            None,
                        ));
                        x += 5.0;
                    }
                }
            }
            let mut line = gui::Path::builder();
            for (i, b) in bins.iter().enumerate() {
                line = if i == 0 {
                    line.move_to(f.x(b.confidence), f.y(b.accuracy))
                } else {
                    line.line_to(f.x(b.confidence), f.y(b.accuracy))
                };
            }
            out.push(stroke(line, blue, 1.5, None));
            let most = bins.iter().map(|b| b.count).max().unwrap_or(1).max(1);
            for (i, b) in bins.iter().enumerate() {
                let r = 2.5 + 5.0 * px32((fl(b.count) / fl(most)).sqrt());
                let (cx, cy) = (f.x(b.confidence), f.y(b.accuracy));
                if b.count < p.min_count {
                    out.push(stroke(
                        gui::Path::circle(cx, cy, r),
                        dim(i, blue),
                        1.0,
                        Some(&[2.0, 2.0]),
                    ));
                } else {
                    out.push(fill(gui::Path::circle(cx, cy, r), dim(i, blue)));
                }
            }
        }
    }
    if let Some(s) = p.second() {
        let green = chart_color(t, 3);
        let pts = s.valid();
        let mut line = gui::Path::builder();
        for (i, b) in pts.iter().enumerate() {
            line = if i == 0 {
                line.move_to(f.x(b.confidence), f.y(b.accuracy))
            } else {
                line.line_to(f.x(b.confidence), f.y(b.accuracy))
            };
        }
        out.push(stroke(line, green, 1.5, None));
        for b in &pts {
            out.push(fill(gui::Path::circle(f.x(b.confidence), f.y(b.accuracy), 3.5), t.card));
            out.push(stroke(
                gui::Path::circle(f.x(b.confidence), f.y(b.accuracy), 3.5),
                green,
                1.5,
                None,
            ));
        }
    }
    out
}

fn table(p: &CalibrationChartProps) -> TextTable {
    TextTable {
        head: vec![
            "Confidence".into(),
            "Cases".into(),
            "Mean confidence".into(),
            "Accuracy".into(),
            "Gap".into(),
        ],
        end: vec![false, true, true, true, true],
        rows: p
            .first()
            .iter()
            .map(|b| {
                vec![
                    format!("{}–{}%", pct0(b.lo), pct0(b.hi)),
                    group_number(fl(b.count), 0),
                    format!("{}%", pct1(b.confidence)),
                    format!("{}%", pct1(b.accuracy)),
                    format!("{}{} pts", if b.gap() < 0.0 { "-" } else { "+" }, pct1(b.gap().abs())),
                ]
            })
            .collect(),
    }
}

/// The readout figures: the first series' error, then the second's or the worst bin.
fn errors(p: &CalibrationChartProps) -> Option<(String, String)> {
    let ece = expected_calibration_error(&p.first())?;
    let second = match p.second() {
        Some(s) => expected_calibration_error(&s.valid()).map(|e| format!("{}: {}%", s.label, pct1(e))),
        None => max_calibration_error(&p.first()).map(|m| format!("worst bin {}%", pct0(m))),
    };
    Some((
        format!("{}%", pct1(ece)),
        format!("ECE{}", second.map(|s| format!(" · {s}")).unwrap_or_default()),
    ))
}

const NAMES: Names = Names {
    root: "calibration-chart",
    title: "calibration-chart-title",
    toggle: "calibration-chart-table-toggle",
    headline: "calibration-chart-headline",
    readout: "calibration-chart-readout",
    loading: "calibration-chart-loading",
    error: "calibration-chart-error",
    retry: "calibration-chart-retry",
    empty: "calibration-chart-empty",
    table: "calibration-chart-table",
    sr_table: "calibration-chart-sr-table",
};

/// A reliability diagram of `props` (a value or a closure; every field may change while mounted).
pub fn calibration_chart<M>(props: impl IntoValue<CalibrationChartProps, M>) -> Element {
    let source = Rc::new(props.into_value());
    once::component(move || {
        let c = use_chatcn();
        let src = source.clone();
        let data = Computed::new(move || crate::read(&src));
        let hot: Signal<Option<usize>> = Signal::new(None);
        let _ = gui::watch(
            move || data.with(|p| p.first().len()),
            move |&n, _| {
                if hot.get_untracked().is_some_and(|h| h >= n) {
                    hot.set(None);
                }
            },
        );
        let s2 = source;
        // One retry per error: the next press waits until the error or loading changes.
        let retry = super::scores_parts::OnePress::new(move || data.with(|p| (p.error.clone(), p.loading)));
        let card = Card {
            name: NAMES,
            c,
            title: Rc::new(move || data.with(|p| p.title.clone())),
            description: Rc::new(move || {
                data.with(|p| {
                    if p.first().is_empty() {
                        String::new()
                    } else {
                        p.verdict()
                    }
                })
            }),
            headline: Rc::new(move || data.with(errors)),
            loading: Rc::new(move || data.with(|p| p.loading)),
            error: Rc::new(move || data.with(|p| p.error.clone())),
            can_retry: Rc::new(move || data.with(|p| p.on_retry.is_some())),
            retry: Rc::new(move || {
                retry.run(|| {
                    if let Some(f) = now(&s2).on_retry {
                        let _ = f.call(());
                    }
                });
            }),
            empty: Rc::new(move || data.with(|p| p.first().is_empty())),
            empty_text: Rc::new(move || {
                data.with(|p| p.empty_text.clone()).unwrap_or_else(|| {
                    "No scored predictions yet. Calibration needs each case's confidence and whether it was right."
                        .to_owned()
                })
            }),
            readout: Rc::new(move || {
                data.with(|p| {
                    hot.get()
                        .and_then(|i| p.first().get(i).map(|b| p.spoken_bin(b)))
                        .unwrap_or_else(|| "Point at a bin, or Tab through them".to_owned())
                })
            }),
            table: Computed::new(move || Rc::new(data.with(table))),
            height: Rc::new(move || data.with(|p| p.height)),
        };
        let legend = legend(
            c,
            move || {
                data.with(|p| {
                    let mut items = Vec::new();
                    if let Some(s) = p.series.first() {
                        items.push((s.label.clone(), Swatch::Palette(1)));
                    }
                    if let Some(s) = p.second() {
                        items.push((s.label.clone(), Swatch::Palette(3)));
                    }
                    let bins = p.first();
                    if bins.iter().any(|b| b.gap() < 0.0) {
                        items.push(("Overconfident".to_owned(), Swatch::Tone(DataTone::Bad)));
                    }
                    if bins.iter().any(|b| b.gap() > 0.0) {
                        items.push(("Underconfident".to_owned(), Swatch::Tone(DataTone::Warn)));
                    }
                    items.push(("Calibrated".to_owned(), Swatch::Muted));
                    items
                })
            },
            "Confidence across, accuracy up",
        );
        let body = chart_card(card, Some(legend), move || plot(data, hot));
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .width(pct(100.0))
            .child(body)
            .child(show(
                move || data.with(|p| !p.footer.is_empty()),
                move || {
                    text_bound(move || data.with(|p| p.footer.clone()))
                        .named("calibration-chart-footer")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                },
            ))
            .into_element()
    })
    .into_element()
}

/// The plot, its axis labels, a focusable button per bin, and the cases per bin under it.
fn plot(data: Computed<CalibrationChartProps>, hot: Signal<Option<usize>>) -> gui::Div {
    let c = use_chatcn();
    let size = Signal::new((0.0_f32, 0.0_f32));
    let frame = Computed::new(move || {
        let (w, h) = size.get();
        Frame::of(w, h)
    });
    let summary = move || {
        data.with(|p| {
            let e = errors(p).map(|(v, k)| format!("{k} {v}")).unwrap_or_default();
            let title = if p.title.is_empty() {
                "Calibration"
            } else {
                p.title.as_str()
            };
            format!("{title}. Reliability diagram, {e}. {}", p.verdict())
        })
    };
    let label = move |text: String, x: Box<dyn Fn() -> f32>, y: Box<dyn Fn() -> f32>| {
        crate::data::parts::label_at(x, y)
            .text_size(11.0)
            .tabular_nums(true)
            .text_color(move || c.get().fg_muted)
            .child(gui::text(text))
    };
    let picture = div()
        .named("calibration-chart-plot")
        .role(Role::Image)
        .aria_label(move || Some(summary()))
        .position(Position::Relative)
        .width(pct(100.0))
        .height(move || data.with(|p| p.height))
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            let (w, h) = size.get_untracked();
            if (w - b.width).abs() > 0.5 || (h - b.height).abs() > 0.5 {
                size.set((b.width, b.height));
            }
        })
        .child(
            canvas(move || {
                let t = c.get();
                let f = frame.get();
                data.with(|p| figures(&t, p, f, hot.get(), p.loading))
            })
            .position(Position::Absolute)
            .left(0.0)
            .top(0.0)
            .size(pct(100.0))
            .pass_through(),
        )
        .children((0..5).map(move |k| {
            let v = fl(k) * 0.25;
            label(
                format!("{}%", pct0(v)),
                Box::new(|| 0.0),
                Box::new(move || frame.with(|f| f.y(v) - 7.0)),
            )
        }))
        .children((0..5).map(move |k| {
            let v = fl(k) * 0.25;
            label(
                format!("{}%", pct0(v)),
                Box::new(move || frame.with(|f| f.x(v) - 10.0)),
                Box::new(move || frame.with(|f| f.top + f.h + 6.0)),
            )
        }))
        .child(each(
            move || {
                data.with(|p| {
                    (0..p.first().len())
                        .map(|i| u32::try_from(i).unwrap_or(0))
                        .collect::<Vec<_>>()
                })
            },
            |i| *i,
            move |row| {
                let i = usize::try_from(row.key()).unwrap_or(usize::MAX);
                let bin = move || data.with(|p| p.first().get(i).copied()).unwrap_or_default();
                let it = Interaction::new();
                let _ = gui::watch(
                    move || it.focused(),
                    move |&on, _| {
                        if on {
                            hot.set(Some(i));
                        } else if hot.get_untracked() == Some(i) {
                            hot.set(None);
                        }
                    },
                );
                div()
                    .named("calibration-chart-bin")
                    .interaction(it)
                    .role(Role::Button)
                    .focusable()
                    .aria_label(move || Some(data.with(|p| p.spoken_bin(&bin()))))
                    .position(Position::Absolute)
                    .top(move || frame.with(|f| f.top))
                    .height(move || frame.with(|f| f.h))
                    .left(move || frame.with(|f| f.x(bin().lo)))
                    .width(move || frame.with(|f| f.x(bin().hi) - f.x(bin().lo)))
                    .radius(3.0)
                    .ring(move || it.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_hover(move |on| {
                        if on {
                            hot.set(Some(i));
                        } else if hot.get_untracked() == Some(i) {
                            hot.set(None);
                        }
                    })
            },
        ));
    let cases = div()
        .named("calibration-chart-cases")
        .aria_hidden(true)
        .position(Position::Relative)
        .width(pct(100.0))
        .height(28.0)
        .child(
            canvas(move || {
                let t = c.get();
                let f = frame.get();
                data.with(|p| {
                    let bins = p.first();
                    let most = bins.iter().map(|b| b.count).max().unwrap_or(1).max(1);
                    bins.iter()
                        .enumerate()
                        .map(|(i, b)| {
                            let h = 2.0 + 24.0 * px32(fl(b.count) / fl(most));
                            let (x0, x1) = (f.x(b.lo) + 2.0, f.x(b.hi) - 2.0);
                            let tone =
                                chart_color(&t, 1).opacity(if hot.get().is_some_and(|h| h != i) { 0.3 } else { 0.7 });
                            fill(rounded(x0, 28.0 - h, x1 - x0, h, 2.0), tone)
                        })
                        .collect()
                })
            })
            .position(Position::Absolute)
            .left(0.0)
            .top(0.0)
            .size(pct(100.0))
            .pass_through(),
        )
        .child(
            crate::data::parts::label_at(|| 0.0, || 8.0)
                .text_size(11.0)
                .text_color(move || c.get().fg_muted)
                .child(gui::text("Cases")),
        );
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .width(pct(100.0))
        .child(draw_in(picture, 0.7))
        .child(cases)
}
