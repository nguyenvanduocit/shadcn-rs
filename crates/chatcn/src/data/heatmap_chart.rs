//! Heatmap chart: two categories against each other, the amount as shade. Shades ramp from the card colour toward
//! one palette colour, so the eye reads more and less rather than hues; missing cells are hatched, never drawn as
//! zero. A crosshair keeps the pointed or focused cell's row and column lit and bolds their labels; the readout
//! gives the value beside its row and column averages. `Dots` draws a circle per cell whose area is the value;
//! `Isometric` raises each cell into a column on a tilted floor. Column labels thin out to fit. A grid of more
//! than 4,096 cells draws as one GPU data chunk (`gui` heatmap mark), so a large grid costs no per-cell nodes.
//! Tab reads out the highest cell; arrows move, Home/End go to a row's ends, Escape clears.

use std::rc::Rc;

use gui::chunk::plot::{grid, heatmap, plot as gpu_plot};
use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Color, Computed, Element, Key, NamedKey, Signal, text_bound};

use super::parts::{
    CardOf, ChartCommon, Charted, Swatch, TextTable, canvas, card_of, chart_card, chart_color, fill, fl, format_amount,
    label_at, legend, on_focus, plot_box, px32, rounded, stroke,
};
use crate::theme::{ChatcnTokens, use_chatcn};

/// How cells are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum HeatmapVariant {
    /// Rounded cells with small gaps.
    #[default]
    Grid,
    /// A circle per cell, its area the value.
    Dots,
    /// Columns on a tilted floor: height and shade carry the value.
    Isometric,
}

/// The words a heatmap says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct HeatmapChartLabels {
    /// The readout before anything is pointed at.
    pub hint: String,
    /// What a missing cell reads as.
    pub no_data: String,
    /// The row average's name.
    pub row_average: String,
    /// The column average's name.
    pub column_average: String,
}

impl Default for HeatmapChartLabels {
    fn default() -> Self {
        Self {
            hint: "Point at a cell, or focus the chart and use the arrow keys".to_owned(),
            no_data: "no data".to_owned(),
            row_average: "row average".to_owned(),
            column_average: "column average".to_owned(),
        }
    }
}

/// A heatmap's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct HeatmapChartProps {
    /// Column labels.
    pub x: Vec<String>,
    /// Row labels.
    pub y: Vec<String>,
    /// One row per `y`, one value per `x`; `None` is no data.
    pub values: Vec<Vec<Option<f64>>>,
    /// How cells are drawn.
    pub variant: HeatmapVariant,
    /// The palette colour of the ramp, 1 to 6 (0 reads as 1).
    pub palette: usize,
    /// Show every nth column label; by default they thin out to fit.
    pub x_label_every: Option<usize>,
    /// Every string.
    pub labels: HeatmapChartLabels,
    /// Caption and states.
    pub chart: ChartCommon,
}

impl HeatmapChartProps {
    setters!(
        x: Vec<String>,
        y: Vec<String>,
        values: Vec<Vec<Option<f64>>>,
        variant: HeatmapVariant,
        palette: usize,
        x_label_every: Option<usize>,
        labels: HeatmapChartLabels,
    );
    common_setters!();

    /// The value at row `r`, column `c`.
    #[must_use]
    pub fn at(&self, r: usize, c: usize) -> Option<f64> {
        self.values
            .get(r)
            .and_then(|row| row.get(c))
            .copied()
            .flatten()
            .filter(|v| v.is_finite())
    }

    /// The least and greatest value, if any.
    #[must_use]
    pub fn range(&self) -> Option<(f64, f64)> {
        let mut it = self
            .values
            .iter()
            .flatten()
            .copied()
            .flatten()
            .filter(|v| v.is_finite());
        let first = it.next()?;
        Some(it.fold((first, first), |(lo, hi), v| (lo.min(v), hi.max(v))))
    }

    /// The highest cell: row and column.
    #[must_use]
    pub fn peak(&self) -> Option<(usize, usize)> {
        let mut best: Option<(usize, usize, f64)> = None;
        for r in 0..self.y.len() {
            for c in 0..self.x.len() {
                if let Some(v) = self.at(r, c)
                    && best.is_none_or(|b| v > b.2)
                {
                    best = Some((r, c, v));
                }
            }
        }
        best.map(|(r, c, _)| (r, c))
    }

    fn rows(&self) -> usize {
        self.y.len()
    }

    fn cols(&self) -> usize {
        self.x.len()
    }

    /// The mean of the values a row (or column) has.
    fn mean(&self, cells: impl Iterator<Item = Option<f64>>) -> Option<f64> {
        let v: Vec<f64> = cells.flatten().collect();
        (!v.is_empty()).then(|| v.iter().sum::<f64>() / fl(v.len()))
    }
}

impl Charted for HeatmapChartProps {
    fn chart(&self) -> &ChartCommon {
        &self.chart
    }
}

/// Cells above this many draw as one GPU data chunk.
const CHUNKED: usize = 4_096;
/// The axis row under the plot.
const AXIS: f32 = 20.0;

/// The geometry of a heatmap in a plot `w` wide.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Geo {
    left: f32,
    cw: f32,
    ch: f32,
    rows: usize,
    cols: usize,
}

impl Geo {
    fn of(p: &HeatmapChartProps, w: f32, h: f32) -> Self {
        let left =
            p.y.iter()
                .map(|s| s.chars().count())
                .max()
                .map_or(0.0, |n| px32(fl(n)) * 7.0 + 12.0);
        let (rows, cols) = (p.rows().max(1), p.cols().max(1));
        Self {
            left,
            cw: ((w - left) / px32(fl(cols))).max(1.0),
            ch: ((h - AXIS) / px32(fl(rows))).max(1.0),
            rows: p.rows(),
            cols: p.cols(),
        }
    }

    fn cell_at(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        if x < self.left || y < 0.0 {
            return None;
        }
        let c = super::parts::slot(x - self.left, self.cw * px32(fl(self.cols)), self.cols)?;
        let r = super::parts::slot(y, self.ch * px32(fl(self.rows)), self.rows)?;
        Some((r, c))
    }
}

/// The shade of `v` on the ramp from the card toward palette colour `pal`.
fn shade(t: &ChatcnTokens, pal: Color, v: f64, lo: f64, hi: f64) -> Color {
    let k = if hi > lo { px32((v - lo) / (hi - lo)) } else { 1.0 };
    t.card.mix_oklab(pal, 0.12 + 0.88 * k.clamp(0.0, 1.0))
}

/// The default height: 28 px a row (30 for dots) and the axis; isometric fits its width.
fn default_height(p: &HeatmapChartProps, w: f32) -> f32 {
    match p.variant {
        HeatmapVariant::Grid => 28.0 * px32(fl(p.rows())) + AXIS,
        HeatmapVariant::Dots => 30.0 * px32(fl(p.rows())) + AXIS,
        HeatmapVariant::Isometric => (w * 0.62).max(160.0),
    }
}

fn table(p: &HeatmapChartProps) -> TextTable {
    let mut head = vec![String::new()];
    head.extend(p.x.iter().cloned());
    TextTable {
        end: std::iter::once(false).chain(p.x.iter().map(|_| true)).collect(),
        head,
        rows: p
            .y
            .iter()
            .enumerate()
            .map(|(r, name)| {
                std::iter::once(name.clone())
                    .chain((0..p.cols()).map(|c| {
                        p.at(r, c).map_or_else(
                            || p.labels.no_data.clone(),
                            |v| format_amount(v, &p.chart.value_format, ""),
                        )
                    }))
                    .collect()
            })
            .collect(),
    }
}

fn summary(p: &HeatmapChartProps) -> String {
    let fmt = |v: f64| format_amount(v, &p.chart.value_format, &p.chart.unit);
    let title = if p.chart.title.is_empty() {
        "Heatmap"
    } else {
        &p.chart.title
    };
    match (p.range(), p.peak()) {
        (Some((lo, hi)), Some((r, c))) => format!(
            "{title}. Heatmap of {} rows by {} columns, from {} to {}; highest {} at {}, {}.",
            p.rows(),
            p.cols(),
            fmt(lo),
            fmt(hi),
            fmt(hi),
            p.y.get(r).cloned().unwrap_or_default(),
            p.x.get(c).cloned().unwrap_or_default()
        ),
        _ => format!("{title}. Heatmap with no data."),
    }
}

fn readout(p: &HeatmapChartProps, at: Option<(usize, usize)>) -> String {
    let fmt = |v: f64| format_amount(v, &p.chart.value_format, &p.chart.unit);
    let Some((r, c)) = at else {
        return p.labels.hint.clone();
    };
    let row = p.y.get(r).cloned().unwrap_or_default();
    let col = p.x.get(c).cloned().unwrap_or_default();
    let value = p.at(r, c).map_or_else(|| p.labels.no_data.clone(), fmt);
    let ra = p.mean((0..p.cols()).map(|k| p.at(r, k)));
    let ca = p.mean((0..p.rows()).map(|k| p.at(k, c)));
    let avg = |name: &str, v: Option<f64>| v.map(|v| format!(", {name} {}", fmt(v))).unwrap_or_default();
    format!(
        "{row}, {col}: {value}{}{}",
        avg(&p.labels.row_average, ra),
        avg(&p.labels.column_average, ca)
    )
}

/// The cells, crosshair and hatching as figures.
fn cells(t: &ChatcnTokens, p: &HeatmapChartProps, g: Geo, h: f32, at: Option<(usize, usize)>) -> Vec<gui::Figure> {
    let pal = chart_color(t, p.palette.max(1));
    let (lo, hi) = p.range().unwrap_or((0.0, 1.0));
    let mut out = Vec::new();
    if p.variant == HeatmapVariant::Isometric {
        return iso(t, p, g, h, at, pal, lo, hi);
    }
    if let Some((r, c)) = at {
        // The crosshair: the row and column lit behind the cells.
        let wide = g.cw * px32(fl(g.cols));
        out.push(fill(rounded(g.left, px32(fl(r)) * g.ch, wide, g.ch, 4.0), t.fill_hover));
        out.push(fill(
            rounded(g.left + px32(fl(c)) * g.cw, 0.0, g.cw, g.ch * px32(fl(g.rows)), 4.0),
            t.fill_hover,
        ));
    }
    for r in 0..g.rows {
        for c in 0..g.cols {
            let (x, y) = (g.left + px32(fl(c)) * g.cw, px32(fl(r)) * g.ch);
            match p.at(r, c) {
                Some(v) => {
                    let col = shade(t, pal, v, lo, hi);
                    if p.variant == HeatmapVariant::Dots {
                        let k = if hi > 0.0 { px32((v.max(0.0) / hi).sqrt()) } else { 0.0 };
                        let rad = (g.cw.min(g.ch) / 2.0 - 2.0).max(1.0) * k.max(0.08);
                        out.push(fill(gui::Path::circle(x + g.cw / 2.0, y + g.ch / 2.0, rad), col));
                    } else {
                        out.push(fill(rounded(x + 1.0, y + 1.0, g.cw - 2.0, g.ch - 2.0, 3.0), col));
                    }
                }
                None => {
                    // Hatched: never drawn as zero.
                    let (w, hh) = (g.cw - 2.0, g.ch - 2.0);
                    out.push(stroke(rounded(x + 1.0, y + 1.0, w, hh, 3.0), t.border, 1.0, None));
                    let mut path = gui::Path::builder();
                    let mut k = 4.0;
                    while k < w + hh {
                        let (x0, y0) = (x + 1.0 + (k - hh).max(0.0), y + 1.0 + hh.min(k));
                        let (x1, y1) = (x + 1.0 + k.min(w), y + 1.0 + (k - w).max(0.0));
                        path = path.move_to(x0, y0).line_to(x1, y1);
                        k += 5.0;
                    }
                    out.push(stroke(path, t.border, 1.0, None));
                }
            }
        }
    }
    if let Some((r, c)) = at {
        let (x, y) = (g.left + px32(fl(c)) * g.cw, px32(fl(r)) * g.ch);
        out.push(stroke(
            rounded(x + 0.5, y + 0.5, g.cw - 1.0, g.ch - 1.0, 3.5),
            t.fg,
            1.5,
            None,
        ));
    }
    out
}

/// The isometric city: a tilted floor, columns from the back corner to the front.
#[expect(clippy::too_many_arguments, reason = "one drawing pass over the chart's whole state")]
fn iso(
    t: &ChatcnTokens,
    p: &HeatmapChartProps,
    g: Geo,
    h: f32,
    at: Option<(usize, usize)>,
    pal: Color,
    lo: f64,
    hi: f64,
) -> Vec<gui::Figure> {
    let (rows, cols) = (px32(fl(g.rows.max(1))), px32(fl(g.cols.max(1))));
    let w = g.left + g.cw * cols;
    // Unit vectors along a column step and a row step, 30 degrees from the horizontal.
    let s = (w / (cols + rows)) / 0.866;
    let (ux, uy) = (0.866 * s, 0.5 * s);
    let rise = (h * 0.45).max(20.0);
    let ox = rows * ux;
    let oy = rise + 4.0;
    let pt = |r: f32, c: f32| (ox + (c - r) * ux, oy + (c + r) * uy);
    let mut out = Vec::new();
    let floor = gui::Path::builder();
    let (a, b, cc, d) = (pt(0.0, 0.0), pt(0.0, cols), pt(rows, cols), pt(rows, 0.0));
    out.push(fill(
        floor
            .move_to(a.0, a.1)
            .line_to(b.0, b.1)
            .line_to(cc.0, cc.1)
            .line_to(d.0, d.1)
            .close(),
        t.fill,
    ));
    for r in 0..g.rows {
        for c in 0..g.cols {
            let Some(v) = p.at(r, c) else { continue };
            let k = if hi > lo { px32((v - lo) / (hi - lo)) } else { 1.0 };
            let top = rise * k.clamp(0.0, 1.0) + 2.0;
            let lit = at.is_none_or(|(ar, ac)| ar == r || ac == c);
            let base = shade(t, pal, v, lo, hi);
            let col = if lit { base } else { base.mix_oklab(t.card, 0.7) };
            let (r0, c0) = (px32(fl(r)) + 0.08, px32(fl(c)) + 0.08);
            let (r1, c1) = (r0 + 0.84, c0 + 0.84);
            let q = |r: f32, c: f32, up: f32| {
                let (x, y) = pt(r, c);
                (x, y - up)
            };
            let face = |pts: [(f32, f32); 4], color: Color| {
                let [p0, p1, p2, p3] = pts;
                fill(
                    gui::Path::builder()
                        .move_to(p0.0, p0.1)
                        .line_to(p1.0, p1.1)
                        .line_to(p2.0, p2.1)
                        .line_to(p3.0, p3.1)
                        .close(),
                    color,
                )
            };
            // Left and right walls, then the roof.
            out.push(face(
                [q(r1, c0, 0.0), q(r1, c1, 0.0), q(r1, c1, top), q(r1, c0, top)],
                col.mix_oklab(t.fg, 0.18),
            ));
            out.push(face(
                [q(r0, c1, 0.0), q(r1, c1, 0.0), q(r1, c1, top), q(r0, c1, top)],
                col.mix_oklab(t.fg, 0.32),
            ));
            out.push(face(
                [q(r0, c0, top), q(r0, c1, top), q(r1, c1, top), q(r1, c0, top)],
                col,
            ));
        }
    }
    out
}

/// A heatmap of `props` (a value or a closure; every field may change while mounted).
pub fn heatmap_chart<M>(props: impl IntoValue<HeatmapChartProps, M>) -> Element {
    let source = Rc::new(props.into_value());
    once::component(move || {
        let c = use_chatcn();
        let src = source.clone();
        let data = Computed::new(move || crate::read(&src));
        let size = Signal::new((0.0_f32, 0.0_f32));
        let at: Signal<Option<(usize, usize)>> = Signal::new(None);
        let height = Computed::new(move || {
            let w = size.get().0;
            data.with(|p| p.chart.height.unwrap_or_else(|| default_height(p, w)))
        });
        let geo = Computed::new(move || {
            let (w, _) = size.get();
            data.with(|p| Geo::of(p, w, height.get()))
        });
        // A cell the data no longer has is dropped.
        let _ = gui::watch(
            move || data.with(|p| (p.rows(), p.cols())),
            move |&(r, k), _| {
                if at.get_untracked().is_some_and(|(ar, ac)| ar >= r || ac >= k) {
                    at.set(None);
                }
            },
        );
        let card = card_of(
            c,
            data,
            source,
            CardOf {
                name: names!("heatmap-chart"),
                height: 220.0,
                empty: |p| p.range().is_none(),
                headline: Rc::new(|_| None),
                readout: Rc::new(move || data.with(|p| readout(p, at.get()))),
                table: Rc::new(table),
            },
        );
        let legend = {
            let ramp = move || {
                data.with(|p| {
                    let pal = p.palette.max(1);
                    p.range().map_or_else(Vec::new, |(lo, hi)| {
                        vec![
                            (format_amount(lo, &p.chart.value_format, ""), Swatch::Ramp(pal, 0)),
                            (
                                format_amount(hi, &p.chart.value_format, &p.chart.unit),
                                Swatch::Ramp(pal, 100),
                            ),
                        ]
                    })
                })
            };
            legend(c, ramp, "")
        };
        chart_card(card, Some(legend), move || plot(data, geo, height, size, at))
    })
    .into_element()
}

/// The plot: cells as figures (or one GPU chunk when large), labels, crosshair, pointer and keys.
fn plot(
    data: Computed<HeatmapChartProps>,
    geo: Computed<Geo>,
    height: Computed<f32>,
    size: Signal<(f32, f32)>,
    at: Signal<Option<(usize, usize)>>,
) -> gui::Div {
    let c = use_chatcn();
    let big = Computed::new(move || data.with(|p| p.rows().saturating_mul(p.cols()) > CHUNKED));
    let figures = move || {
        canvas(move || {
            let t = c.get();
            let g = geo.get();
            let h = height.get();
            data.with(|p| cells(&t, p, g, h, at.get()))
        })
        .position(Position::Absolute)
        .left(0.0)
        .top(0.0)
        .size(pct(100.0))
        .pass_through()
    };
    // The ramp's ends: a new palette, scheme or range rebuilds the chunk's scale (values stream into it).
    let scale = move || {
        let t = c.get();
        data.with(|p| {
            let (lo, hi) = p.range().unwrap_or((0.0, 1.0));
            (p.palette.max(1), t.dark, px32(lo).to_bits(), px32(hi).to_bits())
        })
    };
    let chunk_of = move || {
        // One GPU data chunk of the whole grid: values in, the ramp's colours as the scale.
        let g = grid(0, 0, Vec::new());
        let load = move || {
            data.with(|p| {
                let vals: Vec<f32> = (0..p.rows())
                    .rev()
                    .flat_map(|r| (0..p.cols()).map(move |k| (r, k)))
                    .map(|(r, k)| p.at(r, k).map_or(f32::NAN, px32))
                    .collect();
                (
                    u32::try_from(p.cols()).unwrap_or(0),
                    u32::try_from(p.rows()).unwrap_or(0),
                    vals,
                )
            })
        };
        let (w, h, v) = gui::untracked(load);
        g.set(w, h, v);
        let _ = gui::watch(load, move |(w, h, v), _| g.set(*w, *h, v.clone()));
        // The scale's key (palette, scheme, range) remounts this branch when it changes.
        let t = gui::untracked(|| c.get());
        let (lo, hi) = gui::untracked(|| data.with(|p| p.range().unwrap_or((0.0, 1.0))));
        let pal = chart_color(&t, gui::untracked(|| data.with(|p| p.palette.max(1))));
        gpu_plot()
            .mark(heatmap(g).scale(t.card.mix_oklab(pal, 0.12), pal, px32(lo), px32(hi)))
            .build()
            .position(Position::Absolute)
            .left(move || geo.with(|g| g.left))
            .top(0.0)
            .right(0.0)
            .bottom(AXIS)
            .pass_through()
    };
    let chunk = move || dynamic_view(scale, move |_| chunk_of());
    let flat = move || data.with(|p| p.variant != HeatmapVariant::Isometric);
    let row_labels = each(
        move || if flat() { data.with(|p| p.y.clone()) } else { Vec::new() },
        Clone::clone,
        move |row| {
            label_at(
                move || 0.0,
                move || geo.with(|g| px32(fl(row.index())) * g.ch + g.ch / 2.0 - 8.0),
            )
            .text_size(12.0)
            .font_weight(move || {
                if at.get().is_some_and(|(r, _)| r == row.index()) {
                    600
                } else {
                    400
                }
            })
            .text_color(move || c.get().fg_muted)
            .child(text_bound(move || row.with_item(Clone::clone)))
        },
    );
    let col_labels = each(
        move || if flat() { data.with(|p| p.x.clone()) } else { Vec::new() },
        Clone::clone,
        move |row| {
            let every = move || {
                data.with(|p| {
                    p.x_label_every.unwrap_or_else(|| {
                        let longest = p.x.iter().map(|s| s.chars().count()).max().unwrap_or(1);
                        let need = px32(fl(longest)) * 7.0 + 8.0;
                        let have = geo.with(|g| g.cw).max(1.0);
                        #[expect(
                            clippy::cast_possible_truncation,
                            clippy::cast_sign_loss,
                            clippy::as_conversions,
                            reason = "a small positive ratio, ceiled"
                        )]
                        let n = (need / have).ceil().max(1.0) as usize;
                        n
                    })
                })
                .max(1)
            };
            let shown = move || row.index().is_multiple_of(every()) || at.get().is_some_and(|(_, k)| k == row.index());
            label_at(
                move || geo.with(|g| g.left + px32(fl(row.index())) * g.cw + g.cw / 2.0 - 20.0),
                move || height.get() - AXIS + 4.0,
            )
            .width(40.0)
            .text_align(TextAlign::Center)
            .text_size(11.0)
            .opacity(move || if shown() { 1.0 } else { 0.0 })
            .font_weight(move || {
                if at.get().is_some_and(|(_, k)| k == row.index()) {
                    600
                } else {
                    400
                }
            })
            .text_color(move || c.get().fg_muted)
            .child(text_bound(move || row.with_item(Clone::clone)))
        },
    );
    let values = show(
        move || flat() && !big.get() && geo.with(|g| g.cw >= 36.0 && g.ch >= 20.0),
        move || {
            each(
                move || {
                    data.with(|p| {
                        (0..p.rows())
                            .flat_map(|r| (0..p.cols()).map(move |k| (r, k)))
                            .filter(|&(r, k)| p.at(r, k).is_some())
                            .map(|(r, k)| (u32::try_from(r).unwrap_or(0), u32::try_from(k).unwrap_or(0)))
                            .collect()
                    })
                },
                |rk| *rk,
                move |row| {
                    let (r, k) = row.key();
                    let (r, k) = (usize::try_from(r).unwrap_or(0), usize::try_from(k).unwrap_or(0));
                    label_at(
                        move || geo.with(|g| g.left + px32(fl(k)) * g.cw),
                        move || geo.with(|g| px32(fl(r)) * g.ch + g.ch / 2.0 - 7.0),
                    )
                    .named("heatmap-chart-value")
                    .width(move || geo.with(|g| g.cw))
                    .text_align(TextAlign::Center)
                    .text_size(11.0)
                    .tabular_nums(true)
                    .text_color(move || {
                        let t = c.get();
                        let dark = data.with(|p| {
                            let (lo, hi) = p.range().unwrap_or((0.0, 1.0));
                            p.at(r, k).is_some_and(|v| hi > lo && (v - lo) / (hi - lo) > 0.55)
                        });
                        if dark { t.card } else { t.fg }
                    })
                    .child(text_bound(move || {
                        data.with(|p| p.at(r, k).map(super::parts::compact).unwrap_or_default())
                    }))
                },
            )
        },
    );
    let pointer = move |e: &gui::events::PointerEvent| {
        let hit = geo.with(|g| g.cell_at(e.x - e.bounds.x, e.y - e.bounds.y));
        if at.get_untracked() != hit {
            at.set(hit);
        }
    };
    let keys = move |e: &gui::KeyEvent| -> bool {
        let (rows, cols) = gui::untracked(|| data.with(|p| (p.rows(), p.cols())));
        if rows == 0 || cols == 0 {
            return false;
        }
        let start = gui::untracked(|| data.with(HeatmapChartProps::peak)).unwrap_or((0, 0));
        let cur = at.get_untracked();
        let (r, k) = cur.unwrap_or(start);
        let next = match &e.key {
            Key::Named(NamedKey::Escape) => {
                if cur.is_none() {
                    return false;
                }
                at.set(None);
                return true;
            }
            _ if cur.is_none()
                && matches!(
                    e.key,
                    Key::Named(NamedKey::ArrowUp | NamedKey::ArrowDown | NamedKey::ArrowLeft | NamedKey::ArrowRight)
                ) =>
            {
                (r, k)
            }
            Key::Named(NamedKey::ArrowUp) => (r.saturating_sub(1), k),
            Key::Named(NamedKey::ArrowDown) => (r.saturating_add(1).min(rows.saturating_sub(1)), k),
            Key::Named(NamedKey::ArrowLeft) => (r, k.saturating_sub(1)),
            Key::Named(NamedKey::ArrowRight) => (r, k.saturating_add(1).min(cols.saturating_sub(1))),
            Key::Named(NamedKey::Home) => (r, 0),
            Key::Named(NamedKey::End) => (r, cols.saturating_sub(1)),
            _ => return false,
        };
        at.set(Some(next));
        true
    };
    let i = Interaction::new();
    on_focus(i, move || {
        if at.get_untracked().is_none() {
            at.set(gui::untracked(|| data.with(HeatmapChartProps::peak)));
        }
    });
    super::parts::draw_in(
        plot_box("heatmap-chart-plot", c, size, move || data.with(summary), i)
            .height(move || height.get())
            .on_pointer_move(pointer)
            .on_hover(move |on| {
                if !on {
                    at.set(None);
                }
            })
            .on_key_down(keys)
            .child(show(move || big.get() && flat(), chunk).or_else(figures))
            .child(row_labels)
            .child(col_labels)
            .child(values),
        0.76,
    )
}
