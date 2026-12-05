//! Sankey chart: where things flow, step by step. Steps sit in columns by their longest path from a source, so
//! every flow runs left to right; ribbons stack in the order of the step at their other end so they cross little.
//! Each step takes a palette colour in reading order unless it has its own colour or a tone, and each ribbon blends
//! from the step it leaves to the step it reaches. Pointing at a step lights every flow on a path through it,
//! upstream and down; pointing at a ribbon reads its amount, its share of its source and of everything. The plot
//! keeps 520 px and scrolls sideways below that. Tab focuses the chart; Up/Down walk a column, Left/Right go to the
//! nearest step in the next column, Escape clears.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gui::component::{each, once};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Color, Computed, Element, Key, NamedKey, Signal, text_bound};

use super::parts::{
    CardOf, ChartCommon, Charted, DataTone, Swatch, TextTable, canvas, card_of, chart_card, chart_color, fill_across,
    fl, format_amount, format_share, label_at, legend, plot_box, px32, rounded, tone_color,
};
use crate::theme::{ChatcnTokens, use_chatcn};

/// A step.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SankeyNode {
    /// Unique among the steps.
    pub id: String,
    /// Its name.
    pub label: String,
    /// Its own colour, over the palette.
    pub color: Option<Color>,
    /// What it means, over the palette.
    pub tone: Option<DataTone>,
}

impl SankeyNode {
    /// Step `id` named `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    setters!(color: Option<Color>, tone: Option<DataTone>);
}

/// A flow from one step to another.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SankeyLink {
    /// The step it leaves.
    pub source: String,
    /// The step it reaches.
    pub target: String,
    /// How much flows.
    pub value: f64,
}

impl SankeyLink {
    /// `value` from `source` to `target`.
    #[must_use]
    pub fn new(source: impl Into<String>, target: impl Into<String>, value: f64) -> Self {
        Self {
            source: source.into(),
            target: target.into(),
            value,
        }
    }
}

/// How ribbons take colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SankeyLinkColor {
    /// From the source's colour to the target's.
    #[default]
    Gradient,
    /// The source's.
    Source,
    /// The target's.
    Target,
}

/// What follows each step's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SankeyNodeValue {
    /// Its amount.
    #[default]
    Value,
    /// Its share of its column.
    Share,
    /// Nothing.
    None,
}

/// When lit ribbons show their direction with a dotted centre line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SankeyFlow {
    /// While something is pointed at.
    #[default]
    Hover,
    /// On every ribbon.
    Always,
    /// Never.
    Off,
}

/// The words a Sankey chart says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SankeyChartLabels {
    /// The readout before anything is pointed at.
    pub hint: String,
    /// The table's headers: from, to, amount.
    pub from: String,
    /// See [`Self::from`].
    pub to: String,
    /// See [`Self::from`].
    pub amount: String,
}

impl Default for SankeyChartLabels {
    fn default() -> Self {
        Self {
            hint: "Point at a step or a flow".to_owned(),
            from: "From".to_owned(),
            to: "To".to_owned(),
            amount: "Amount".to_owned(),
        }
    }
}

/// A Sankey chart's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SankeyChartProps {
    /// The steps.
    pub nodes: Vec<SankeyNode>,
    /// The flows.
    pub links: Vec<SankeyLink>,
    /// Names over the columns, left to right.
    pub columns: Vec<String>,
    /// How ribbons take colour.
    pub link_color: SankeyLinkColor,
    /// When lit ribbons show direction.
    pub flow: SankeyFlow,
    /// What follows each name.
    pub node_value: SankeyNodeValue,
    /// Every string.
    pub labels: SankeyChartLabels,
    /// Caption and states.
    pub chart: ChartCommon,
}

impl SankeyChartProps {
    setters!(
        nodes: Vec<SankeyNode>,
        links: Vec<SankeyLink>,
        columns: Vec<String>,
        link_color: SankeyLinkColor,
        flow: SankeyFlow,
        node_value: SankeyNodeValue,
        labels: SankeyChartLabels,
    );
    common_setters!();
}

impl Charted for SankeyChartProps {
    fn chart(&self) -> &ChartCommon {
        &self.chart
    }
}

/// A placed step.
#[derive(Clone, Debug, PartialEq)]
pub struct SankeyPlacedNode {
    /// Its index in the props' nodes.
    pub node: usize,
    /// Its column, from 0.
    pub column: usize,
    /// Its amount: the larger of what comes in and what goes out.
    pub value: f64,
    /// Its bar: left, top, width, height.
    pub rect: (f32, f32, f32, f32),
}

/// A placed ribbon.
#[derive(Clone, Debug, PartialEq)]
pub struct SankeyPlacedLink {
    /// Its index in the props' links.
    pub link: usize,
    /// Index into [`SankeyLayout::nodes`] of its source and target.
    pub ends: (usize, usize),
    /// Top of its band at the source and at the target.
    pub y: (f32, f32),
    /// Its thickness.
    pub width: f32,
}

/// Where everything goes in a plot `w` × `h`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SankeyLayout {
    /// The steps that take part, in column then given order.
    pub nodes: Vec<SankeyPlacedNode>,
    /// The ribbons.
    pub links: Vec<SankeyPlacedLink>,
    /// How many columns.
    pub columns: usize,
    /// The sum of the first column: everything.
    pub total: f64,
}

/// The bar width.
const BAR: f32 = 6.0;
/// Space between steps in a column.
const GAP: f32 = 12.0;

/// The width a name and amount take in a gutter, estimated from their length.
fn label_width(p: &SankeyChartProps, i: usize) -> f32 {
    let n = p.nodes.get(i).map_or(0, |n| n.label.chars().count()).max(6);
    px32(fl(n)) * 7.0 + 16.0
}

/// Lay out `p` in a plot `w` × `h`: columns by longest path from a source, steps scaled to the fullest column,
/// ribbons stacked by the position of their other end. Flows that would close a cycle are left out.
#[must_use]
pub fn sankey_layout(p: &SankeyChartProps, w: f32, h: f32) -> SankeyLayout {
    let index: HashMap<&str, usize> = p.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
    let n = p.nodes.len();
    // Links between known steps with a positive amount.
    let links: Vec<(usize, usize, usize, f64)> = p
        .links
        .iter()
        .enumerate()
        .filter_map(|(k, l)| {
            let (a, b) = (*index.get(l.source.as_str())?, *index.get(l.target.as_str())?);
            (a != b && l.value.is_finite() && l.value > 0.0).then_some((k, a, b, l.value))
        })
        .collect();
    // A flow back to a step still being walked (a depth-first walk in the given order) closes a cycle: drop it, so
    // what is left is acyclic and every flow can run left to right.
    let back = back_edges(n, &links);
    let links: Vec<(usize, usize, usize, f64)> = links.into_iter().filter(|l| !back.contains(&l.0)).collect();
    // Longest path from a source; on an acyclic graph n passes settle it.
    let mut depth = vec![0_usize; n];
    for _ in 0..n {
        let mut changed = false;
        for &(_, a, b, _) in &links {
            let (da, db) = (depth.get(a).copied().unwrap_or(0), depth.get(b).copied().unwrap_or(0));
            if db <= da && da < n {
                if let Some(d) = depth.get_mut(b) {
                    *d = da.saturating_add(1);
                }
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // Flows that go forward only.
    let links: Vec<(usize, usize, usize, f64)> = links
        .into_iter()
        .filter(|&(_, a, b, _)| depth.get(a) < depth.get(b))
        .collect();
    let mut inflow = vec![0.0_f64; n];
    let mut outflow = vec![0.0_f64; n];
    for &(_, a, b, v) in &links {
        if let Some(o) = outflow.get_mut(a) {
            *o += v;
        }
        if let Some(i) = inflow.get_mut(b) {
            *i += v;
        }
    }
    let value: Vec<f64> = inflow.iter().zip(&outflow).map(|(i, o)| i.max(*o)).collect();
    let used: Vec<usize> = (0..n).filter(|&i| value.get(i).copied().unwrap_or(0.0) > 0.0).collect();
    let columns = used
        .iter()
        .filter_map(|&i| depth.get(i))
        .max()
        .map_or(0, |d| d.saturating_add(1));
    if columns == 0 {
        return SankeyLayout::default();
    }
    let depth_of = &depth;
    let in_col = |c: usize| used.iter().copied().filter(move |&i| depth_of.get(i) == Some(&c));
    // Gutters for the first and last columns' names.
    let left = in_col(0).map(|i| label_width(p, i)).fold(0.0_f32, f32::max);
    let right = if columns > 1 {
        in_col(columns.saturating_sub(1))
            .map(|i| label_width(p, i))
            .fold(0.0_f32, f32::max)
    } else {
        0.0
    };
    let inner = (w - left - right - BAR).max(1.0);
    let ky = (0..columns)
        .map(|c| {
            let k = in_col(c).count();
            let sum: f64 = in_col(c).map(|i| value.get(i).copied().unwrap_or(0.0)).sum();
            let room = (h - GAP * px32(fl(k.saturating_sub(1)))).max(1.0);
            if sum > 0.0 {
                f64::from(room) / sum
            } else {
                f64::INFINITY
            }
        })
        .fold(f64::INFINITY, f64::min);
    let ky = if ky.is_finite() { ky } else { 1.0 };
    let mut nodes = Vec::new();
    let mut place = vec![usize::MAX; n];
    for c in 0..columns {
        let x = if columns > 1 {
            left + inner * px32(fl(c)) / px32(fl(columns.saturating_sub(1)))
        } else {
            left
        };
        let members: Vec<usize> = in_col(c).collect();
        let total: f32 = members
            .iter()
            .map(|&i| px32(value.get(i).copied().unwrap_or(0.0) * ky))
            .sum::<f32>()
            + GAP * px32(fl(members.len().saturating_sub(1)));
        // Columns are centred in the height left over.
        let mut y = ((h - total) / 2.0).max(0.0);
        for i in members {
            let v = value.get(i).copied().unwrap_or(0.0);
            let hh = px32(v * ky).max(1.0);
            if let Some(slot) = place.get_mut(i) {
                *slot = nodes.len();
            }
            nodes.push(SankeyPlacedNode {
                node: i,
                column: c,
                value: v,
                rect: (x, y, BAR, hh),
            });
            y += hh + GAP;
        }
    }
    let at = |i: usize| place.get(i).copied().unwrap_or(0);
    let top = |i: usize| nodes.get(at(i)).map_or(0.0, |n| n.rect.1);
    // Ribbons leave in the order of their target's top and arrive in the order of their source's.
    let mut out_order: Vec<&(usize, usize, usize, f64)> = links.iter().collect();
    out_order.sort_by(|x, y| top(x.2).total_cmp(&top(y.2)));
    let mut in_order: Vec<&(usize, usize, usize, f64)> = links.iter().collect();
    in_order.sort_by(|x, y| top(x.1).total_cmp(&top(y.1)));
    let mut out_y: Vec<f32> = nodes.iter().map(|n| n.rect.1).collect();
    let mut in_y: Vec<f32> = out_y.clone();
    let mut sy: HashMap<usize, f32> = HashMap::new();
    for &&(k, a, _, v) in &out_order {
        if let Some(y) = out_y.get_mut(at(a)) {
            sy.insert(k, *y);
            *y += px32(v * ky);
        }
    }
    let mut placed = Vec::new();
    for &&(k, a, b, v) in &in_order {
        if let Some(y) = in_y.get_mut(at(b)) {
            placed.push(SankeyPlacedLink {
                link: k,
                ends: (at(a), at(b)),
                y: (sy.get(&k).copied().unwrap_or(0.0), *y),
                width: px32(v * ky),
            });
            *y += px32(v * ky);
        }
    }
    placed.sort_by_key(|l| l.link);
    let total = nodes.iter().filter(|n| n.column == 0).map(|n| n.value).sum();
    SankeyLayout {
        nodes,
        links: placed,
        columns,
        total,
    }
}

/// The links (by their index in the props) that point back to a step on the current depth-first path.
fn back_edges(n: usize, links: &[(usize, usize, usize, f64)]) -> HashSet<usize> {
    let mut out: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for &(k, a, b, _) in links {
        if let Some(o) = out.get_mut(a) {
            o.push((k, b));
        }
    }
    // 0 unseen, 1 on the path, 2 done.
    let mut state = vec![0_u8; n];
    let mut back = HashSet::new();
    for root in 0..n {
        if state.get(root) != Some(&0) {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(root, 0)];
        if let Some(s) = state.get_mut(root) {
            *s = 1;
        }
        while let Some((at, next)) = stack.last().copied() {
            match out.get(at).and_then(|o| o.get(next)).copied() {
                Some((k, to)) => {
                    if let Some(top) = stack.last_mut() {
                        top.1 = next.saturating_add(1);
                    }
                    match state.get(to) {
                        Some(&1) => {
                            back.insert(k);
                        }
                        Some(&0) => {
                            if let Some(s) = state.get_mut(to) {
                                *s = 1;
                            }
                            stack.push((to, 0));
                        }
                        _ => {}
                    }
                }
                None => {
                    if let Some(s) = state.get_mut(at) {
                        *s = 2;
                    }
                    stack.pop();
                }
            }
        }
    }
    back
}

impl SankeyLayout {
    /// The ribbon's band at x between its ends, from the S curve its centre follows: top and bottom.
    fn band_at(&self, l: &SankeyPlacedLink, x: f32) -> Option<(f32, f32)> {
        let (a, b) = (self.nodes.get(l.ends.0)?, self.nodes.get(l.ends.1)?);
        let (x0, x1) = (a.rect.0 + a.rect.2, b.rect.0);
        if x < x0 || x > x1 || x1 <= x0 {
            return None;
        }
        // The cubic's x runs from x0 to x1 symmetrically: solve for its parameter by bisection.
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        let bx = |t: f32| {
            let u = 1.0 - t;
            let m = (x0 + x1) / 2.0;
            u * u * u * x0 + 3.0 * u * u * t * m + 3.0 * u * t * t * m + t * t * t * x1
        };
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if bx(mid) < x { lo = mid } else { hi = mid }
        }
        let t = (lo + hi) / 2.0;
        let ease = t * t * (3.0 - 2.0 * t);
        let y = l.y.0 + (l.y.1 - l.y.0) * ease;
        Some((y, y + l.width))
    }

    /// What is under `(x, y)`: a step or a ribbon.
    #[must_use]
    pub fn hit(&self, x: f32, y: f32) -> Option<SankeyHit> {
        for (i, n) in self.nodes.iter().enumerate() {
            let (nx, ny, nw, nh) = n.rect;
            if x >= nx - 6.0 && x <= nx + nw + 6.0 && y >= ny - 2.0 && y <= ny + nh + 2.0 {
                return Some(SankeyHit::Node(i));
            }
        }
        // The thinnest ribbon under the pointer wins, so small flows stay reachable.
        self.links
            .iter()
            .enumerate()
            .filter(|(_, l)| self.band_at(l, x).is_some_and(|(t, b)| y >= t - 1.0 && y <= b + 1.0))
            .min_by(|a, b| a.1.width.total_cmp(&b.1.width))
            .map(|(i, _)| SankeyHit::Link(i))
    }

    /// The ribbons on a path through step `i`, upstream and down.
    #[must_use]
    pub fn through(&self, i: usize) -> HashSet<usize> {
        let mut lit = HashSet::new();
        for downstream in [true, false] {
            let mut frontier = vec![i];
            let mut seen = HashSet::from([i]);
            while let Some(at) = frontier.pop() {
                for (k, l) in self.links.iter().enumerate() {
                    let (from, to) = if downstream { l.ends } else { (l.ends.1, l.ends.0) };
                    if from == at {
                        lit.insert(k);
                        if seen.insert(to) {
                            frontier.push(to);
                        }
                    }
                }
            }
        }
        lit
    }
}

/// What a pointer or the keyboard has picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SankeyHit {
    /// A step, by index into [`SankeyLayout::nodes`].
    Node(usize),
    /// A ribbon, by index into [`SankeyLayout::links`].
    Link(usize),
}

/// The colour of node `i` of the props: its own, its tone's, else the palette in reading order.
fn node_color(t: &ChatcnTokens, p: &SankeyChartProps, i: usize) -> Color {
    let Some(n) = p.nodes.get(i) else {
        return t.gray.get(500);
    };
    if let Some(c) = n.color {
        return c;
    }
    if let Some(tone) = n.tone {
        return tone_color(t, tone);
    }
    let rank = p
        .nodes
        .iter()
        .take(i)
        .filter(|n| n.color.is_none() && n.tone.is_none())
        .count();
    chart_color(t, rank.saturating_add(1))
}

/// The table of every flow.
fn table(p: &SankeyChartProps) -> TextTable {
    let label = |id: &str| {
        p.nodes
            .iter()
            .find(|n| n.id == id)
            .map_or_else(|| id.to_owned(), |n| n.label.clone())
    };
    TextTable {
        head: vec![p.labels.from.clone(), p.labels.to.clone(), p.labels.amount.clone()],
        end: vec![false, false, true],
        rows: p
            .links
            .iter()
            .map(|l| {
                vec![
                    label(&l.source),
                    label(&l.target),
                    format_amount(l.value, &p.chart.value_format, &p.chart.unit),
                ]
            })
            .collect(),
    }
}

/// The chart in words: how much flows from how many sources to how many outcomes.
fn summary(p: &SankeyChartProps, lay: &SankeyLayout) -> String {
    let first = lay.nodes.iter().filter(|n| n.column == 0).count();
    let last = lay
        .nodes
        .iter()
        .filter(|n| n.column.saturating_add(1) == lay.columns)
        .count();
    format!(
        "{}. Sankey chart: {} across {} columns, from {first} sources to {last} outcomes.",
        if p.chart.title.is_empty() {
            "Flows"
        } else {
            &p.chart.title
        },
        format_amount(lay.total, &p.chart.value_format, &p.chart.unit),
        lay.columns,
    )
}

/// The readout of `hit`.
fn readout(p: &SankeyChartProps, lay: &SankeyLayout, hit: Option<SankeyHit>) -> String {
    let fmt = |v: f64| format_amount(v, &p.chart.value_format, &p.chart.unit);
    let name = |i: usize| {
        lay.nodes
            .get(i)
            .and_then(|n| p.nodes.get(n.node))
            .map_or_else(String::new, |n| n.label.clone())
    };
    match hit {
        None => p.labels.hint.clone(),
        Some(SankeyHit::Node(i)) => {
            let Some(n) = lay.nodes.get(i) else {
                return p.labels.hint.clone();
            };
            format!(
                "{}: {}, {} of all",
                name(i),
                fmt(n.value),
                format_share(n.value, lay.total)
            )
        }
        Some(SankeyHit::Link(k)) => {
            let Some(l) = lay.links.get(k) else {
                return p.labels.hint.clone();
            };
            let v = p.links.get(l.link).map_or(0.0, |l| l.value);
            let from = lay.nodes.get(l.ends.0).map_or(0.0, |n| n.value);
            format!(
                "{} to {}: {}, {} of {}, {} of all",
                name(l.ends.0),
                name(l.ends.1),
                fmt(v),
                format_share(v, from),
                name(l.ends.0),
                format_share(v, lay.total)
            )
        }
    }
}

/// The ribbon path of `l`.
fn ribbon(lay: &SankeyLayout, l: &SankeyPlacedLink) -> Option<(gui::PathBuilder, f32, f32)> {
    let (a, b) = (lay.nodes.get(l.ends.0)?, lay.nodes.get(l.ends.1)?);
    let (x0, x1) = (a.rect.0 + a.rect.2, b.rect.0);
    let m = (x0 + x1) / 2.0;
    let (y0, y1, w) = (l.y.0, l.y.1, l.width.max(0.5));
    Some((
        gui::Path::builder()
            .move_to(x0, y0)
            .cubic_to(m, y0, m, y1, x1, y1)
            .line_to(x1, y1 + w)
            .cubic_to(m, y1 + w, m, y0 + w, x0, y0 + w)
            .close(),
        x0,
        x1,
    ))
}

/// The plot: ribbons and bars drawn from the layout, names in HTML around them.
fn plot(
    data: Computed<SankeyChartProps>,
    lay: Computed<Rc<SankeyLayout>>,
    size: Signal<(f32, f32)>,
    hit: Signal<Option<SankeyHit>>,
) -> gui::Div {
    let c = use_chatcn();
    let lit = Computed::new(move || {
        let lay = lay.get();
        match hit.get() {
            Some(SankeyHit::Node(i)) => Some(lay.through(i)),
            Some(SankeyHit::Link(k)) => Some(HashSet::from([k])),
            None => None,
        }
        .map(|s| {
            let mut v: Vec<usize> = s.into_iter().collect();
            v.sort_unstable();
            v
        })
    });
    let figures = canvas(move || {
        let t = c.get();
        let lay = lay.get();
        let lit = lit.get();
        data.with(|p| {
            let mut out = Vec::new();
            for (k, l) in lay.links.iter().enumerate() {
                let Some((path, x0, x1)) = ribbon(&lay, l) else {
                    continue;
                };
                let on = lit.as_ref().map(|v| v.binary_search(&k).is_ok());
                let alpha = match on {
                    Some(true) => 0.7,
                    Some(false) => 0.08,
                    None => 0.32,
                };
                let ca = lay.nodes.get(l.ends.0).map_or(t.fg, |n| node_color(&t, p, n.node));
                let cb = lay.nodes.get(l.ends.1).map_or(t.fg, |n| node_color(&t, p, n.node));
                let (ca, cb) = match p.link_color {
                    SankeyLinkColor::Gradient => (ca, cb),
                    SankeyLinkColor::Source => (ca, ca),
                    SankeyLinkColor::Target => (cb, cb),
                };
                out.push(fill_across(path, x0, x1, ca.opacity(alpha), cb.opacity(alpha)));
                let dots = match p.flow {
                    SankeyFlow::Always => !crate::motion::reduced(),
                    SankeyFlow::Hover => on == Some(true) && !crate::motion::reduced(),
                    SankeyFlow::Off => false,
                };
                if dots {
                    // Dots along the centre line show which way it flows.
                    if let (Some(a), Some(b)) = (lay.nodes.get(l.ends.0), lay.nodes.get(l.ends.1)) {
                        let (x0, x1) = (a.rect.0 + a.rect.2, b.rect.0);
                        let m = (x0 + x1) / 2.0;
                        let (y0, y1) = (l.y.0 + l.width / 2.0, l.y.1 + l.width / 2.0);
                        out.push(super::parts::stroke(
                            gui::Path::builder().move_to(x0, y0).cubic_to(m, y0, m, y1, x1, y1),
                            t.fg.opacity(0.55),
                            1.5,
                            Some(&[1.0, 7.0]),
                        ));
                    }
                }
            }
            for (i, n) in lay.nodes.iter().enumerate() {
                let (x, y, w, h) = n.rect;
                let dim = match hit.get() {
                    Some(SankeyHit::Node(j)) => {
                        j != i
                            && !lit.as_ref().is_some_and(|v| {
                                v.iter()
                                    .any(|&k| lay.links.get(k).is_some_and(|l| l.ends.0 == i || l.ends.1 == i))
                            })
                    }
                    Some(SankeyHit::Link(k)) => !lay.links.get(k).is_some_and(|l| l.ends.0 == i || l.ends.1 == i),
                    None => false,
                };
                let col = node_color(&t, p, n.node);
                out.push(super::parts::fill(
                    rounded(x, y, w, h, 3.0),
                    if dim { col.opacity(0.35) } else { col },
                ));
            }
            out
        })
    })
    .position(Position::Absolute)
    .left(0.0)
    .top(0.0)
    .size(pct(100.0))
    .pass_through();
    let names = each(
        move || u32::try_from(lay.with(|l| l.nodes.len())).map_or(Vec::new(), |n| (0..n).collect()),
        |i| *i,
        move |row| {
            let i = usize::try_from(row.key()).unwrap_or(usize::MAX);
            let node = move || lay.with(|l| l.nodes.get(i).cloned());
            let node = Rc::new(node);
            let (n1, n2, n3, n4, n5) = (node.clone(), node.clone(), node.clone(), node.clone(), node);
            let last =
                move || lay.with(|l| n1().is_some_and(|n| n.column.saturating_add(1) == l.columns && l.columns > 1));
            let last = Rc::new(last);
            let (l1, l2) = (last.clone(), last);
            let first = move || n2().is_some_and(|n| n.column == 0);
            label_at(
                move || {
                    n3().map_or(0.0, |n| {
                        if first() {
                            n.rect.0 - 8.0 - label_width_of(data, n.node)
                        } else {
                            n.rect.0 + n.rect.2 + 8.0
                        }
                    })
                },
                move || n4().map_or(0.0, |n| n.rect.1 + n.rect.3 / 2.0 - 16.0),
            )
            .named("sankey-chart-node")
            .width(move || n5().map_or(0.0, |n| label_width_of(data, n.node)))
            .display(Display::Flex)
            .flex_direction(move || {
                if l1() {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                }
            })
            .align_items(move || {
                if l2() {
                    Align::Center
                } else if first_of(lay, i) {
                    Align::End
                } else {
                    Align::Start
                }
            })
            .column_gap(8.0)
            .text_size(12.0)
            .child(
                text_bound(move || {
                    data.with(|p| {
                        lay.with(|l| {
                            l.nodes
                                .get(i)
                                .and_then(|n| p.nodes.get(n.node))
                                .map(|n| n.label.clone())
                        })
                    })
                    .unwrap_or_default()
                })
                .font_weight(600)
                .text_color(move || c.get().fg),
            )
            .child(
                text_bound(move || {
                    data.with(|p| {
                        lay.with(|l| {
                            let Some(n) = l.nodes.get(i) else { return String::new() };
                            match p.node_value {
                                SankeyNodeValue::Value => format_amount(n.value, &p.chart.value_format, &p.chart.unit),
                                SankeyNodeValue::Share => {
                                    let col: f64 =
                                        l.nodes.iter().filter(|m| m.column == n.column).map(|m| m.value).sum();
                                    format_share(n.value, col)
                                }
                                SankeyNodeValue::None => String::new(),
                            }
                        })
                    })
                })
                .tabular_nums(true)
                .text_color(move || c.get().fg_muted),
            )
        },
    );
    let heads = each(
        move || data.with(|p| p.columns.clone()),
        Clone::clone,
        move |row| {
            label_at(
                move || {
                    let k = row.index();
                    let cols = lay.with(|l| l.columns).max(1);
                    let x = lay.with(|l| l.nodes.iter().find(|n| n.column == k).map_or(0.0, |n| n.rect.0));
                    if k.saturating_add(1) == cols && cols > 1 {
                        x - 40.0
                    } else {
                        x
                    }
                },
                move || 0.0,
            )
            .named("sankey-chart-column")
            .text_size(11.0)
            .text_color(move || c.get().fg_subtle)
            .child(text_bound(move || row.with_item(|s| s.to_uppercase())))
        },
    );
    let height = move || data.with(|p| p.chart.height.unwrap_or(320.0));
    let pointer = move |e: &gui::events::PointerEvent| {
        let h = lay.with(|l| l.hit(e.x - e.bounds.x, e.y - e.bounds.y));
        if hit.get_untracked() != h {
            hit.set(h);
        }
    };
    let keys = move |e: &gui::KeyEvent| -> bool {
        let l = lay.get_untracked();
        let n = l.nodes.len();
        if n == 0 {
            return false;
        }
        let cur = match hit.get_untracked() {
            Some(SankeyHit::Node(i)) => Some(i),
            _ => None,
        };
        let next = match (&e.key, cur) {
            (Key::Named(NamedKey::Escape), _) => {
                if hit.get_untracked().is_none() {
                    return false;
                }
                hit.set(None);
                return true;
            }
            (
                Key::Named(NamedKey::ArrowDown | NamedKey::ArrowUp | NamedKey::ArrowLeft | NamedKey::ArrowRight),
                None,
            ) => 0,
            (Key::Named(NamedKey::ArrowDown), Some(i)) => step_in_column(&l, i, 1),
            (Key::Named(NamedKey::ArrowUp), Some(i)) => step_in_column(&l, i, -1),
            (Key::Named(NamedKey::ArrowRight), Some(i)) => nearest_in(&l, i, 1),
            (Key::Named(NamedKey::ArrowLeft), Some(i)) => nearest_in(&l, i, -1),
            _ => return false,
        };
        hit.set(Some(SankeyHit::Node(next)));
        true
    };
    let i = Interaction::new();
    // Focus reads out the first step.
    super::parts::on_focus(i, move || {
        if hit.get_untracked().is_none() && gui::untracked(|| lay.with(|l| !l.nodes.is_empty())) {
            hit.set(Some(SankeyHit::Node(0)));
        }
    });
    super::parts::draw_in(
        plot_box(
            "sankey-chart-plot",
            c,
            size,
            move || data.with(|p| lay.with(|l| summary(p, l))),
            i,
        )
        .height(move || height() + 22.0)
        .padding_top(22.0)
        .on_pointer_move(pointer)
        .on_hover(move |on| {
            if !on {
                hit.set(None);
            }
        })
        .on_key_down(keys)
        .child(
            gui::div()
                .position(Position::Relative)
                .width(pct(100.0))
                .height(height)
                .child(figures)
                .child(names),
        )
        .child(heads),
        0.9,
    )
}

/// Whether placed node `i` is in the first column.
fn first_of(lay: Computed<Rc<SankeyLayout>>, i: usize) -> bool {
    lay.with(|l| l.nodes.get(i).is_some_and(|n| n.column == 0))
}

/// The gutter width of props node `i`.
fn label_width_of(data: Computed<SankeyChartProps>, i: usize) -> f32 {
    data.with(|p| label_width(p, i))
}

/// The step `d` places from `i` in its column, clamped.
fn step_in_column(l: &SankeyLayout, i: usize, d: isize) -> usize {
    let col = l.nodes.get(i).map_or(0, |n| n.column);
    let members: Vec<usize> = (0..l.nodes.len())
        .filter(|&j| l.nodes.get(j).is_some_and(|n| n.column == col))
        .collect();
    let at = members.iter().position(|&j| j == i).unwrap_or(0);
    let to = at.saturating_add_signed(d).min(members.len().saturating_sub(1));
    members.get(to).copied().unwrap_or(i)
}

/// The step in the column `d` away from `i`'s whose centre is nearest `i`'s.
fn nearest_in(l: &SankeyLayout, i: usize, d: isize) -> usize {
    let Some(n) = l.nodes.get(i) else { return i };
    let Some(col) = n.column.checked_add_signed(d) else {
        return i;
    };
    let mid = n.rect.1 + n.rect.3 / 2.0;
    l.nodes
        .iter()
        .enumerate()
        .filter(|(_, m)| m.column == col)
        .min_by(|a, b| {
            let da = (a.1.rect.1 + a.1.rect.3 / 2.0 - mid).abs();
            let db = (b.1.rect.1 + b.1.rect.3 / 2.0 - mid).abs();
            da.total_cmp(&db)
        })
        .map_or(i, |(j, _)| j)
}

/// A Sankey chart of `props` (a value or a closure; every field may change while mounted).
pub fn sankey_chart<M>(props: impl IntoValue<SankeyChartProps, M>) -> Element {
    let source = Rc::new(props.into_value());
    once::component(move || {
        let c = use_chatcn();
        let src = source.clone();
        let data = Computed::new(move || crate::read(&src));
        let size = Signal::new((0.0_f32, 0.0_f32));
        // The plot is at least 520 px wide; it scrolls sideways below that.
        let lay = Computed::new(move || {
            let (w, _) = size.get();
            let h = data.with(|p| p.chart.height.unwrap_or(320.0));
            Rc::new(data.with(|p| sankey_layout(p, w.max(520.0), h)))
        });
        let hit: Signal<Option<SankeyHit>> = Signal::new(None);
        // A pick that the data no longer has is dropped.
        let _ = gui::watch(
            move || lay.with(|l| (l.nodes.len(), l.links.len())),
            move |&(n, k), _| match hit.get_untracked() {
                Some(SankeyHit::Node(i)) if i >= n => hit.set(None),
                Some(SankeyHit::Link(i)) if i >= k => hit.set(None),
                _ => {}
            },
        );
        let card = card_of(
            c,
            data,
            source,
            CardOf {
                name: names!("sankey-chart"),
                height: 320.0,
                empty: |p| {
                    p.links
                        .iter()
                        .all(|l| l.value.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater))
                },
                headline: Rc::new(|_| None),
                readout: Rc::new(move || data.with(|p| lay.with(|l| readout(p, l, hit.get())))),
                table: Rc::new(table),
            },
        );
        let legend = legend(
            c,
            move || {
                data.with(|p| {
                    lay.with(|l| {
                        l.nodes
                            .iter()
                            .filter(|n| n.column == 0)
                            .filter_map(|n| {
                                let node = p.nodes.get(n.node)?;
                                let rank = p
                                    .nodes
                                    .iter()
                                    .take(n.node)
                                    .filter(|m| m.color.is_none() && m.tone.is_none())
                                    .count();
                                Some((
                                    node.label.clone(),
                                    node.tone.map_or(Swatch::Palette(rank.saturating_add(1)), Swatch::Tone),
                                ))
                            })
                            .collect()
                    })
                })
            },
            "Point at a step or a flow",
        );
        chart_card(card, Some(legend), move || {
            gui::div()
                .width(pct(100.0))
                .overflow_x(Overflow::Scroll)
                .child(gui::div().min_width(520.0).child(plot(data, lay, size, hit)))
        })
    })
    .into_element()
}
