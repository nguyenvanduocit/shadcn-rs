//! Funnel chart: by default one centred shape, a flat band per step as wide as its share of the first, an S curve
//! narrowing into the next and a hairline seam between them. The drop between two steps sits on a chip at their
//! seam; the biggest drop turns red with a falling arrow and its name. The headline is the share that makes it
//! through and, with `previous`, its change in points; last period is a dashed ghost around the shape. `Bars` draws
//! a rounded bar per step with a ribbon to the next; `Compact` lays the shape left to right in about 100 px. Arrows
//! walk the steps, Home/End go to the ends.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, Signal, icon, text_bound};

use super::parts::{
    CardOf, ChartCommon, Charted, TextTable, Walk, canvas, card_of, chart_card, chart_color, fill, fl, format_amount,
    format_share, label_at, on_focus, plot_box, px32, rounded, stroke,
};
use crate::theme::use_chatcn;

/// One step.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct FunnelStep {
    /// Its name.
    pub label: String,
    /// How many reached it.
    pub value: f64,
    /// How many reached it last period.
    pub previous: Option<f64>,
}

impl FunnelStep {
    /// Step `label` reached by `value`.
    #[must_use]
    pub fn new(label: impl Into<String>, value: f64) -> Self {
        Self {
            label: label.into(),
            value,
            previous: None,
        }
    }

    setters!(previous: Option<f64>);
}

/// How the funnel is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FunnelVariant {
    /// One tapered shape.
    #[default]
    Bands,
    /// A rounded bar per step with ribbons.
    Bars,
    /// A short strip, left to right, for a card.
    Compact,
}

/// A funnel's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct FunnelChartProps {
    /// The steps, first first.
    pub steps: Vec<FunnelStep>,
    /// How it is drawn.
    pub variant: FunnelVariant,
    /// Caption and states.
    pub chart: ChartCommon,
}

impl FunnelChartProps {
    setters!(steps: Vec<FunnelStep>, variant: FunnelVariant);
    common_setters!();

    fn first(&self) -> f64 {
        self.steps.first().map_or(0.0, |s| s.value.max(0.0))
    }

    /// The drop into step `i` from the one before, as a share of the one before.
    #[must_use]
    pub fn drop_into(&self, i: usize) -> Option<f64> {
        let (a, b) = (self.steps.get(i.checked_sub(1)?)?, self.steps.get(i)?);
        (a.value > 0.0).then(|| (a.value - b.value) / a.value)
    }

    /// The step whose drop is biggest.
    #[must_use]
    pub fn biggest_drop(&self) -> Option<usize> {
        (1..self.steps.len())
            .filter_map(|i| Some((i, self.drop_into(i)?)))
            .filter(|(_, d)| *d > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// The share that makes it through, now and last period.
    #[must_use]
    pub fn through(&self) -> (Option<f64>, Option<f64>) {
        let (first, last) = (self.steps.first(), self.steps.last());
        let now = first
            .zip(last)
            .and_then(|(a, b)| (a.value > 0.0).then(|| b.value / a.value));
        let before = first
            .zip(last)
            .and_then(|(a, b)| Some((a.previous?, b.previous?)))
            .and_then(|(a, b)| (a > 0.0).then(|| b / a));
        (now, before)
    }
}

impl Charted for FunnelChartProps {
    fn chart(&self) -> &ChartCommon {
        &self.chart
    }
}

fn drop_words(d: f64) -> String {
    if d >= 0.0 {
        format!("-{}", format_share(d, 1.0))
    } else {
        format!("+{}", format_share(-d, 1.0))
    }
}

fn table(p: &FunnelChartProps) -> TextTable {
    TextTable {
        head: vec![
            "Step".into(),
            "Count".into(),
            "Share".into(),
            "Drop".into(),
            "Last period".into(),
        ],
        end: vec![false, true, true, true, true],
        rows: p
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| {
                vec![
                    s.label.clone(),
                    format_amount(s.value, &p.chart.value_format, &p.chart.unit),
                    format_share(s.value, p.first()),
                    p.drop_into(i).map(drop_words).unwrap_or_default(),
                    s.previous
                        .map(|v| format_amount(v, &p.chart.value_format, &p.chart.unit))
                        .unwrap_or_default(),
                ]
            })
            .collect(),
    }
}

fn summary(p: &FunnelChartProps) -> String {
    let rate = p
        .through()
        .0
        .map_or_else(String::new, |r| format!("{} make it through", format_share(r, 1.0)));
    let worst = p.biggest_drop().and_then(|i| {
        let s = p.steps.get(i)?;
        Some(format!(
            "; the biggest drop is into {}, {}",
            s.label,
            drop_words(p.drop_into(i)?)
        ))
    });
    format!(
        "{}. Funnel of {} steps: {rate}{}.",
        if p.chart.title.is_empty() {
            "Funnel"
        } else {
            &p.chart.title
        },
        p.steps.len(),
        worst.unwrap_or_default()
    )
}

fn readout(p: &FunnelChartProps, at: Option<usize>) -> String {
    let Some(s) = at.and_then(|i| p.steps.get(i)) else {
        return "Point at a step".to_owned();
    };
    let i = at.unwrap_or(0);
    let mut out = format!(
        "{}: {}, {} of the first",
        s.label,
        format_amount(s.value, &p.chart.value_format, &p.chart.unit),
        format_share(s.value, p.first())
    );
    if let Some(d) = p.drop_into(i) {
        out.push_str(&format!(", {} from the step before", drop_words(d)));
    }
    if let Some(prev) = s.previous {
        out.push_str(&format!(
            ", last period {}",
            format_amount(prev, &p.chart.value_format, &p.chart.unit)
        ));
    }
    out
}

/// The label column's share of the width in the vertical variants.
const LABELS: f32 = 0.34;
const ROW: f32 = 52.0;

fn height_of(p: &FunnelChartProps) -> f32 {
    match p.variant {
        FunnelVariant::Compact => 112.0,
        _ => ROW * px32(fl(p.steps.len().max(1))),
    }
}

/// Which step is under `(x, y)` in a plot `w` wide.
fn hit(p: &FunnelChartProps, w: f32, x: f32, y: f32) -> Option<usize> {
    let n = p.steps.len();
    match p.variant {
        FunnelVariant::Compact => super::parts::slot(x, w, n),
        _ => super::parts::slot(y, ROW * px32(fl(n)), n),
    }
}

fn figures(t: &crate::ChatcnTokens, p: &FunnelChartProps, w: f32, at: Option<usize>) -> Vec<gui::Figure> {
    let mut out = Vec::new();
    let n = p.steps.len();
    let first = p.first();
    if n == 0 || first <= 0.0 {
        return out;
    }
    let pal = chart_color(t, 1);
    let share = |v: f64| px32((v.max(0.0) / first).min(1.0));
    let prev_first = p.steps.first().and_then(|s| s.previous).unwrap_or(0.0);
    let color = |i: usize| {
        let fade = 1.0 - 0.45 * px32(fl(i)) / px32(fl(n.max(2).saturating_sub(1)));
        let c = t.card.mix_oklab(pal, 0.85 * fade);
        if at.is_some_and(|a| a != i) {
            c.mix_oklab(t.card, 0.5)
        } else {
            c
        }
    };
    match p.variant {
        FunnelVariant::Bands => {
            let left = w * LABELS;
            let room = w - left;
            let mid = left + room / 2.0;
            for (i, s) in p.steps.iter().enumerate() {
                let y = px32(fl(i)) * ROW;
                let half = room * share(s.value) / 2.0;
                let next = p
                    .steps
                    .get(i.saturating_add(1))
                    .map_or(half, |s| room * share(s.value) / 2.0);
                let band = ROW * 0.55;
                let path = gui::Path::builder()
                    .move_to(mid - half, y)
                    .line_to(mid + half, y)
                    .line_to(mid + half, y + band)
                    .cubic_to(
                        mid + half,
                        y + ROW * 0.8,
                        mid + next,
                        y + ROW * 0.75,
                        mid + next,
                        y + ROW,
                    )
                    .line_to(mid - next, y + ROW)
                    .cubic_to(
                        mid - next,
                        y + ROW * 0.75,
                        mid - half,
                        y + ROW * 0.8,
                        mid - half,
                        y + band,
                    )
                    .close();
                out.push(fill(path, color(i)));
                if i > 0 {
                    out.push(stroke(
                        gui::Path::builder().move_to(mid - half, y).line_to(mid + half, y),
                        t.card,
                        1.0,
                        None,
                    ));
                }
                if let (Some(prev), true) = (s.previous, prev_first > 0.0) {
                    let ph = room * px32((prev / prev_first).clamp(0.0, 1.0)) / 2.0;
                    out.push(stroke(
                        rounded(mid - ph, y + 1.0, ph * 2.0, band - 2.0, 3.0),
                        t.fg_subtle,
                        1.0,
                        Some(&[3.0, 3.0]),
                    ));
                }
            }
        }
        FunnelVariant::Bars => {
            let left = w * LABELS;
            let room = w - left;
            for (i, s) in p.steps.iter().enumerate() {
                let y = px32(fl(i)) * ROW + 8.0;
                let bw = room * share(s.value);
                let bh = ROW * 0.5;
                if let Some(next) = p.steps.get(i.saturating_add(1)) {
                    let nw = room * share(next.value);
                    out.push(fill(
                        gui::Path::builder()
                            .move_to(left, y + bh)
                            .line_to(left + bw, y + bh)
                            .cubic_to(left + bw, y + ROW * 0.75, left + nw, y + ROW * 0.75, left + nw, y + ROW)
                            .line_to(left, y + ROW)
                            .close(),
                        color(i).opacity(0.35),
                    ));
                }
                out.push(fill(rounded(left, y, bw.max(2.0), bh, 6.0), color(i)));
                if let (Some(prev), true) = (s.previous, prev_first > 0.0) {
                    let pw = room * px32((prev / first).clamp(0.0, 1.0));
                    out.push(stroke(
                        rounded(left, y, pw.max(2.0), bh, 6.0),
                        t.fg_subtle,
                        1.0,
                        Some(&[3.0, 3.0]),
                    ));
                }
            }
        }
        FunnelVariant::Compact => {
            let cw = w / px32(fl(n));
            let h = 56.0;
            let mid = h / 2.0 + 4.0;
            for (i, s) in p.steps.iter().enumerate() {
                let x = px32(fl(i)) * cw;
                let half = h * share(s.value) / 2.0;
                let next = p
                    .steps
                    .get(i.saturating_add(1))
                    .map_or(half, |s| h * share(s.value) / 2.0);
                let path = gui::Path::builder()
                    .move_to(x, mid - half)
                    .line_to(x + cw * 0.55, mid - half)
                    .cubic_to(x + cw * 0.8, mid - half, x + cw * 0.75, mid - next, x + cw, mid - next)
                    .line_to(x + cw, mid + next)
                    .cubic_to(
                        x + cw * 0.75,
                        mid + next,
                        x + cw * 0.8,
                        mid + half,
                        x + cw * 0.55,
                        mid + half,
                    )
                    .line_to(x, mid + half)
                    .close();
                out.push(fill(path, color(i)));
            }
        }
    }
    out
}

/// A funnel of `props` (a value or a closure; every field may change while mounted).
pub fn funnel_chart<M>(props: impl IntoValue<FunnelChartProps, M>) -> Element {
    let source = Rc::new(props.into_value());
    once::component(move || {
        let c = use_chatcn();
        let src = source.clone();
        let data = Computed::new(move || crate::read(&src));
        let size = Signal::new((0.0_f32, 0.0_f32));
        let walk = Walk::new();
        let at = walk.active;
        let _ = gui::watch(
            move || data.with(|p| p.steps.len()),
            move |&n, _| {
                if at.get_untracked().is_some_and(|a| a >= n) {
                    at.set(None);
                }
            },
        );
        let card = card_of(
            c,
            data,
            source,
            CardOf {
                name: names!("funnel-chart"),
                height: 240.0,
                empty: |p| p.steps.is_empty() || p.first() <= 0.0,
                headline: Rc::new(|p| {
                    let (now, before) = p.through();
                    let now = now?;
                    let change = before.map(|b| {
                        let d = (now - b) * 100.0;
                        format!(" {}{:.1} pts on last period", if d >= 0.0 { "+" } else { "-" }, d.abs())
                    });
                    Some((
                        format_share(now, 1.0),
                        format!("make it through{}", change.unwrap_or_default()),
                    ))
                }),
                readout: Rc::new(move || data.with(|p| readout(p, at.get()))),
                table: Rc::new(table),
            },
        );
        chart_card(card, None, move || plot(data, size, walk))
    })
    .into_element()
}

fn plot(data: Computed<FunnelChartProps>, size: Signal<(f32, f32)>, walk: Walk) -> gui::Div {
    let c = use_chatcn();
    let at = walk.active;
    let compact = move || data.with(|p| p.variant == FunnelVariant::Compact);
    let figs = canvas(move || {
        let t = c.get();
        let w = size.get().0;
        data.with(|p| figures(&t, p, w, at.get()))
    })
    .position(Position::Absolute)
    .left(0.0)
    .top(0.0)
    .size(pct(100.0))
    .pass_through();
    let labels = each(
        move || data.with(|p| (0..p.steps.len()).collect::<Vec<usize>>()),
        |i| *i,
        move |row| {
            let i = row.key();
            let step = move || data.with(|p| p.steps.get(i).cloned().unwrap_or_default());
            let step = Rc::new(step);
            let (s1, s2) = (step.clone(), step);
            label_at(
                move || {
                    if compact() {
                        let n = data.with(|p| p.steps.len()).max(1);
                        size.get().0 / px32(fl(n)) * px32(fl(i))
                    } else {
                        0.0
                    }
                },
                move || if compact() { 66.0 } else { px32(fl(i)) * ROW + 6.0 },
            )
            .named("funnel-chart-step")
            .width(move || {
                let w = size.get().0;
                if compact() {
                    w / px32(fl(data.with(|p| p.steps.len()).max(1))) - 6.0
                } else {
                    w * LABELS - 12.0
                }
            })
            .overflow(Overflow::Hidden)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .text_size(12.0)
            .opacity(move || if at.get().is_some_and(|a| a != i) { 0.5 } else { 1.0 })
            .child(
                text_bound(move || s1().label)
                    .font_weight(500)
                    .line_clamp(1)
                    .text_color(move || c.get().fg),
            )
            .child(
                text_bound(move || {
                    data.with(|p| {
                        let s = s2();
                        if p.variant == FunnelVariant::Compact {
                            format_share(s.value, p.first())
                        } else {
                            format!(
                                "{} · {}",
                                format_amount(s.value, &p.chart.value_format, &p.chart.unit),
                                format_share(s.value, p.first())
                            )
                        }
                    })
                })
                .tabular_nums(true)
                .text_color(move || c.get().fg_muted),
            )
        },
    );
    // Drop chips at the seams; the biggest drop is red with a falling arrow and its name.
    let chips = each(
        move || {
            if compact() {
                Vec::new()
            } else {
                data.with(|p| (1..p.steps.len()).collect::<Vec<usize>>())
            }
        },
        |i| *i,
        move |row| {
            let i = row.key();
            let worst = move || data.with(|p| p.biggest_drop() == Some(i));
            label_at(move || size.get().0 - 4.0 - 120.0, move || px32(fl(i)) * ROW - 10.0)
                .named("funnel-chart-drop")
                .width(120.0)
                .display(Display::Flex)
                .justify_content(Justify::End)
                .child(
                    gui::div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .padding_x(6.0)
                        .height(20.0)
                        .radius(10.0)
                        .text_size(11.0)
                        .tabular_nums(true)
                        .icon_size(12.0)
                        .border(1.0)
                        .border_color(move || {
                            if worst() {
                                c.get().status.red.border
                            } else {
                                c.get().border
                            }
                        })
                        .background(move || if worst() { c.get().status.red.bg } else { c.get().card })
                        .text_color(move || {
                            if worst() {
                                c.get().status.red.fg
                            } else {
                                c.get().fg_muted
                            }
                        })
                        .child(show(worst, || icon(crate::icons::trending_down()).aria_hidden(true)))
                        .child(text_bound(move || {
                            data.with(|p| {
                                let d = p.drop_into(i).map(drop_words).unwrap_or_default();
                                if p.biggest_drop() == Some(i) {
                                    format!("{d} biggest drop")
                                } else {
                                    d
                                }
                            })
                        })),
                )
        },
    );
    let i = Interaction::new();
    on_focus(i, move || {
        if at.get_untracked().is_none() && gui::untracked(|| data.with(|p| !p.steps.is_empty())) {
            at.set(Some(0));
        }
    });
    super::parts::draw_in(
        plot_box("funnel-chart-plot", c, size, move || data.with(summary), i)
            .height(move || data.with(|p| p.chart.height.unwrap_or_else(|| height_of(p))))
            .on_pointer_move(move |e| {
                let h = data.with(|p| hit(p, e.bounds.width, e.x - e.bounds.x, e.y - e.bounds.y));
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
                let n = gui::untracked(|| data.with(|p| p.steps.len()));
                walk.key(e, n, 0)
            })
            .child(figs)
            .child(labels)
            .child(chips),
        0.76,
    )
}
