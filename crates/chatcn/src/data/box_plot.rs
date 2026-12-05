//! Box plot: raw values per group become Tukey's box (quartiles, whiskers to the furthest value within one and a
//! half box lengths, rings for the rest). Rows run sideways so long names read in full; under 480 px each name sits
//! above its row. The Points view packs every value under its box without overlap; `Swarm` lays every value out as a
//! beeswarm (each dot takes the free spot nearest its row's centre line in value order, so the layout is the same
//! on every render) with the middle half and median in a slim bar under it. Groups over 400 values draw as a
//! deterministic strip. A reference runs a dashed amber line through every row. Arrows walk the groups.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Computed, Element, Role, Signal, Toggled, text_bound};

use super::histogram_chart::{quantile, sorted_values};
use super::parts::{
    CardOf, ChartCommon, Charted, TextTable, Walk, canvas, card_of, chart_card, chart_color, fill, fl, format_amount,
    label_at, on_focus, plot_box, px32, rounded, stroke,
};
use crate::theme::use_chatcn;

/// One group of values.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct BoxPlotGroup {
    /// Its name.
    pub label: String,
    /// Its raw values.
    pub values: Vec<f64>,
}

impl BoxPlotGroup {
    /// Group `label` of `values`.
    #[must_use]
    pub fn new(label: impl Into<String>, values: Vec<f64>) -> Self {
        Self {
            label: label.into(),
            values,
        }
    }
}

/// A line through every row.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct BoxPlotReference {
    /// Where.
    pub value: f64,
    /// Its name.
    pub label: Option<String>,
}

impl BoxPlotReference {
    /// A reference at `value` named `label`.
    #[must_use]
    pub fn new(value: f64, label: Option<String>) -> Self {
        Self { value, label }
    }
}

/// Row order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BoxPlotSort {
    /// As given.
    #[default]
    None,
    /// By median, lowest first.
    Ascending,
    /// By median, highest first.
    Descending,
}

/// How groups are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BoxPlotVariant {
    /// Boxes, with a switch to every point.
    #[default]
    Box,
    /// A beeswarm.
    Swarm,
}

/// The box variant's view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BoxPlotView {
    /// Boxes.
    #[default]
    Box,
    /// Every point under its box.
    Points,
}

/// A box plot's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct BoxPlotProps {
    /// The groups.
    pub groups: Vec<BoxPlotGroup>,
    /// A line through every row.
    pub reference: Option<BoxPlotReference>,
    /// Row order.
    pub sort: BoxPlotSort,
    /// How groups are drawn.
    pub variant: BoxPlotVariant,
    /// What a value is, for counts (`tickets`).
    pub noun: String,
    /// Caption and states.
    pub chart: ChartCommon,
}

impl BoxPlotProps {
    setters!(
        groups: Vec<BoxPlotGroup>,
        reference: Option<BoxPlotReference>,
        sort: BoxPlotSort,
        variant: BoxPlotVariant,
        noun: String,
    );
    common_setters!();
}

impl Charted for BoxPlotProps {
    fn chart(&self) -> &ChartCommon {
        &self.chart
    }
}

/// Tukey's five numbers of a group, and what lies outside the whiskers.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct BoxStats {
    /// The low whisker: the least value within 1.5 box lengths of the box.
    pub low: f64,
    /// The first quartile.
    pub q1: f64,
    /// The median.
    pub median: f64,
    /// The third quartile.
    pub q3: f64,
    /// The high whisker.
    pub high: f64,
    /// The values beyond the whiskers.
    pub outliers: Vec<f64>,
    /// How many values.
    pub n: usize,
}

/// The box of `values` (non-finite ones dropped), or none when there are none.
#[must_use]
pub fn box_stats(values: &[f64]) -> Option<BoxStats> {
    let s = sorted_values(values);
    let (q1, median, q3) = (quantile(&s, 0.25)?, quantile(&s, 0.5)?, quantile(&s, 0.75)?);
    let fence = 1.5 * (q3 - q1);
    let (lo_f, hi_f) = (q1 - fence, q3 + fence);
    let low = s.iter().copied().find(|v| *v >= lo_f).unwrap_or(q1);
    let high = s.iter().rev().copied().find(|v| *v <= hi_f).unwrap_or(q3);
    let outliers = s.iter().copied().filter(|v| *v < lo_f || *v > hi_f).collect();
    Some(BoxStats {
        low,
        q1,
        median,
        q3,
        high,
        outliers,
        n: s.len(),
    })
}

/// Beeswarm offsets: for `xs` (pixel positions, any order), the vertical offset of each dot of radius `r` that
/// takes the free spot nearest the centre line, placed in value order. Deterministic.
#[must_use]
pub fn swarm_offsets(xs: &[f32], r: f32) -> Vec<f32> {
    let mut order: Vec<usize> = (0..xs.len()).collect();
    order.sort_by(|a, b| xs.get(*a).unwrap_or(&0.0).total_cmp(xs.get(*b).unwrap_or(&0.0)));
    let mut out = vec![0.0_f32; xs.len()];
    let mut placed: Vec<(f32, f32)> = Vec::new();
    let d = 2.0 * r + 0.5;
    for i in order {
        let x = xs.get(i).copied().unwrap_or(0.0);
        // Only dots within one diameter in x can collide; placed is in x order, so scan back.
        let near: Vec<f32> = placed
            .iter()
            .rev()
            .take_while(|(px, _)| x - px < d)
            .map(|(_, py)| *py)
            .collect();
        let mut k = 0_u32;
        let y = loop {
            let step = f32::from(u16::try_from(k.div_ceil(2)).unwrap_or(u16::MAX)) * (r + 0.25);
            let y = if k % 2 == 1 { step } else { -step };
            let free = near.iter().all(|py| {
                let dx = placed.iter().rev().find(|(_, q)| q == py).map_or(d, |(px, _)| x - px);
                dx * dx + (y - py) * (y - py) >= d * d
            });
            if free || k > 400 {
                break y;
            }
            k = k.saturating_add(1);
        };
        if let Some(o) = out.get_mut(i) {
            *o = y;
        }
        placed.push((x, y));
    }
    out
}

/// A deterministic spread in `[-1, 1]` for value `i` of a strip (a hash, not a random draw).
fn strip(i: usize) -> f32 {
    let h = u32::try_from(i % 1_000_003).unwrap_or(0).wrapping_mul(2_654_435_761);
    f32::from(u16::try_from(h >> 16).unwrap_or(0)) / 32_767.5 - 1.0
}

/// The rows in order: group index and its box.
fn rows(p: &BoxPlotProps) -> Vec<(usize, BoxStats)> {
    let mut v: Vec<(usize, BoxStats)> = p
        .groups
        .iter()
        .enumerate()
        .filter_map(|(i, g)| Some((i, box_stats(&g.values)?)))
        .collect();
    match p.sort {
        BoxPlotSort::None => {}
        BoxPlotSort::Ascending => v.sort_by(|a, b| a.1.median.total_cmp(&b.1.median)),
        BoxPlotSort::Descending => v.sort_by(|a, b| b.1.median.total_cmp(&a.1.median)),
    }
    v
}

fn fmt(p: &BoxPlotProps, v: f64) -> String {
    format_amount(v, &p.chart.value_format, &p.chart.unit)
}

fn table(p: &BoxPlotProps) -> TextTable {
    TextTable {
        head: ["Group", "Low", "Q1", "Median", "Q3", "High", "Count", "Outliers"]
            .map(String::from)
            .to_vec(),
        end: vec![false, true, true, true, true, true, true, true],
        rows: rows(p)
            .into_iter()
            .map(|(i, s)| {
                vec![
                    p.groups.get(i).map(|g| g.label.clone()).unwrap_or_default(),
                    fmt(p, s.low),
                    fmt(p, s.q1),
                    fmt(p, s.median),
                    fmt(p, s.q3),
                    fmt(p, s.high),
                    s.n.to_string(),
                    s.outliers.len().to_string(),
                ]
            })
            .collect(),
    }
}

/// A box plot being built.
#[must_use = "a chart does nothing until placed"]
pub struct BoxPlot {
    props: Rc<gui::value::Value<BoxPlotProps>>,
    view: Bind<BoxPlotView>,
}

/// The box plot of `props` (a value or a closure; every field may change while mounted).
pub fn box_plot<M>(props: impl IntoValue<BoxPlotProps, M>) -> BoxPlot {
    BoxPlot {
        props: Rc::new(props.into_value()),
        view: Bind::default_value(BoxPlotView::Box),
    }
}

impl BoxPlot {
    /// The view is the caller's.
    pub fn view(mut self, m: impl Into<gui::Model<BoxPlotView>>) -> Self {
        self.view = self.view.with_model(m);
        self
    }

    /// The view at the start.
    pub fn default_view(mut self, v: BoxPlotView) -> Self {
        self.view = self.view.with_default(v);
        self
    }
}

const LABEL: f32 = 120.0;

impl IntoElement for BoxPlot {
    fn into_element(self) -> Element {
        let source = self.props;
        let bind = self.view;
        once::component(move || {
            let c = use_chatcn();
            let src = source.clone();
            let data = Computed::new(move || crate::read(&src));
            let view = once::use_model(bind);
            let stats = Computed::new(move || Rc::new(data.with(rows)));
            let size = Signal::new((0.0_f32, 0.0_f32));
            let walk = Walk::new();
            let at = walk.active;
            let _ = gui::watch(
                move || stats.with(|s| s.len()),
                move |&n, _| {
                    if at.get_untracked().is_some_and(|i| i >= n) {
                        at.set(None);
                    }
                },
            );
            let readout = move || {
                data.with(|p| {
                    stats.with(|s| match at.get().and_then(|i| s.get(i)) {
                        Some((g, b)) => format!(
                            "{}: median {}, middle half {} to {}, whiskers {} to {}, {} {}, {} outliers",
                            p.groups.get(*g).map(|g| g.label.clone()).unwrap_or_default(),
                            fmt(p, b.median),
                            fmt(p, b.q1),
                            fmt(p, b.q3),
                            fmt(p, b.low),
                            fmt(p, b.high),
                            b.n,
                            if p.noun.is_empty() { "values" } else { &p.noun },
                            b.outliers.len()
                        ),
                        None if p.variant == BoxPlotVariant::Swarm => {
                            "Each dot is one value; the bar under it is the middle half and the median".to_owned()
                        }
                        None => "The box is the middle half, the line the median, rings the outliers".to_owned(),
                    })
                })
            };
            let card = card_of(
                c,
                data,
                source,
                CardOf {
                    name: names!("box-plot"),
                    height: 200.0,
                    empty: |p| p.groups.iter().all(|g| g.values.iter().all(|v| !v.is_finite())),
                    headline: Rc::new(|_| None),
                    readout: Rc::new(readout),
                    table: Rc::new(table),
                },
            );
            let switch = show(
                move || data.with(|p| p.variant == BoxPlotVariant::Box),
                move || {
                    let i = Interaction::new();
                    let on = move || view.get() == Some(BoxPlotView::Points);
                    gui::div()
                        .named("box-plot-view")
                        .interaction(i)
                        .role(Role::Switch)
                        .focusable()
                        .aria_label("Every point")
                        .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .text_size(12.0)
                        .cursor(Cursor::Pointer)
                        .text_color(move || c.get().fg_muted)
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| {
                            let next = if view.get_untracked() == Some(BoxPlotView::Points) {
                                BoxPlotView::Box
                            } else {
                                BoxPlotView::Points
                            };
                            view.set(next);
                        })
                        .child(
                            gui::div()
                                .width(26.0)
                                .height(16.0)
                                .radius(8.0)
                                .padding(2.0)
                                .background(move || if on() { c.get().primary } else { c.get().fill_active })
                                .child(
                                    gui::div()
                                        .size(12.0)
                                        .radius(6.0)
                                        .margin_left(move || if on() { 10.0 } else { 0.0 })
                                        .background(move || c.get().card),
                                ),
                        )
                        .child(gui::text("Every point"))
                },
            );
            chart_card(card, Some(gui::div().child(switch)), move || {
                plot(data, stats, view, size, walk)
            })
        })
        .into_element()
    }
}

fn plot(
    data: Computed<BoxPlotProps>,
    stats: Computed<Rc<Vec<(usize, BoxStats)>>>,
    view: once::UseModel<BoxPlotView>,
    size: Signal<(f32, f32)>,
    walk: Walk,
) -> gui::Div {
    let c = use_chatcn();
    let at = walk.active;
    let narrow = move || size.get().0 < 480.0;
    let swarm = move || data.with(|p| p.variant == BoxPlotVariant::Swarm);
    let points = move || swarm() || view.get() == Some(BoxPlotView::Points);
    let row_h = move || if points() { 56.0 } else { 36.0 } + if narrow() { 18.0 } else { 0.0 };
    let left = move || if narrow() { 0.0 } else { LABEL };
    let scale = Computed::new(move || {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        data.with(|p| {
            for g in &p.groups {
                for v in g.values.iter().filter(|v| v.is_finite()) {
                    lo = lo.min(*v);
                    hi = hi.max(*v);
                }
            }
            if let Some(r) = &p.reference {
                lo = lo.min(r.value);
                hi = hi.max(r.value);
            }
        });
        if lo > hi { (0.0, 1.0) } else { (lo, hi.max(lo + 1e-9)) }
    });
    let figs = canvas(move || {
        let t = c.get();
        let (w, _) = size.get();
        let (l, rh, top_pad) = (left(), row_h(), if narrow() { 18.0 } else { 0.0 });
        let pw = (w - l - 8.0).max(1.0);
        let (lo, hi) = scale.get();
        let x = |v: f64| l + px32((v - lo) / (hi - lo)) * pw;
        let mut out = Vec::new();
        let a = at.get();
        let pts = points();
        let sw = swarm();
        data.with(|p| {
            stats.with(|s| {
                for (row, (g, b)) in s.iter().enumerate() {
                    let y0 = px32(fl(row)) * rh + top_pad;
                    let mid = y0 + (rh - top_pad) / 2.0;
                    let col = chart_color(&t, 1);
                    let dim = a.is_some_and(|a| a != row);
                    let tint = |k: f32| {
                        let c0 = t.card.mix_oklab(col, k);
                        if dim { c0.mix_oklab(t.card, 0.5) } else { c0 }
                    };
                    if a == Some(row) {
                        out.push(fill(rounded(l - 4.0, y0, pw + 8.0, rh - top_pad, 6.0), t.fill_hover));
                    }
                    if pts {
                        let vals = sorted_values(&p.groups.get(*g).map(|g| g.values.clone()).unwrap_or_default());
                        let xs: Vec<f32> = vals.iter().map(|v| x(*v)).collect();
                        let r = 2.5;
                        let offs = if vals.len() > 400 {
                            (0..vals.len()).map(|i| strip(i) * (rh - top_pad) * 0.3).collect()
                        } else {
                            swarm_offsets(&xs, r)
                        };
                        let limit = (rh - top_pad) / 2.0 - r - if sw { 8.0 } else { 2.0 };
                        let base = if sw { mid - 4.0 } else { mid };
                        for (xi, o) in xs.iter().zip(offs) {
                            out.push(fill(
                                gui::Path::circle(*xi, base + o.clamp(-limit, limit), r),
                                tint(0.75),
                            ));
                        }
                    }
                    if sw {
                        // The slim bar under the swarm: middle half and median.
                        let yb = y0 + rh - 8.0;
                        out.push(fill(
                            rounded(x(b.q1), yb, (x(b.q3) - x(b.q1)).max(2.0), 4.0, 2.0),
                            tint(0.6),
                        ));
                        out.push(fill(gui::Path::rect(x(b.median) - 1.0, yb - 2.0, 2.0, 8.0), t.fg));
                    } else {
                        let bh = (rh - top_pad) * if pts { 0.3 } else { 0.55 };
                        let by = mid - bh / 2.0;
                        let whisk = gui::Path::builder()
                            .move_to(x(b.low), mid)
                            .line_to(x(b.q1), mid)
                            .move_to(x(b.q3), mid)
                            .line_to(x(b.high), mid)
                            .move_to(x(b.low), mid - bh / 4.0)
                            .line_to(x(b.low), mid + bh / 4.0)
                            .move_to(x(b.high), mid - bh / 4.0)
                            .line_to(x(b.high), mid + bh / 4.0);
                        out.push(stroke(whisk, if dim { t.fg_subtle } else { t.fg_muted }, 1.25, None));
                        out.push(fill(
                            rounded(x(b.q1), by, (x(b.q3) - x(b.q1)).max(2.0), bh, 4.0),
                            tint(if pts { 0.3 } else { 0.45 }),
                        ));
                        out.push(fill(
                            gui::Path::rect(x(b.median) - 1.0, by, 2.0, bh),
                            if dim { t.fg_muted } else { t.fg },
                        ));
                        if !pts {
                            for o in &b.outliers {
                                out.push(stroke(gui::Path::circle(x(*o), mid, 3.0), t.fg_muted, 1.25, None));
                            }
                        }
                    }
                }
                if let Some(r) = &p.reference {
                    let xr = x(r.value);
                    let h = px32(fl(s.len())) * rh;
                    out.push(stroke(
                        gui::Path::builder().move_to(xr, 0.0).line_to(xr, h),
                        t.status.amber.fg,
                        1.5,
                        Some(&[4.0, 3.0]),
                    ));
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
    let names = each(
        move || stats.with(|s| s.iter().map(|(g, _)| *g).collect::<Vec<usize>>()),
        |g| *g,
        move |row| {
            let g = row.key();
            label_at(
                move || 0.0,
                move || px32(fl(row.index())) * row_h() + if narrow() { 0.0 } else { row_h() / 2.0 - 9.0 },
            )
            .named("box-plot-group")
            .width(move || if narrow() { size.get().0 } else { LABEL - 12.0 })
            .text_size(12.0)
            .font_weight(500)
            .line_clamp(1)
            .text_color(move || c.get().fg)
            .child(text_bound(move || {
                data.with(|p| p.groups.get(g).map(|g| g.label.clone()).unwrap_or_default())
            }))
        },
    );
    let refpill = show(
        move || data.with(|p| p.reference.as_ref().is_some_and(|r| r.label.is_some())),
        move || {
            label_at(
                move || {
                    let (lo, hi) = scale.get();
                    let l = left();
                    let pw = (size.get().0 - l - 8.0).max(1.0);
                    let v = data.with(|p| p.reference.as_ref().map_or(lo, |r| r.value));
                    l + px32((v - lo) / (hi - lo)) * pw + 4.0
                },
                move || -20.0,
            )
            .named("box-plot-reference")
            .padding_x(6.0)
            .height(18.0)
            .radius(9.0)
            .text_size(11.0)
            .background(move || c.get().status.amber.bg)
            .text_color(move || c.get().status.amber.fg)
            .child(text_bound(move || {
                data.with(|p| p.reference.as_ref().and_then(|r| r.label.clone()).unwrap_or_default())
            }))
        },
    );
    let i = Interaction::new();
    on_focus(i, move || {
        if at.get_untracked().is_none() && stats.with(|s| !s.is_empty()) {
            at.set(Some(0));
        }
    });
    super::parts::draw_in(
        plot_box(
            "box-plot-plot",
            c,
            size,
            move || {
                data.with(|p| {
                    stats.with(|s| {
                        let lowest = s.iter().min_by(|a, b| a.1.median.total_cmp(&b.1.median));
                        let highest = s.iter().max_by(|a, b| a.1.median.total_cmp(&b.1.median));
                        let name = |g: usize| p.groups.get(g).map(|g| g.label.clone()).unwrap_or_default();
                        match (lowest, highest) {
                            (Some(l), Some(h)) => format!(
                                "{}. Box plot of {} groups; lowest median {} at {}, highest {} at {}.",
                                if p.chart.title.is_empty() {
                                    "Box plot"
                                } else {
                                    &p.chart.title
                                },
                                s.len(),
                                name(l.0),
                                fmt(p, l.1.median),
                                name(h.0),
                                fmt(p, h.1.median)
                            ),
                            _ => "Box plot with no data.".to_owned(),
                        }
                    })
                })
            },
            i,
        )
        .margin_top(move || {
            if data.with(|p| p.reference.as_ref().is_some_and(|r| r.label.is_some())) {
                22.0
            } else {
                0.0
            }
        })
        .height(move || {
            data.with(|p| p.chart.height)
                .unwrap_or_else(|| px32(fl(stats.with(|s| s.len()).max(1))) * row_h())
        })
        .on_pointer_move(move |e| {
            let y = e.y - e.bounds.y;
            let n = stats.with(|s| s.len());
            let h = super::parts::slot(y, px32(fl(n)) * row_h(), n);
            if at.get_untracked() != h {
                at.set(h);
            }
        })
        .on_hover(move |on| {
            if !on {
                at.set(None);
            }
        })
        .on_key_down(move |e| walk.key(e, stats.with(|s| s.len()), 0))
        .child(figs)
        .child(names)
        .child(refpill),
        0.76,
    )
}
