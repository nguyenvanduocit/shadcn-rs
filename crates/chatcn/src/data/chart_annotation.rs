//! Chart annotation: a line chart with callouts. Each label tries above, below and beside its point and moves
//! further out, with a leader line, only when it has to; higher priority callouts (anomalies, then events) keep the
//! best slots ([`place_labels`]). Callouts are toggle buttons in one tab stop: Left and Right move in time, Enter or
//! Space selects or clears, Escape clears; the selected callout's detail sits below in a polite live region and the
//! rest dim. Kinds differ by shape (ring, rule, dot) and icon as well as colour. Placement is computed, not
//! animated.

use std::rc::Rc;

use gui::component::{each, once};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Computed, Element, Icon, Key, NamedKey, Role, Signal, Toggled, icon, text_bound};

use super::parts::{
    CardOf, ChartCommon, Charted, TextTable, canvas, card_of, chart_card, chart_color, fill, fl, format_amount,
    plot_box, px32, stroke,
};
use crate::theme::{ChatcnTokens, use_chatcn};

/// A point of the line.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct AnnotationPoint {
    /// Its x label (`12 Oct`).
    pub x: String,
    /// Its value.
    pub y: f64,
}

impl AnnotationPoint {
    /// `y` at `x`.
    #[must_use]
    pub fn new(x: impl Into<String>, y: f64) -> Self {
        Self { x: x.into(), y }
    }
}

/// What a callout marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AnnotationKind {
    /// Something wrong: amber, a ring.
    Anomaly,
    /// Something that happened: blue, a rule.
    Event,
    /// A remark: gray, a dot.
    #[default]
    Note,
}

impl AnnotationKind {
    fn rank(self) -> u8 {
        match self {
            Self::Anomaly => 0,
            Self::Event => 1,
            Self::Note => 2,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Anomaly => "Anomaly",
            Self::Event => "Event",
            Self::Note => "Note",
        }
    }

    fn color(self, t: &ChatcnTokens) -> gui::Color {
        match self {
            Self::Anomaly => t.status.amber.fg,
            Self::Event => t.status.blue.fg,
            Self::Note => t.fg_muted,
        }
    }
}

/// A callout.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ChartAnnotation {
    /// Unique among the callouts.
    pub id: String,
    /// The x it marks.
    pub x: String,
    /// What it marks.
    pub kind: AnnotationKind,
    /// Its title.
    pub title: String,
    /// What the live region says when it is selected.
    pub detail: Option<String>,
    /// Higher keeps better slots; ties go by kind.
    pub priority: i32,
}

impl ChartAnnotation {
    /// Callout `id` at `x` titled `title`.
    #[must_use]
    pub fn new(id: impl Into<String>, x: impl Into<String>, kind: AnnotationKind, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            x: x.into(),
            kind,
            title: title.into(),
            ..Self::default()
        }
    }

    setters!(detail: Option<String>, priority: i32);
}

/// A label to place: its anchor point, its size and its priority (higher first).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelRequest {
    /// The point it marks.
    pub anchor: (f32, f32),
    /// Its width and height.
    pub size: (f32, f32),
    /// Higher keeps better slots.
    pub priority: i32,
}

/// Where a label went: its left top, and whether it moved out far enough to need a leader line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelPlace {
    /// Left, top.
    pub at: (f32, f32),
    /// Drawn with a leader line to its anchor.
    pub leader: bool,
}

fn overlaps(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// Place labels in `bounds` (`w`, `h`) around their anchors, highest priority first: above, below, right, left at
/// 8 px, then the same further out (with a leader) until each finds a slot clear of placed labels and of
/// `obstacles` (points, as small boxes). A label with no clear slot takes its least crowded one.
#[must_use]
pub fn place_labels(requests: &[LabelRequest], obstacles: &[(f32, f32)], bounds: (f32, f32)) -> Vec<LabelPlace> {
    let mut order: Vec<usize> = (0..requests.len()).collect();
    order.sort_by(|a, b| {
        let (pa, pb) = (
            requests.get(*a).map_or(0, |r| r.priority),
            requests.get(*b).map_or(0, |r| r.priority),
        );
        pb.cmp(&pa).then(a.cmp(b))
    });
    let mut placed: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut out = vec![
        LabelPlace {
            at: (0.0, 0.0),
            leader: false
        };
        requests.len()
    ];
    let obstacle_boxes: Vec<(f32, f32, f32, f32)> =
        obstacles.iter().map(|(x, y)| (x - 3.0, y - 3.0, 6.0, 6.0)).collect();
    for i in order {
        let Some(r) = requests.get(i) else { continue };
        let ((ax, ay), (w, h)) = (r.anchor, r.size);
        let mut best: Option<((f32, f32), bool, usize)> = None;
        'search: for ring in 0..6_u8 {
            let d = 8.0 + f32::from(ring) * 18.0;
            for (dx, dy) in [(-w / 2.0, -d - h), (-w / 2.0, d), (d, -h / 2.0), (-d - w, -h / 2.0)] {
                let x = (ax + dx).clamp(0.0, (bounds.0 - w).max(0.0));
                let y = (ay + dy).clamp(0.0, (bounds.1 - h).max(0.0));
                let b = (x, y, w, h);
                let hits = placed
                    .iter()
                    .chain(&obstacle_boxes)
                    .filter(|o| overlaps(b, **o))
                    .count();
                if hits == 0 {
                    best = Some(((x, y), ring > 0, 0));
                    break 'search;
                }
                if best.is_none_or(|(_, _, h0)| hits < h0) {
                    best = Some(((x, y), ring > 0, hits));
                }
            }
        }
        if let (Some((at, leader, _)), Some(o)) = (best, out.get_mut(i)) {
            *o = LabelPlace { at, leader };
            placed.push((at.0, at.1, w, h));
        }
    }
    out
}

/// An annotated chart's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct AnnotatedChartProps {
    /// The line.
    pub data: Vec<AnnotationPoint>,
    /// The callouts.
    pub annotations: Vec<ChartAnnotation>,
    /// Caption and states.
    pub chart: ChartCommon,
}

impl AnnotatedChartProps {
    setters!(data: Vec<AnnotationPoint>, annotations: Vec<ChartAnnotation>);
    common_setters!();

    /// The callouts in time order (by their x's position in the data).
    fn in_time(&self) -> Vec<ChartAnnotation> {
        let mut v: Vec<(usize, ChartAnnotation)> = self
            .annotations
            .iter()
            .filter_map(|a| Some((self.data.iter().position(|d| d.x == a.x)?, a.clone())))
            .collect();
        v.sort_by_key(|(i, _)| *i);
        v.into_iter().map(|(_, a)| a).collect()
    }
}

impl Charted for AnnotatedChartProps {
    fn chart(&self) -> &ChartCommon {
        &self.chart
    }
}

/// An annotated chart being built.
#[must_use = "a chart does nothing until placed"]
pub struct AnnotatedChart {
    props: Rc<gui::value::Value<AnnotatedChartProps>>,
    active: Bind<Option<String>>,
}

/// The annotated chart of `props` (a value or a closure; every field may change while mounted).
pub fn annotated_chart<M>(props: impl IntoValue<AnnotatedChartProps, M>) -> AnnotatedChart {
    AnnotatedChart {
        props: Rc::new(props.into_value()),
        active: Bind::default_value(None),
    }
}

impl AnnotatedChart {
    /// The selected callout is the caller's.
    pub fn active(mut self, m: impl Into<gui::Model<Option<String>>>) -> Self {
        self.active = self.active.with_model(m);
        self
    }

    /// The selected callout at the start.
    pub fn default_active(mut self, id: impl Into<String>) -> Self {
        self.active = self.active.with_default(Some(id.into()));
        self
    }

    /// Hears the selection change.
    pub fn on_active_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.active = self.active.on_change(f);
        self
    }
}

const LABEL_H: f32 = 22.0;
const PAD: f32 = 12.0;

/// The geometry: each point's pixel position in `w` × `h`.
fn points(p: &AnnotatedChartProps, w: f32, h: f32) -> Vec<(f32, f32)> {
    let n = p.data.len();
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for d in &p.data {
        lo = lo.min(d.y);
        hi = hi.max(d.y);
    }
    if lo > hi {
        return Vec::new();
    }
    let span = (hi - lo).max(1e-9);
    let top = LABEL_H + PAD + 8.0;
    p.data
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let x = PAD + (w - 2.0 * PAD) * px32(fl(i)) / px32(fl(n.saturating_sub(1).max(1)));
            let y = top + (h - top - PAD) * px32((hi - d.y) / span);
            (x, y)
        })
        .collect()
}

/// Each callout's anchor, label box and place, in time order.
fn placements(p: &AnnotatedChartProps, w: f32, h: f32) -> Vec<PlacedCallout> {
    let pts = points(p, w, h);
    let notes = p.in_time();
    let reqs: Vec<LabelRequest> = notes
        .iter()
        .map(|a| {
            let i = p.data.iter().position(|d| d.x == a.x).unwrap_or(0);
            let anchor = pts.get(i).copied().unwrap_or((0.0, 0.0));
            let width = (px32(fl(a.title.chars().count())) * 6.6 + 34.0).min(w * 0.6);
            LabelRequest {
                anchor,
                size: (width, LABEL_H),
                priority: a
                    .priority
                    .saturating_mul(10)
                    .saturating_add(i32::from(2_u8.saturating_sub(a.kind.rank()))),
            }
        })
        .collect();
    let places = place_labels(&reqs, &pts, (w, h));
    notes
        .into_iter()
        .zip(reqs)
        .zip(places)
        .map(|((a, r), pl)| (a, r.anchor, pl, r.size.0))
        .collect()
}

impl IntoElement for AnnotatedChart {
    fn into_element(self) -> Element {
        let source = self.props;
        let bind = self.active;
        once::component(move || {
            let c = use_chatcn();
            let src = source.clone();
            let data = Computed::new(move || crate::read(&src));
            let active = once::use_model(bind);
            let size = Signal::new((0.0_f32, 0.0_f32));
            // The roving stop among the callouts (by id), apart from the selection.
            let cursor: Signal<Option<String>> = Signal::new(None);
            let lay = Computed::new(move || {
                let (w, h) = size.get();
                Rc::new(data.with(|p| placements(p, w, h)))
            });
            // A selection on an id the data no longer has is cleared.
            let _ = gui::watch(
                move || data.with(|p| p.annotations.iter().map(|a| a.id.clone()).collect::<Vec<_>>()),
                move |ids, _| {
                    if active.get_untracked().flatten().is_some_and(|a| !ids.contains(&a)) && !active.is_controlled() {
                        active.set(None);
                    }
                    if cursor.get_untracked().is_some_and(|a| !ids.contains(&a)) {
                        cursor.set(None);
                    }
                },
            );
            let card = card_of(
                c,
                data,
                source,
                CardOf {
                    name: names!("chart-annotation"),
                    height: 260.0,
                    empty: |p| p.data.is_empty(),
                    headline: Rc::new(|_| None),
                    readout: Rc::new(move || {
                        data.with(|p| {
                            active
                                .get()
                                .flatten()
                                .and_then(|id| p.annotations.iter().find(|a| a.id == id))
                                .map_or_else(
                                    || "Select a callout for its detail".to_owned(),
                                    |a| {
                                        format!(
                                            "{} on {}: {}{}",
                                            a.kind.word(),
                                            a.x,
                                            a.title,
                                            a.detail.as_ref().map(|d| format!(". {d}")).unwrap_or_default()
                                        )
                                    },
                                )
                        })
                    }),
                    table: Rc::new(|p: &AnnotatedChartProps| TextTable {
                        head: vec!["Day".into(), "Value".into(), "Callout".into()],
                        end: vec![false, true, false],
                        rows: p
                            .data
                            .iter()
                            .map(|d| {
                                vec![
                                    d.x.clone(),
                                    format_amount(d.y, &p.chart.value_format, &p.chart.unit),
                                    p.annotations
                                        .iter()
                                        .filter(|a| a.x == d.x)
                                        .map(|a| format!("{}: {}", a.kind.word(), a.title))
                                        .collect::<Vec<_>>()
                                        .join("; "),
                                ]
                            })
                            .collect(),
                    }),
                },
            );
            chart_card(card, None, move || plot(data, lay, active, cursor, size))
        })
        .into_element()
    }
}

type PlacedCallout = (ChartAnnotation, (f32, f32), LabelPlace, f32);

fn plot(
    data: Computed<AnnotatedChartProps>,
    lay: Computed<Rc<Vec<PlacedCallout>>>,
    active: once::UseModel<Option<String>>,
    cursor: Signal<Option<String>>,
    size: Signal<(f32, f32)>,
) -> gui::Div {
    let c = use_chatcn();
    let figs = canvas(move || {
        let t = c.get();
        let (w, h) = size.get();
        let sel = active.get().flatten();
        data.with(|p| {
            let pts = points(p, w, h);
            let mut out = Vec::new();
            let mut line = gui::Path::builder();
            for (i, (x, y)) in pts.iter().enumerate() {
                line = if i == 0 {
                    line.move_to(*x, *y)
                } else {
                    line.line_to(*x, *y)
                };
            }
            if pts.len() > 1 {
                out.push(stroke(line, chart_color(&t, 1), 2.0, None));
            }
            lay.with(|l| {
                for (a, (ax, ay), place, w) in l.iter() {
                    let dim = sel.as_ref().is_some_and(|s| s != &a.id);
                    let col = if dim {
                        a.kind.color(&t).opacity(0.35)
                    } else {
                        a.kind.color(&t)
                    };
                    match a.kind {
                        AnnotationKind::Anomaly => out.push(stroke(gui::Path::circle(*ax, *ay, 6.0), col, 1.5, None)),
                        AnnotationKind::Event => out.push(stroke(
                            gui::Path::builder().move_to(*ax, LABEL_H).line_to(*ax, h - PAD),
                            col,
                            1.0,
                            Some(&[3.0, 3.0]),
                        )),
                        AnnotationKind::Note => out.push(fill(gui::Path::circle(*ax, *ay, 3.5), col)),
                    }
                    if place.leader {
                        let (lx, ly) = (place.at.0 + w / 2.0, place.at.1 + LABEL_H / 2.0);
                        out.push(stroke(
                            gui::Path::builder().move_to(*ax, *ay).line_to(lx, ly),
                            col,
                            1.0,
                            None,
                        ));
                    }
                }
            });
            out
        })
    })
    .position(Position::Absolute)
    .left(0.0)
    .top(0.0)
    .size(pct(100.0))
    .pass_through();
    let stop = move || {
        let current = cursor.get().or_else(|| active.get().flatten());
        lay.with(|labels| {
            current
                .filter(|id| labels.iter().any(|label| &label.0.id == id))
                .or_else(|| labels.first().map(|label| label.0.id.clone()))
        })
    };
    let focus = Interaction::new();
    let callouts = each(
        move || lay.with(|l| l.iter().map(|e| e.0.id.clone()).collect::<Vec<_>>()),
        Clone::clone,
        move |row| {
            let id = row.key();
            let entry = {
                let id = id.clone();
                move || lay.with(|l| l.iter().find(|e| e.0.id == id).cloned())
            };
            let entry = Rc::new(entry);
            let (e1, e2, e3, e4, e5, e6) = (
                entry.clone(),
                entry.clone(),
                entry.clone(),
                entry.clone(),
                entry.clone(),
                entry,
            );
            let (id1, id2, id3, id4) = (id.clone(), id.clone(), id.clone(), id);
            let on = move || active.get().flatten().as_deref() == Some(id1.as_str());
            let on = Rc::new(on);
            let (o1, o2) = (on.clone(), on);
            let handle = gui::FocusHandle::new();
            let callout = Interaction::new();
            let target = id2.clone();
            let _focus = gui::watch(
                move || cursor.get(),
                move |next, _| {
                    if next.as_ref() == Some(&target) && gui::untracked(|| focus.focus_within()) {
                        handle.focus();
                    }
                },
            );
            gui::div()
                .named("chart-annotation-callout")
                .role(Role::Button)
                .interaction(callout)
                .track_focus(handle)
                .tab_stop(move || stop().as_deref() == Some(id2.as_str()))
                .aria_pressed(move || Some(if o1() { Toggled::True } else { Toggled::False }))
                .aria_label(move || e1().map(|(a, ..)| format!("{}: {}", a.kind.word(), a.title)))
                .position(Position::Absolute)
                .left(move || e2().map_or(0.0, |e| e.2.at.0))
                .top(move || e3().map_or(0.0, |e| e.2.at.1))
                .width(move || e4().map_or(0.0, |e| e.3))
                .height(LABEL_H)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .padding_x(6.0)
                .radius(LABEL_H / 2.0)
                .border(1.0)
                .icon_size(12.0)
                .text_size(11.0)
                .cursor(Cursor::Pointer)
                .overflow(Overflow::Hidden)
                .border_color(move || {
                    let t = c.get();
                    e5().map_or(t.border, |e| e.0.kind.color(&t))
                })
                .background(move || if o2() { c.get().fill_active } else { c.get().card })
                .opacity(move || {
                    let sel = active.get().flatten();
                    if sel.is_some() && sel.as_deref() != Some(id3.as_str()) {
                        0.45
                    } else {
                        1.0
                    }
                })
                .transition(Properties::OPACITY)
                .duration_ms(150.0)
                .ring(move || callout.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    handle.focus();
                    let now = active.get_untracked().flatten();
                    cursor.set(Some(id4.clone()));
                    active.set(if now.as_deref() == Some(id4.as_str()) {
                        None
                    } else {
                        Some(id4.clone())
                    });
                })
                .child(gui::component::dynamic_view(
                    move || e6().map(|e| e.0.kind).unwrap_or_default(),
                    |k: &AnnotationKind| {
                        icon(match k {
                            AnnotationKind::Anomaly => Icon::TriangleAlert,
                            AnnotationKind::Event => Icon::Info,
                            AnnotationKind::Note => Icon::Info,
                        })
                        .aria_hidden(true)
                    },
                ))
                .child(
                    text_bound({
                        let entry = row.key();
                        move || {
                            lay.with(|l| {
                                l.iter()
                                    .find(|e| e.0.id == entry)
                                    .map(|e| e.0.title.clone())
                                    .unwrap_or_default()
                            })
                        }
                    })
                    .line_clamp(1),
                )
        },
    );
    let keys = move |e: &gui::KeyEvent| -> bool {
        let ids: Vec<String> = lay.get_untracked().iter().map(|e| e.0.id.clone()).collect();
        if ids.is_empty() {
            return false;
        }
        let cur = gui::untracked(stop);
        let at = cur.as_ref().and_then(|c| ids.iter().position(|i| i == c)).unwrap_or(0);
        match &e.key {
            Key::Named(NamedKey::ArrowRight) => {
                cursor.set(ids.get(at.saturating_add(1).min(ids.len().saturating_sub(1))).cloned());
            }
            Key::Named(NamedKey::ArrowLeft) => cursor.set(ids.get(at.saturating_sub(1)).cloned()),
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                let id = ids.get(at).cloned();
                let now = active.get_untracked().flatten();
                active.set(if now == id { None } else { id });
            }
            Key::Named(NamedKey::Escape) if active.get_untracked().flatten().is_some() => active.set(None),
            _ => return false,
        }
        true
    };
    plot_box(
        "chart-annotation-plot",
        c,
        size,
        move || {
            data.with(|p| {
                let notes: Vec<String> = p
                    .in_time()
                    .iter()
                    .map(|a| format!("{} on {}: {}", a.kind.word(), a.x, a.title))
                    .collect();
                format!(
                    "{}. Line chart of {} points with {} callouts. {}",
                    if p.chart.title.is_empty() {
                        "Chart"
                    } else {
                        &p.chart.title
                    },
                    p.data.len(),
                    notes.len(),
                    notes.join("; ")
                )
            })
        },
        focus,
    )
    .tab_stop(move || lay.with(|l| l.is_empty()))
    .height(move || data.with(|p| p.chart.height.unwrap_or(260.0)))
    .on_key_down(keys)
    .child(figs)
    .child(
        gui::div()
            .role(Role::Group)
            .aria_label("Callouts")
            .size(pct(100.0))
            .child(callouts),
    )
}
