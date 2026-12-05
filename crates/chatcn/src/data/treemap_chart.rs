//! Treemap chart: a squarified layout keeps tiles near square so areas compare honestly. Tiles are rounded with a
//! 2 px gap; groups sit under their name and total. Each group takes a palette colour and its items calm tints of
//! it; pointing at a tile saturates it and steps the rest back. Labels show only where they fit (the amount drops
//! before the name shortens). Clicking a group, or Enter, looks inside it; the breadcrumb, Escape or Backspace go
//! back. With `previous` on the leaves, `ColorBy::Change` tints tiles green or red by how far they moved
//! (`increase` flips the tones for spend). Arrows move to the nearest tile in that direction.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Color, Computed, Element, Key, NamedKey, Role, Signal, text_bound};

use super::parts::{
    CardOf, ChartCommon, Charted, TextTable, canvas, card_of, chart_card, chart_color, fill, format_amount,
    format_share, label_at, on_focus, plot_box, px32, rounded, stroke,
};
use crate::theme::{ChatcnTokens, use_chatcn};

/// An item: a leaf with a value, or a group summing its children.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct TreemapItem {
    /// Unique in the data.
    pub id: String,
    /// Its name.
    pub label: String,
    /// A leaf's amount (a group's is the sum of its children).
    pub value: Option<f64>,
    /// The leaf's amount last period, for `ColorBy::Change`.
    pub previous: Option<f64>,
    /// A group's items.
    pub children: Vec<TreemapItem>,
}

impl TreemapItem {
    /// A leaf.
    #[must_use]
    pub fn leaf(id: impl Into<String>, label: impl Into<String>, value: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: Some(value),
            ..Self::default()
        }
    }

    /// A group of `children`.
    #[must_use]
    pub fn group(id: impl Into<String>, label: impl Into<String>, children: Vec<TreemapItem>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children,
            ..Self::default()
        }
    }

    setters!(previous: Option<f64>);

    /// Its amount: its own, or its children's sum; never negative.
    #[must_use]
    pub fn total(&self) -> f64 {
        if self.children.is_empty() {
            self.value.filter(|v| v.is_finite()).unwrap_or(0.0).max(0.0)
        } else {
            self.children.iter().map(Self::total).sum()
        }
    }

    fn previous_total(&self) -> Option<f64> {
        if self.children.is_empty() {
            self.previous
        } else {
            self.children.iter().map(Self::previous_total).sum()
        }
    }
}

/// How tiles take colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TreemapColorBy {
    /// By group.
    #[default]
    Group,
    /// By the move since `previous`.
    Change,
}

/// Whether growth reads good or bad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TreemapIncrease {
    /// Growth is green.
    #[default]
    Good,
    /// Growth is red (spend).
    Bad,
}

/// A treemap's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct TreemapChartProps {
    /// The items.
    pub data: Vec<TreemapItem>,
    /// How tiles take colour.
    pub color_by: TreemapColorBy,
    /// Whether growth reads good.
    pub increase: TreemapIncrease,
    /// The breadcrumb's root name (`All`).
    pub all_label: Option<String>,
    /// Caption and states.
    pub chart: ChartCommon,
}

impl TreemapChartProps {
    setters!(data: Vec<TreemapItem>, color_by: TreemapColorBy, increase: TreemapIncrease, all_label: Option<String>);
    common_setters!();
}

impl Charted for TreemapChartProps {
    fn chart(&self) -> &ChartCommon {
        &self.chart
    }
}

/// A placed tile.
#[derive(Clone, Debug, PartialEq)]
pub struct TreemapTile {
    /// The leaf's id.
    pub id: String,
    /// Its group's index among the shown groups (its own when the data is one level).
    pub group: usize,
    /// Left, top, width, height.
    pub rect: (f32, f32, f32, f32),
}

/// A placed group header.
#[derive(Clone, Debug, PartialEq)]
pub struct TreemapGroupBox {
    /// The group's id.
    pub id: String,
    /// Left, top, width, height (header included).
    pub rect: (f32, f32, f32, f32),
}

/// Squarify `values` (largest first is best) into `(x, y, w, h)`: rows laid along the short side, each row kept
/// while it improves the worst aspect ratio (Bruls, Huizing, van Wijk).
#[must_use]
pub fn squarify(values: &[f64], x: f32, y: f32, w: f32, h: f32) -> Vec<(f32, f32, f32, f32)> {
    let total: f64 = values.iter().map(|v| v.max(0.0)).sum();
    let mut out = vec![(x, y, 0.0, 0.0); values.len()];
    if total <= 0.0 || w <= 0.0 || h <= 0.0 {
        return out;
    }
    let scale = f64::from(w) * f64::from(h) / total;
    let areas: Vec<f64> = values.iter().map(|v| v.max(0.0) * scale).collect();
    let (mut rx, mut ry, mut rw, mut rh) = (f64::from(x), f64::from(y), f64::from(w), f64::from(h));
    let mut i = 0;
    let worst = |row: &[f64], side: f64| {
        let s: f64 = row.iter().sum();
        let (mx, mn) = row
            .iter()
            .fold((0.0_f64, f64::INFINITY), |(a, b), v| (a.max(*v), b.min(*v)));
        if s <= 0.0 || mn <= 0.0 {
            return f64::INFINITY;
        }
        (side * side * mx / (s * s)).max(s * s / (side * side * mn))
    };
    while i < areas.len() {
        let side = rw.min(rh);
        let mut end = i.saturating_add(1);
        while end < areas.len() {
            let (cur, next) = (areas.get(i..end), areas.get(i..=end));
            match (cur, next) {
                (Some(c), Some(n)) if worst(n, side) <= worst(c, side) => end = end.saturating_add(1),
                _ => break,
            }
        }
        let row = areas.get(i..end).unwrap_or(&[]);
        let s: f64 = row.iter().sum();
        let thick = if side > 0.0 { s / side } else { 0.0 };
        let mut at = 0.0;
        for (k, a) in row.iter().enumerate() {
            let len = if thick > 0.0 { a / thick } else { 0.0 };
            let r = if rw >= rh {
                (rx, ry + at, thick, len)
            } else {
                (rx + at, ry, len, thick)
            };
            if let Some(o) = out.get_mut(i.saturating_add(k)) {
                *o = (px32(r.0), px32(r.1), px32(r.2), px32(r.3));
            }
            at += len;
        }
        if rw >= rh {
            rx += thick;
            rw -= thick;
        } else {
            ry += thick;
            rh -= thick;
        }
        i = end;
    }
    out
}

/// The header above a group's tiles.
const HEADER: f32 = 20.0;
/// The gap between tiles; groups sit twice as far apart.
const GAP: f32 = 2.0;

/// The items in view: the zoomed group's children, else the top level.
fn in_view<'a>(p: &'a TreemapChartProps, zoom: Option<&str>) -> Vec<&'a TreemapItem> {
    let top: Vec<&TreemapItem> = p.data.iter().collect();
    match zoom.and_then(|z| p.data.iter().find(|g| g.id == z && !g.children.is_empty())) {
        Some(g) => vec![g],
        None => top,
    }
}

/// Lay out what is in view in `w` × `h`: groups (largest first) then their leaves inside.
fn layout(p: &TreemapChartProps, zoom: Option<&str>, w: f32, h: f32) -> (Vec<TreemapGroupBox>, Vec<TreemapTile>) {
    let mut items = in_view(p, zoom);
    items.sort_by(|a, b| b.total().total_cmp(&a.total()));
    let one_level = items.iter().all(|i| i.children.is_empty());
    if one_level {
        let rects = squarify(&items.iter().map(|i| i.total()).collect::<Vec<_>>(), 0.0, 0.0, w, h);
        let tiles = items
            .iter()
            .zip(rects)
            .enumerate()
            .map(|(g, (i, r))| TreemapTile {
                id: i.id.clone(),
                group: g,
                rect: (
                    r.0 + GAP / 2.0,
                    r.1 + GAP / 2.0,
                    (r.2 - GAP).max(0.0),
                    (r.3 - GAP).max(0.0),
                ),
            })
            .collect();
        return (Vec::new(), tiles);
    }
    let rects = squarify(&items.iter().map(|i| i.total()).collect::<Vec<_>>(), 0.0, 0.0, w, h);
    let mut groups = Vec::new();
    let mut tiles = Vec::new();
    for (g, (item, r)) in items.iter().zip(rects).enumerate() {
        let (x, y, gw, gh) = (
            r.0 + GAP,
            r.1 + GAP,
            (r.2 - 2.0 * GAP).max(0.0),
            (r.3 - 2.0 * GAP).max(0.0),
        );
        groups.push(TreemapGroupBox {
            id: item.id.clone(),
            rect: (x, y, gw, gh),
        });
        let mut kids: Vec<&TreemapItem> = if item.children.is_empty() {
            vec![*item]
        } else {
            item.children.iter().collect()
        };
        kids.sort_by(|a, b| b.total().total_cmp(&a.total()));
        let inner = squarify(
            &kids.iter().map(|k| k.total()).collect::<Vec<_>>(),
            x,
            y + HEADER,
            gw,
            (gh - HEADER).max(0.0),
        );
        for (k, kr) in kids.iter().zip(inner) {
            tiles.push(TreemapTile {
                id: k.id.clone(),
                group: g,
                rect: (
                    kr.0 + GAP / 2.0,
                    kr.1 + GAP / 2.0,
                    (kr.2 - GAP).max(0.0),
                    (kr.3 - GAP).max(0.0),
                ),
            });
        }
    }
    (groups, tiles)
}

/// The leaf or group with `id`, and its group.
fn find<'a>(p: &'a TreemapChartProps, id: &str) -> Option<(&'a TreemapItem, Option<&'a TreemapItem>)> {
    for g in &p.data {
        if g.id == id {
            return Some((g, None));
        }
        if let Some(k) = g.children.iter().find(|k| k.id == id) {
            return Some((k, Some(g)));
        }
    }
    None
}

/// The move of `item` since its previous, as a fraction.
fn change(item: &TreemapItem) -> Option<f64> {
    let prev = item.previous_total()?;
    (prev > 0.0).then(|| (item.total() - prev) / prev)
}

fn signed_share(d: f64) -> String {
    let p = d * 100.0;
    let sign = if p > 0.0 {
        "+"
    } else if p < 0.0 {
        "-"
    } else {
        ""
    };
    if p.abs() < 10.0 {
        format!("{sign}{:.1}%", p.abs())
    } else {
        format!("{sign}{:.0}%", p.abs())
    }
}

fn tile_color(t: &ChatcnTokens, p: &TreemapChartProps, tile: &TreemapTile, groups: usize) -> Color {
    let base = if p.color_by == TreemapColorBy::Change {
        let d = find(p, &tile.id).and_then(|(i, _)| change(i)).unwrap_or(0.0);
        let good = (d >= 0.0) == (p.increase == TreemapIncrease::Good);
        let tone = if d.abs() < 1e-9 {
            t.gray.get(500)
        } else if good {
            t.status.green.fg
        } else {
            t.status.red.fg
        };
        return t.card.mix_oklab(tone, (0.25 + px32(d.abs()).min(1.0) * 0.6).min(0.85));
    } else {
        chart_color(t, (tile.group % 6).saturating_add(1))
    };
    let _ = groups;
    t.card.mix_oklab(base, 0.45)
}

fn total_in_view(p: &TreemapChartProps, zoom: Option<&str>) -> f64 {
    in_view(p, zoom).iter().map(|i| i.total()).sum()
}

fn table(p: &TreemapChartProps) -> TextTable {
    let fmt = |v: f64| format_amount(v, &p.chart.value_format, &p.chart.unit);
    let total: f64 = p.data.iter().map(TreemapItem::total).sum();
    let mut rows = Vec::new();
    let changes = p.data.iter().any(|g| g.previous_total().is_some());
    for g in &p.data {
        let leaves: Vec<&TreemapItem> = if g.children.is_empty() {
            vec![g]
        } else {
            g.children.iter().collect()
        };
        for k in leaves {
            let mut r = vec![
                if g.children.is_empty() {
                    String::new()
                } else {
                    g.label.clone()
                },
                k.label.clone(),
                fmt(k.total()),
                format_share(k.total(), total),
            ];
            if changes {
                r.push(change(k).map(signed_share).unwrap_or_default());
            }
            rows.push(r);
        }
    }
    let mut head = vec![
        "Group".to_owned(),
        "Item".to_owned(),
        "Amount".to_owned(),
        "Share".to_owned(),
    ];
    let mut end = vec![false, false, true, true];
    if changes {
        head.push("Change".to_owned());
        end.push(true);
    }
    TextTable { head, end, rows }
}

fn summary(p: &TreemapChartProps) -> String {
    let total: f64 = p.data.iter().map(TreemapItem::total).sum();
    let largest = p
        .data
        .iter()
        .flat_map(|g| {
            if g.children.is_empty() {
                vec![g]
            } else {
                g.children.iter().collect()
            }
        })
        .max_by(|a, b| a.total().total_cmp(&b.total()));
    format!(
        "{}. Treemap of {} in all{}.",
        if p.chart.title.is_empty() {
            "Treemap"
        } else {
            &p.chart.title
        },
        format_amount(total, &p.chart.value_format, &p.chart.unit),
        largest.map_or_else(String::new, |l| format!(
            "; largest {} at {}",
            l.label,
            format_amount(l.total(), &p.chart.value_format, &p.chart.unit)
        ))
    )
}

fn readout(p: &TreemapChartProps, zoom: Option<&str>, at: Option<&str>) -> String {
    let fmt = |v: f64| format_amount(v, &p.chart.value_format, &p.chart.unit);
    let Some((item, group)) = at.and_then(|id| find(p, id)) else {
        return "Point at a tile; click a group to look inside".to_owned();
    };
    let all = total_in_view(p, None);
    let mut s = format!("{}: {}", item.label, fmt(item.total()));
    if let Some(g) = group {
        s.push_str(&format!(", {} of {}", format_share(item.total(), g.total()), g.label));
    }
    s.push_str(&format!(", {} of all", format_share(item.total(), all)));
    if let Some(d) = change(item) {
        s.push_str(&format!(", {} since last period", signed_share(d)));
    }
    let _ = zoom;
    s
}

/// The tile nearest `from` in direction `(dx, dy)`.
fn nearest(tiles: &[TreemapTile], from: usize, dx: f32, dy: f32) -> Option<usize> {
    let c = |t: &TreemapTile| (t.rect.0 + t.rect.2 / 2.0, t.rect.1 + t.rect.3 / 2.0);
    let (fx, fy) = c(tiles.get(from)?);
    tiles
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != from)
        .filter_map(|(i, t)| {
            let (x, y) = c(t);
            let along = (x - fx) * dx + (y - fy) * dy;
            let across = ((x - fx) * dy - (y - fy) * dx).abs();
            (along > 1.0).then_some((i, along + 2.0 * across))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// A treemap of `props` (a value or a closure; every field may change while mounted).
pub fn treemap_chart<M>(props: impl IntoValue<TreemapChartProps, M>) -> Element {
    let source = Rc::new(props.into_value());
    once::component(move || {
        let c = use_chatcn();
        let src = source.clone();
        let data = Computed::new(move || crate::read(&src));
        let size = Signal::new((0.0_f32, 0.0_f32));
        let zoom: Signal<Option<String>> = Signal::new(None);
        let at: Signal<Option<String>> = Signal::new(None);
        let lay = Computed::new(move || {
            let (w, _) = size.get();
            let h = data.with(|p| p.chart.height.unwrap_or(320.0));
            let z = zoom.get();
            Rc::new(data.with(|p| layout(p, z.as_deref(), w, h)))
        });
        // A zoom or pick on an id the data no longer has is dropped.
        let _ = gui::watch(
            move || data.with(|p| p.data.clone()),
            move |_, _| {
                gui::untracked(|| {
                    data.with(|p| {
                        if zoom
                            .get_untracked()
                            .is_some_and(|z| !p.data.iter().any(|g| g.id == z && !g.children.is_empty()))
                        {
                            zoom.set(None);
                        }
                        if at.get_untracked().is_some_and(|a| find(p, &a).is_none()) {
                            at.set(None);
                        }
                    });
                });
            },
        );
        let card = card_of(
            c,
            data,
            source,
            CardOf {
                name: names!("treemap-chart"),
                height: 320.0,
                empty: |p| p.data.iter().map(TreemapItem::total).sum::<f64>() <= 0.0,
                headline: Rc::new(move |p| {
                    let z = zoom.get();
                    let t = total_in_view(p, z.as_deref());
                    let all = p.data.iter().map(TreemapItem::total).sum::<f64>();
                    let caption = match z.as_deref().and_then(|z| find(p, z)) {
                        Some((g, _)) => format!("in {}, {} of all", g.label, format_share(t, all)),
                        None => "in all".to_owned(),
                    };
                    Some((format_amount(t, &p.chart.value_format, &p.chart.unit), caption))
                }),
                readout: Rc::new(move || data.with(|p| readout(p, zoom.get().as_deref(), at.get().as_deref()))),
                table: Rc::new(table),
            },
        );
        let crumb = show(
            move || zoom.get().is_some(),
            move || {
                let i = Interaction::new();
                gui::div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .text_size(12.0)
                    .child(
                        gui::div()
                            .named("treemap-chart-back")
                            .interaction(i)
                            .role(Role::Button)
                            .focusable()
                            .cursor(Cursor::Pointer)
                            .padding_x(6.0)
                            .radius(move || c.get().radius.sm)
                            .text_color(move || c.get().fg_muted)
                            .background(move || i.hovered().then(|| c.get().fill_hover))
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| zoom.set(None))
                            .child(text_bound(move || {
                                data.with(|p| p.all_label.clone().unwrap_or_else(|| "All".to_owned()))
                            })),
                    )
                    .child(gui::text("/").text_color(move || c.get().fg_subtle))
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                zoom.get()
                                    .and_then(|z| find(p, &z).map(|f| f.0.label.clone()))
                                    .unwrap_or_default()
                            })
                        })
                        .font_weight(500),
                    )
            },
        );
        chart_card(card, Some(gui::div().child(crumb)), move || {
            plot(data, lay, size, zoom, at)
        })
    })
    .into_element()
}

fn plot(
    data: Computed<TreemapChartProps>,
    lay: Computed<Rc<(Vec<TreemapGroupBox>, Vec<TreemapTile>)>>,
    size: Signal<(f32, f32)>,
    zoom: Signal<Option<String>>,
    at: Signal<Option<String>>,
) -> gui::Div {
    let c = use_chatcn();
    let figures = canvas(move || {
        let t = c.get();
        let lay = lay.get();
        let a = at.get();
        data.with(|p| {
            let mut out = Vec::new();
            let groups = lay.0.len();
            let active_group = a
                .as_ref()
                .and_then(|a| lay.1.iter().find(|t| &t.id == a))
                .map(|t| t.group);
            for tile in &lay.1 {
                let (x, y, w, h) = tile.rect;
                let mut col = tile_color(&t, p, tile, groups);
                if a.as_ref() == Some(&tile.id) {
                    col = col.mix_oklab(chart_color(&t, (tile.group % 6).saturating_add(1)), 0.6);
                } else if a.is_some() {
                    col = col.mix_oklab(t.card, 0.45);
                }
                out.push(fill(rounded(x, y, w, h, 4.0), col));
            }
            if let Some(g) = active_group.and_then(|g| lay.0.get(g)) {
                let (x, y, w, h) = g.rect;
                out.push(stroke(
                    rounded(x - 1.0, y - 1.0, w + 2.0, h + 2.0, 6.0),
                    t.fg_muted,
                    1.0,
                    None,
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
    let headers = each(
        move || lay.with(|l| l.0.iter().map(|g| g.id.clone()).collect::<Vec<_>>()),
        Clone::clone,
        move |row| {
            let id = row.key();
            let id2 = id.clone();
            let rect = move || {
                lay.with(|l| l.0.iter().find(|g| g.id == id).map(|g| g.rect))
                    .unwrap_or_default()
            };
            let rect = Rc::new(rect);
            let (r1, r2, r3) = (rect.clone(), rect.clone(), rect);
            label_at(move || r1().0 + 2.0, move || r2().1 + 2.0)
                .named("treemap-chart-group")
                .width(move || (r3().2 - 4.0).max(0.0))
                .overflow(Overflow::Hidden)
                .text_size(12.0)
                .display(Display::Flex)
                .gap(6.0)
                .child(
                    text_bound({
                        let id = id2.clone();
                        move || data.with(|p| find(p, &id).map(|f| f.0.label.clone()).unwrap_or_default())
                    })
                    .font_weight(600)
                    .text_color(move || c.get().fg),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            find(p, &id2)
                                .map(|f| format_amount(f.0.total(), &p.chart.value_format, &p.chart.unit))
                                .unwrap_or_default()
                        })
                    })
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_muted),
                )
        },
    );
    let labels = each(
        move || lay.with(|l| l.1.iter().map(|t| t.id.clone()).collect::<Vec<_>>()),
        Clone::clone,
        move |row| {
            let id = row.key();
            let rect = {
                let id = id.clone();
                move || {
                    lay.with(|l| l.1.iter().find(|t| t.id == id).map(|t| t.rect))
                        .unwrap_or_default()
                }
            };
            let rect = Rc::new(rect);
            let (r1, r2, r3, r4, r5) = (rect.clone(), rect.clone(), rect.clone(), rect.clone(), rect);
            let id2 = id.clone();
            label_at(move || r1().0 + 6.0, move || r2().1 + 4.0)
                .named("treemap-chart-tile")
                .width(move || (r3().2 - 12.0).max(0.0))
                .overflow(Overflow::Hidden)
                .opacity(move || if r4().3 >= 18.0 && r4().2 >= 36.0 { 1.0 } else { 0.0 })
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .text_size(12.0)
                .child(
                    text_bound(move || data.with(|p| find(p, &id).map(|f| f.0.label.clone()).unwrap_or_default()))
                        .font_weight(500)
                        .text_color(move || c.get().fg),
                )
                .child(
                    // The amount drops before the name shortens, and a number is never cut.
                    text_bound(move || {
                        data.with(|p| {
                            find(p, &id2).map_or_else(String::new, |f| {
                                let v = format_amount(f.0.total(), &p.chart.value_format, &p.chart.unit);
                                match (p.color_by, change(f.0)) {
                                    (TreemapColorBy::Change, Some(d)) => format!("{v} {}", signed_share(d)),
                                    _ => v,
                                }
                            })
                        })
                    })
                    .tabular_nums(true)
                    .opacity(move || if r5().3 >= 36.0 && r5().2 >= 64.0 { 1.0 } else { 0.0 })
                    .text_color(move || c.get().fg_muted),
                )
        },
    );
    let zoom_into = move |id: &str| {
        gui::untracked(|| {
            data.with(|p| {
                let group = match find(p, id) {
                    Some((g, None)) if !g.children.is_empty() => Some(g.id.clone()),
                    Some((_, Some(g))) => Some(g.id.clone()),
                    _ => None,
                };
                if group.is_some() && zoom.get_untracked().is_none() {
                    zoom.set(group);
                }
            });
        });
    };
    let hit = move |x: f32, y: f32| {
        lay.with(|l| {
            l.1.iter()
                .find(|t| x >= t.rect.0 && x <= t.rect.0 + t.rect.2 && y >= t.rect.1 && y <= t.rect.1 + t.rect.3)
                .map(|t| t.id.clone())
        })
    };
    let keys = move |e: &gui::KeyEvent| -> bool {
        let l = lay.get_untracked();
        let cur = at.get_untracked().and_then(|a| l.1.iter().position(|t| t.id == a));
        let dir = match &e.key {
            Key::Named(NamedKey::ArrowLeft) => Some((-1.0, 0.0)),
            Key::Named(NamedKey::ArrowRight) => Some((1.0, 0.0)),
            Key::Named(NamedKey::ArrowUp) => Some((0.0, -1.0)),
            Key::Named(NamedKey::ArrowDown) => Some((0.0, 1.0)),
            Key::Named(NamedKey::Enter) => {
                if let Some(a) = at.get_untracked() {
                    zoom_into(&a);
                    return true;
                }
                return false;
            }
            Key::Named(NamedKey::Escape | NamedKey::Backspace) => {
                if zoom.get_untracked().is_some() {
                    zoom.set(None);
                    return true;
                }
                if at.get_untracked().is_some() {
                    at.set(None);
                    return true;
                }
                return false;
            }
            _ => None,
        };
        let Some((dx, dy)) = dir else { return false };
        let next = match cur {
            None => (!l.1.is_empty()).then_some(0),
            Some(i) => nearest(&l.1, i, dx, dy).or(Some(i)),
        };
        if let Some(t) = next.and_then(|i| l.1.get(i)) {
            at.set(Some(t.id.clone()));
        }
        true
    };
    let i = Interaction::new();
    on_focus(i, move || {
        if at.get_untracked().is_none() {
            at.set(lay.get_untracked().1.first().map(|t| t.id.clone()));
        }
    });
    super::parts::draw_in(
        plot_box("treemap-chart-plot", c, size, move || data.with(summary), i)
            .height(move || data.with(|p| p.chart.height.unwrap_or(320.0)))
            .overflow(Overflow::Hidden)
            .on_pointer_move(move |e| {
                let h = hit(e.x - e.bounds.x, e.y - e.bounds.y);
                if at.get_untracked() != h {
                    at.set(h);
                }
            })
            .on_hover(move |on| {
                if !on {
                    at.set(None);
                }
            })
            .on_click(move |e| {
                if let Some(id) = hit(e.x - e.bounds.x, e.y - e.bounds.y) {
                    zoom_into(&id);
                }
            })
            .on_key_down(keys)
            .child(gui::div().size(pct(100.0)).child(figures).child(headers).child(labels)),
        0.56,
    )
}
