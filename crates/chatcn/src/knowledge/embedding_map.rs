//! A 2D projection of chunks: clusters in chart colours, the query as a point and lines to the neighbours it
//! retrieved, best first, the top five with rank labels. A miss is easy to spot: the right chunk sits in another
//! cluster with no line to it. The map keeps the data's aspect so distances stay honest, and draws every point in
//! one retained drawing.
//!
//! The map is an image with a summary; the neighbour list beside it carries the same data as buttons. Keys on the
//! map: the arrows pan, + and - zoom, 0 fits all points, Escape clears the pinned point. Tab goes zoom buttons,
//! cluster toggles, then the neighbour list. Dragging pans. When a query lands its lines fade in.

use gui::component::{dynamic_view, each, once, show};
use gui::list::{ListRow, ListState, virtual_each};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Color, Computed, Div, DragPhase, Element, Figure, Icon, Key, KeyEvent, Model, NamedKey, Role,
    Signal, div, icon, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::data::parts::{canvas, chart_color, fill, fl, label_at, px32, stroke};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// A chunk projected to 2D.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EmbeddingPoint {
    /// Unique id.
    pub id: String,
    /// Projected x.
    pub x: f64,
    /// Projected y.
    pub y: f64,
    /// Its cluster's id.
    pub cluster: Option<String>,
    /// Where the chunk comes from.
    pub source: Option<String>,
    /// The chunk's text.
    pub text: Option<String>,
}

// Coordinates come from a projection and are compared as given; equality is total for the finite values drawn.
impl Eq for EmbeddingPoint {}

impl EmbeddingPoint {
    /// A point.
    #[must_use]
    pub fn new(id: impl Into<String>, x: f64, y: f64) -> Self {
        Self {
            id: id.into(),
            x,
            y,
            cluster: None,
            source: None,
            text: None,
        }
    }
    setters!(cluster: Option<String>, source: Option<String>, text: Option<String>);
}

/// A cluster.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EmbeddingCluster {
    /// Unique id.
    pub id: String,
    /// Its name.
    pub label: String,
    /// Chart colour 1 to 6; by position when not given.
    pub color: Option<usize>,
}

impl EmbeddingCluster {
    /// A cluster.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            color: None,
        }
    }
    setters!(color: Option<usize>);
}

/// The query, projected into the same space.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EmbeddingQuery {
    /// The query.
    pub text: String,
    /// Projected x.
    pub x: f64,
    /// Projected y.
    pub y: f64,
}

impl EmbeddingQuery {
    /// A query at a point.
    #[must_use]
    pub fn new(text: impl Into<String>, x: f64, y: f64) -> Self {
        Self {
            text: text.into(),
            x,
            y,
        }
    }
}

/// A retrieved neighbour.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EmbeddingNeighbor {
    /// The point's id.
    pub id: String,
    /// Its similarity.
    pub score: f64,
}

impl Eq for EmbeddingNeighbor {}

impl EmbeddingNeighbor {
    /// A neighbour.
    #[must_use]
    pub fn new(id: impl Into<String>, score: f64) -> Self {
        Self { id: id.into(), score }
    }
}

/// The projection and the query.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EmbeddingMapProps {
    /// The points.
    pub points: Vec<EmbeddingPoint>,
    /// The clusters.
    pub clusters: Vec<EmbeddingCluster>,
    /// The query.
    pub query: Option<EmbeddingQuery>,
    /// Neighbours, best first.
    pub neighbors: Vec<EmbeddingNeighbor>,
    /// Projecting.
    pub loading: bool,
    /// How far the projection is, 0 to 1.
    pub progress: Option<f64>,
    /// What failed.
    pub error: Option<String>,
    /// The projection, for the header (`UMAP, 15 neighbors`).
    pub method: Option<String>,
    /// The plot's height.
    pub height: f32,
}

impl Default for EmbeddingMapProps {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            clusters: Vec::new(),
            query: None,
            neighbors: Vec::new(),
            loading: false,
            progress: None,
            error: None,
            method: None,
            height: 360.0,
        }
    }
}

impl EmbeddingMapProps {
    setters!(
        points: Vec<EmbeddingPoint>, clusters: Vec<EmbeddingCluster>, query: Option<EmbeddingQuery>,
        neighbors: Vec<EmbeddingNeighbor>, loading: bool, progress: Option<f64>, error: Option<String>,
        method: Option<String>, height: f32,
    );

    fn cluster_color(&self, t: &ChatcnTokens, id: Option<&str>) -> Color {
        let at = id.and_then(|id| self.clusters.iter().position(|c| c.id == id));
        match at {
            Some(i) => chart_color(
                t,
                self.clusters
                    .get(i)
                    .and_then(|c| c.color)
                    .unwrap_or(i.saturating_add(1)),
            ),
            None => t.fg_subtle,
        }
    }
    fn point(&self, id: &str) -> Option<&EmbeddingPoint> {
        self.points.iter().find(|p| p.id == id)
    }
    fn count(&self, cluster: &str) -> usize {
        self.points
            .iter()
            .filter(|p| p.cluster.as_deref() == Some(cluster))
            .count()
    }
}

/// How data maps to the plot: the fitted scale and centre, then the view's zoom and pan.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    cx: f64,
    cy: f64,
    scale: f64,
    w: f32,
    h: f32,
    zoom: f32,
    pan: (f32, f32),
}

impl Frame {
    /// Fit `points` (and the query) in a `w` by `h` plot, keeping the aspect.
    fn fit(p: &EmbeddingMapProps, w: f32, h: f32, zoom: f32, pan: (f32, f32)) -> Self {
        let xs = p
            .points
            .iter()
            .map(|q| (q.x, q.y))
            .chain(p.query.iter().map(|q| (q.x, q.y)));
        let finite: Vec<(f64, f64)> = xs.filter(|(x, y)| x.is_finite() && y.is_finite()).collect();
        let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for (x, y) in &finite {
            x0 = x0.min(*x);
            x1 = x1.max(*x);
            y0 = y0.min(*y);
            y1 = y1.max(*y);
        }
        if finite.is_empty() {
            (x0, x1, y0, y1) = (0.0, 1.0, 0.0, 1.0);
        }
        let (dx, dy) = ((x1 - x0).max(1e-9), (y1 - y0).max(1e-9));
        let scale = (f64::from(w) / dx).min(f64::from(h) / dy) * 0.88;
        Self {
            cx: (x0 + x1) / 2.0,
            cy: (y0 + y1) / 2.0,
            scale,
            w,
            h,
            zoom,
            pan,
        }
    }
    fn at(&self, x: f64, y: f64) -> (f32, f32) {
        let z = f64::from(self.zoom);
        (
            self.w / 2.0 + px32((x - self.cx) * self.scale * z) + self.pan.0,
            self.h / 2.0 + px32((y - self.cy) * self.scale * z) + self.pan.1,
        )
    }
}

/// A map of chunk embeddings; see [`embedding_map`].
#[must_use]
pub struct EmbeddingMap {
    props: Value<EmbeddingMapProps>,
    selected: Bind<Option<String>>,
    hidden: Bind<Vec<String>>,
    on_retry: Option<Callback<()>>,
}

/// A 2D projection of chunks with the query and its neighbours.
pub fn embedding_map<M>(props: impl IntoValue<EmbeddingMapProps, M>) -> EmbeddingMap {
    EmbeddingMap {
        props: props.into_value(),
        selected: Bind::default_value(None),
        hidden: Bind::default_value(Vec::new()),
        on_retry: None,
    }
}

impl EmbeddingMap {
    /// Bind the pinned point.
    pub fn selected(mut self, model: impl Into<Model<Option<String>>>) -> Self {
        self.selected = self.selected.with_model(model);
        self
    }
    /// The pinned point at mount, kept by the map.
    pub fn default_selected(mut self, id: Option<String>) -> Self {
        self.selected = self.selected.with_default(id);
        self
    }
    /// Hear the pinned point change.
    pub fn on_selected_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.selected = self.selected.on_change(f);
        self
    }
    /// Bind the hidden clusters.
    pub fn hidden_clusters(mut self, model: impl Into<Model<Vec<String>>>) -> Self {
        self.hidden = self.hidden.with_model(model);
        self
    }
    /// The hidden clusters at mount, kept by the map.
    pub fn default_hidden_clusters(mut self, ids: Vec<String>) -> Self {
        self.hidden = self.hidden.with_default(ids);
        self
    }
    /// Hear the hidden clusters change.
    pub fn on_hidden_clusters_change(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.hidden = self.hidden.on_change(f);
        self
    }
    /// Retry a failed projection.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<EmbeddingMapProps>,
    selected: once::UseModel<Option<String>>,
    hidden: once::UseModel<Vec<String>>,
    zoom: Signal<f32>,
    pan: Signal<(f32, f32)>,
    size: Signal<(f32, f32)>,
}

impl Cx {
    fn frame(self) -> Frame {
        let (w, h) = self.size.get();
        let (z, pan) = (self.zoom.get(), self.pan.get());
        self.data.with(|p| Frame::fit(p, w, h, z, pan))
    }
    fn shown(self, cluster: Option<&str>) -> bool {
        cluster.is_none_or(|c| !self.hidden.with(|h| h.iter().any(|x| x == c)).unwrap_or_default())
    }
    fn zoom_by(self, f: f32) {
        self.zoom.set((self.zoom.get_untracked() * f).clamp(0.5, 8.0));
    }
    fn fit(self) {
        self.zoom.set(1.0);
        self.pan.set((0.0, 0.0));
    }
}

impl IntoElement for EmbeddingMap {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let cx = Cx {
                c: use_chatcn(),
                data,
                selected: once::use_model(self.selected.clone()),
                hidden: once::use_model(self.hidden.clone()),
                zoom: Signal::new(1.0),
                pan: Signal::new((0.0, 0.0)),
                size: Signal::new((0.0, 0.0)),
            };
            let c = cx.c;
            // A pinned point that left the data is no longer pinned.
            let selected = cx.selected;
            let _prune = gui::watch(
                move || data.with(|p| p.points.iter().map(|q| q.id.clone()).collect::<Vec<_>>()),
                move |ids, _| {
                    if selected.get_untracked().flatten().is_some_and(|s| !ids.contains(&s)) {
                        selected.set(None);
                    }
                },
            );
            let state = Computed::new(move || {
                data.with(|p| {
                    if p.error.is_some() {
                        2_u8
                    } else if p.loading {
                        1
                    } else if p.points.is_empty() {
                        3
                    } else {
                        0
                    }
                })
            });
            let retry = self.on_retry;
            div()
                .named("embedding-map")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .background(move || c.get().card)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.lg)
                .overflow(Overflow::Hidden)
                .child(header(cx))
                .child(dynamic_view(
                    move || state.get(),
                    move |s: &u8| match s {
                        0 => body(cx).into_element(),
                        1 => placeholder(cx, Placeholder::Loading, None).into_element(),
                        2 => placeholder(cx, Placeholder::Failed, retry.clone()).into_element(),
                        _ => placeholder(cx, Placeholder::Empty, None).into_element(),
                    },
                ))
                .into_element()
        })
        .into_element()
    }
}

fn tool(cx: Cx, name: &'static str, label: &'static str, glyph: Icon, f: impl Fn() + 'static) -> Div {
    let c = cx.c;
    let i = Interaction::new();
    div()
        .named(name)
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(label)
        .disabled(move || cx.data.with(|p| p.points.is_empty() || p.loading || p.error.is_some()))
        .size(24.0)
        .hit_slop(10.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .icon_size(14.0)
        .radius(move || c.get().radius.sm)
        .cursor(Cursor::Pointer)
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_subtle })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| f())
        .child(icon(glyph).aria_hidden(true))
}

fn header(cx: Cx) -> Div {
    let Cx { c, data, .. } = cx;
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .padding_x(16.0)
        .padding_y(12.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .child(
                    text_bound(|| "Embedding space".to_owned())
                        .text_size(14.0)
                        .font_weight(500),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            let mut parts = vec![
                                format!("{} chunks", p.points.len()),
                                format!("{} clusters", p.clusters.len()),
                            ];
                            parts.extend(p.method.clone());
                            parts.join(" · ")
                        })
                    })
                    .named("embedding-map-summary")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(tool(cx, "embedding-map-zoom-out", "Zoom out", Icon::Minus, move || {
            cx.zoom_by(1.0 / 1.25)
        }))
        .child(
            text_bound(move || format!("{}%", super::search_parts::round(f64::from(cx.zoom.get()) * 100.0)))
                .named("embedding-map-zoom")
                .width(40.0)
                .text_align(TextAlign::Center)
                .text_size(12.0)
                .tabular_nums(true)
                .text_color(move || c.get().fg_muted),
        )
        .child(tool(cx, "embedding-map-zoom-in", "Zoom in", Icon::Plus, move || {
            cx.zoom_by(1.25)
        }))
        .child(tool(
            cx,
            "embedding-map-fit",
            "Fit all points",
            Icon::Frame,
            move || cx.fit(),
        ))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Placeholder {
    Loading,
    Failed,
    Empty,
}

fn placeholder(cx: Cx, kind: Placeholder, retry: Option<Callback<()>>) -> Div {
    let Cx { c, data, .. } = cx;
    let can_retry = retry.is_some();
    div()
        .named("embedding-map-placeholder")
        .role(Role::Status)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .gap(10.0)
        .height(move || data.with(|p| p.height))
        .child(
            text_bound(move || {
                data.with(|p| match kind {
                    Placeholder::Loading => match p.progress {
                        Some(f) => format!("Projecting {}%", super::search_parts::round(f.clamp(0.0, 1.0) * 100.0)),
                        None => "Projecting".to_owned(),
                    },
                    Placeholder::Failed => p.error.clone().unwrap_or_default(),
                    Placeholder::Empty => "No chunks to project yet".to_owned(),
                })
            })
            .named("embedding-map-message")
            .text_size(13.0)
            .text_color(move || {
                if kind == Placeholder::Failed {
                    c.get().status.red.fg
                } else {
                    c.get().fg_muted
                }
            }),
        )
        .child(show(
            move || kind == Placeholder::Loading && data.with(|p| p.progress.is_some()),
            move || {
                shadcn::progress(move || px32(data.with(|p| p.progress.unwrap_or_default().clamp(0.0, 1.0) * 100.0)))
                    .width(160.0)
            },
        ))
        .child(show(
            move || kind == Placeholder::Failed && can_retry,
            move || {
                let retry = retry.clone();
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("embedding-map-retry")
                    .child(gui::text("Retry"))
                    .on_click(move |_| {
                        if let Some(r) = &retry {
                            let _called = r.call(());
                        }
                    })
            },
        ))
}

/// The points layer: every visible point, the pinned one ringed.
fn points_layer(cx: Cx) -> Vec<Figure> {
    let t = cx.c.get();
    let f = cx.frame();
    let pinned = cx.selected.get().flatten();
    cx.data.with(|p| {
        let mut out = Vec::with_capacity(p.points.len().saturating_add(1));
        for q in &p.points {
            if !cx.shown(q.cluster.as_deref()) || !q.x.is_finite() || !q.y.is_finite() {
                continue;
            }
            let (x, y) = f.at(q.x, q.y);
            let color = p.cluster_color(&t, q.cluster.as_deref());
            out.push(fill(gui::Path::circle(x, y, 3.0), color.opacity(0.7)));
            if pinned.as_deref() == Some(q.id.as_str()) {
                out.push(stroke(gui::Path::circle(x, y, 6.5), t.fg, 1.5, None));
            }
        }
        out
    })
}

/// The query layer: lines to the neighbours, their rings, and the query mark.
fn query_layer(cx: Cx) -> Vec<Figure> {
    let t = cx.c.get();
    let f = cx.frame();
    cx.data.with(|p| {
        let Some(q) = &p.query else {
            return Vec::new();
        };
        let (qx, qy) = f.at(q.x, q.y);
        let mut out = Vec::new();
        for n in &p.neighbors {
            let Some(pt) = p.point(&n.id).filter(|pt| cx.shown(pt.cluster.as_deref())) else {
                continue;
            };
            let (x, y) = f.at(pt.x, pt.y);
            out.push(stroke(
                gui::Path::builder().move_to(qx, qy).line_to(x, y),
                t.fg_muted.opacity(0.6),
                1.0,
                None,
            ));
            out.push(fill(
                gui::Path::circle(x, y, 4.5),
                p.cluster_color(&t, pt.cluster.as_deref()),
            ));
            out.push(stroke(gui::Path::circle(x, y, 6.5), t.fg, 1.5, None));
        }
        out.push(fill(gui::Path::circle(qx, qy, 6.5), t.bg));
        out.push(stroke(gui::Path::circle(qx, qy, 6.5), t.fg, 1.5, None));
        out.push(fill(gui::Path::circle(qx, qy, 2.5), t.fg));
        out
    })
}

fn plot(cx: Cx) -> Div {
    let Cx {
        c,
        data,
        selected,
        zoom,
        pan,
        size,
        ..
    } = cx;
    let i = Interaction::new();
    let drag_from = Signal::new(None::<((f32, f32), (f32, f32))>);
    let keys = move |ev: &KeyEvent| {
        let step = 24.0;
        let (x, y) = pan.get_untracked();
        match &ev.key {
            Key::Named(NamedKey::ArrowLeft) => pan.set((x + step, y)),
            Key::Named(NamedKey::ArrowRight) => pan.set((x - step, y)),
            Key::Named(NamedKey::ArrowUp) => pan.set((x, y + step)),
            Key::Named(NamedKey::ArrowDown) => pan.set((x, y - step)),
            Key::Named(NamedKey::Escape) if selected.get_untracked().flatten().is_some() => selected.set(None),
            Key::Character(s) if s == "+" || s == "=" => cx.zoom_by(1.25),
            Key::Character(s) if s == "-" => cx.zoom_by(1.0 / 1.25),
            Key::Character(s) if s == "0" => cx.fit(),
            _ => return false,
        }
        true
    };
    // A press pins the nearest visible point within 8 px; a press on empty space unpins.
    let pick = move |x: f32, y: f32| {
        let f = cx.frame();
        let hit = data.with_untracked(|p| {
            p.points
                .iter()
                .filter(|q| cx.shown(q.cluster.as_deref()))
                .map(|q| {
                    let (px, py) = f.at(q.x, q.y);
                    ((px - x).hypot(py - y), q.id.clone())
                })
                .filter(|(d, _)| *d <= 8.0)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, id)| id)
        });
        selected.set(hit);
    };
    div()
        .named("embedding-map-plot")
        .interaction(i)
        .role(Role::Image)
        .focusable()
        .aria_label(move || {
            data.with(|p| {
                let q = p
                    .query
                    .as_ref()
                    .map(|q| format!(" Query: {}, {} neighbors.", q.text, p.neighbors.len()));
                Some(format!(
                    "Embedding map of {} chunks in {} clusters.{}",
                    p.points.len(),
                    p.clusters.len(),
                    q.unwrap_or_default()
                ))
            })
        })
        .position(Position::Relative)
        .flex_grow(1.0)
        .min_width(0.0)
        .height(move || data.with(|p| p.height))
        .overflow(Overflow::Hidden)
        .cursor(Cursor::Grab)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            let (w, h) = size.get_untracked();
            if (w - b.width).abs() > 0.5 || (h - b.height).abs() > 0.5 {
                size.set((b.width, b.height));
            }
        })
        .on_key_down(move |ev| keys(ev))
        .on_drag(move |e| match e.phase {
            DragPhase::Start => drag_from.set(Some(((e.x, e.y), pan.get_untracked()))),
            DragPhase::Move => {
                if let Some(((x0, y0), (px0, py0))) = drag_from.get_untracked() {
                    // A pan is not a click, but a press is not a pan until it moves past the slop: only then is its
                    // release kept from picking (or unpinning) what lies under it.
                    if (e.x - x0).hypot(e.y - y0) > primitives::carousel::CLICK_SLOP {
                        gui::interact::claim_press();
                    }
                    pan.set((px0 + e.x - x0, py0 + e.y - y0));
                }
            }
            DragPhase::End | DragPhase::Cancel => drag_from.set(None),
        })
        .on_click(move |e| pick(e.x - e.bounds.x, e.y - e.bounds.y))
        .child(
            canvas(move || points_layer(cx))
                .position(Position::Absolute)
                .inset(0.0)
                .aria_hidden(true)
                .pass_through(),
        )
        .child(dynamic_view(
            // The lines fade in when a query lands; a new query is a new layer.
            move || data.with(|p| p.query.as_ref().map(|q| q.text.clone())),
            move |_: &Option<String>| {
                div()
                    .position(Position::Absolute)
                    .inset(0.0)
                    .pass_through()
                    .aria_hidden(true)
                    .animation(crate::motion::fade_in(crate::motion::DISCLOSE))
                    .child(canvas(move || query_layer(cx)).position(Position::Absolute).inset(0.0))
                    .into_element()
            },
        ))
        .child(each(
            move || data.with(|p| p.clusters.clone()),
            |cl| cl.id.clone(),
            move |row| {
                let id = row.key();
                let id2 = id.clone();
                let centre = Computed::new(move || {
                    let f = cx.frame();
                    data.with(|p| {
                        let pts: Vec<&EmbeddingPoint> = p
                            .points
                            .iter()
                            .filter(|q| q.cluster.as_deref() == Some(id.as_str()))
                            .collect();
                        let n = fl(pts.len().max(1));
                        let (sx, sy) = pts.iter().fold((0.0, 0.0), |(a, b), q| (a + q.x, b + q.y));
                        f.at(sx / n, sy / n)
                    })
                });
                label_at(move || centre.get().0 - 24.0, move || centre.get().1 - 8.0)
                    .aria_hidden(true)
                    .opacity(move || if cx.shown(Some(id2.as_str())) { 1.0 } else { 0.0 })
                    .child(
                        text_bound(move || row.with_item(|cl| cl.label.clone()))
                            .text_size(11.0)
                            .font_weight(500)
                            .text_color(move || c.get().fg_muted),
                    )
            },
        ))
        .child(each(
            move || {
                data.with(|p| {
                    if p.query.is_some() {
                        p.neighbors.iter().take(5).cloned().collect()
                    } else {
                        Vec::new()
                    }
                })
            },
            |n| n.id.clone(),
            move |row| {
                let id = row.key();
                let at = Computed::new(move || {
                    let f = cx.frame();
                    data.with(|p| p.point(&id).map(|q| f.at(q.x, q.y)))
                });
                let rank = Computed::new(move || {
                    let id = row.key();
                    data.with(|p| {
                        p.neighbors
                            .iter()
                            .position(|n| n.id == id)
                            .map_or(0, |i| i.saturating_add(1))
                    })
                });
                label_at(
                    move || at.get().map_or(-100.0, |(x, _)| x + 8.0),
                    move || at.get().map_or(-100.0, |(_, y)| y - 16.0),
                )
                .aria_hidden(true)
                .child(
                    text_bound(move || rank.get().to_string())
                        .named("embedding-map-rank")
                        .text_size(11.0)
                        .font_weight(600)
                        .text_color(move || c.get().fg),
                )
            },
        ))
        .child(
            label_at(|| 12.0, move || data.with(|p| p.height) - 22.0)
                .aria_hidden(true)
                .child(
                    text_bound(|| "Drag to pan, + and - to zoom".to_owned())
                        .text_size(11.0)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child({
            // Zoom keeps whatever pan the view has; nothing else to set up.
            let _ = zoom;
            None::<Div>
        })
}

fn legend(cx: Cx) -> Div {
    let Cx { c, data, hidden, .. } = cx;
    div()
        .named("embedding-map-legend")
        .role(Role::Group)
        .aria_label("Clusters")
        .display(Display::Flex)
        .flex_wrap(true)
        .gap(4.0)
        .padding(8.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(each(
            move || data.with(|p| p.clusters.clone()),
            |cl| cl.id.clone(),
            move |row| {
                let i = Interaction::new();
                let id = row.key();
                let (id1, id2) = (id.clone(), id.clone());
                let on = Computed::new(move || cx.shown(Some(id1.as_str())));
                div()
                    .named("embedding-map-cluster")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_pressed(move || {
                        Some(if on.get() {
                            gui::Toggled::True
                        } else {
                            gui::Toggled::False
                        })
                    })
                    .aria_label(move || {
                        let n = data.with(|p| p.count(&id2));
                        Some(row.with_item(|cl| format!("{}, {n} chunks", cl.label)))
                    })
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .height(28.0)
                    .padding_x(8.0)
                    .radius(move || c.get().radius.sm)
                    .cursor(Cursor::Pointer)
                    .opacity(move || if on.get() { 1.0 } else { 0.5 })
                    .background(move || i.hovered().then(|| c.get().fill_hover))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| {
                        let id = id.clone();
                        hidden.update(move |h| {
                            if let Some(at) = h.iter().position(|x| *x == id) {
                                h.remove(at);
                            } else {
                                h.push(id);
                            }
                        });
                    })
                    .child(div().size(8.0).radius(4.0).background(move || {
                        let t = c.get();
                        let id = row.key();
                        Some(data.with(|p| p.cluster_color(&t, Some(id.as_str()))))
                    }))
                    .child(
                        text_bound(move || row.with_item(|cl| cl.label.clone()))
                            .text_size(12.0)
                            .font_weight(500),
                    )
                    .child(
                        text_bound(move || {
                            let id = row.key();
                            data.with(|p| p.count(&id).to_string())
                        })
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle),
                    )
            },
        ))
}

/// A windowed neighbour row's item: the neighbour at the row's index, read in bindings.
#[derive(Clone, Copy)]
struct Neighbor(Computed<Option<EmbeddingNeighbor>>);

impl Neighbor {
    fn with_item<R: Default>(self, f: impl FnOnce(&EmbeddingNeighbor) -> R) -> R {
        self.0.with(|n| n.as_ref().map(f).unwrap_or_default())
    }
    fn key(self) -> String {
        self.with_item(|n| n.id.clone())
    }
}

/// A neighbour row's height before it is measured.
const NEIGHBOR_ROW: f32 = 52.0;
/// The neighbour list grows to this height, then scrolls.
const NEIGHBORS_MAX: f32 = 360.0;

fn side(cx: Cx) -> Div {
    let Cx { c, data, selected, .. } = cx;
    // Windowed: a long neighbour list builds only the rows in view.
    let neighbor_list = ListState::new(NEIGHBOR_ROW);
    neighbor_list.fit_rows(Some(NEIGHBORS_MAX));
    div()
        .named("embedding-map-side")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .width(288.0)
        .flex_shrink(0.0)
        .padding(16.0)
        .border_left(1.0)
        .border_color(move || c.get().border)
        .overflow(Overflow::Scroll)
        .max_height(move || data.with(|p| p.height) + 48.0)
        .child(show(
            move || data.with(|p| p.query.is_some()),
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(
                        text_bound(|| "Query".to_owned())
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        text_bound(move || {
                            data.with(|p| p.query.as_ref().map(|q| format!("“{}”", q.text)).unwrap_or_default())
                        })
                        .named("embedding-map-query")
                        .text_size(14.0)
                        .line_height(20.0),
                    )
            },
        ))
        .child(show(
            move || selected.get().flatten().is_some(),
            move || {
                div()
                    .named("embedding-map-pinned")
                    .role(Role::Region)
                    .aria_label("Pinned chunk")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .padding(10.0)
                    .radius(move || c.get().radius.md)
                    .background(move || Some(c.get().inset))
                    .child(
                        text_bound(move || {
                            let id = selected.get().flatten().unwrap_or_default();
                            data.with(|p| p.point(&id).and_then(|q| q.source.clone()).unwrap_or(id.clone()))
                        })
                        .text_size(12.0)
                        .font_weight(500),
                    )
                    .child(
                        text_bound(move || {
                            let id = selected.get().flatten().unwrap_or_default();
                            data.with(|p| p.point(&id).and_then(|q| q.text.clone()).unwrap_or_default())
                        })
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                    )
            },
        ))
        .child(virtual_each(
            &neighbor_list,
            move || {
                data.with(|p| {
                    if p.query.is_some() {
                        u64::try_from(p.neighbors.len()).unwrap_or(0)
                    } else {
                        0
                    }
                })
            },
            move |i| {
                data.with(|p| {
                    p.neighbors
                        .get(usize::try_from(i).unwrap_or(usize::MAX))
                        .map_or(i, |n| gui::key_of(&n.id))
                })
            },
            move |r: ListRow| {
                let row = Neighbor(Computed::new(move || {
                    let k = usize::try_from(r.index()).unwrap_or(usize::MAX);
                    data.with(|p| p.neighbors.get(k).cloned())
                }));
                let i = Interaction::new();
                let rank = Computed::new(move || usize::try_from(r.index()).unwrap_or(0).saturating_add(1));
                let point = Computed::new(move || {
                    let id = row.key();
                    data.with(|p| p.point(&id).cloned())
                });
                let pinned = move || selected.get().flatten().as_deref() == Some(row.key().as_str());
                div()
                    .named("embedding-map-neighbor")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_pressed(move || {
                        Some(if pinned() {
                            gui::Toggled::True
                        } else {
                            gui::Toggled::False
                        })
                    })
                    .aria_label(move || {
                        let src = point
                            .with(|p| p.as_ref().and_then(|q| q.source.clone()))
                            .unwrap_or_else(|| row.key());
                        Some(row.with_item(|n| format!("{}. {src}, score {:.2}", rank.get(), n.score)))
                    })
                    .display(Display::Flex)
                    .gap(8.0)
                    .padding(4.0)
                    .radius(move || c.get().radius.sm)
                    .cursor(Cursor::Pointer)
                    .background(move || {
                        if pinned() {
                            Some(c.get().fill_active)
                        } else {
                            i.hovered().then(|| c.get().fill_hover)
                        }
                    })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| {
                        let id = row.key();
                        if selected.get_untracked().flatten().as_deref() == Some(id.as_str()) {
                            selected.set(None);
                        } else {
                            selected.set(Some(id));
                        }
                    })
                    .child(
                        text_bound(move || rank.get().to_string())
                            .width(14.0)
                            .text_size(12.0)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(6.0)
                                    .child(div().size(7.0).radius(3.5).flex_shrink(0.0).background(move || {
                                        let t = c.get();
                                        let cl = point.with(|p| p.as_ref().and_then(|q| q.cluster.clone()));
                                        Some(data.with(|p| p.cluster_color(&t, cl.as_deref())))
                                    }))
                                    .child(
                                        text_bound(move || {
                                            point
                                                .with(|p| p.as_ref().and_then(|q| q.source.clone()))
                                                .unwrap_or_else(|| row.key())
                                        })
                                        .flex_grow(1.0)
                                        .text_size(12.0)
                                        .font_weight(500),
                                    )
                                    .child(
                                        div()
                                            .width(32.0)
                                            .height(3.0)
                                            .radius(1.5)
                                            .background(move || Some(c.get().fill_active))
                                            .child(
                                                div()
                                                    .height(3.0)
                                                    .radius(1.5)
                                                    .width(move || {
                                                        px(px32(row.with_item(|n| n.score.clamp(0.0, 1.0))) * 32.0)
                                                    })
                                                    .background(move || Some(c.get().fg_muted)),
                                            ),
                                    )
                                    .child(
                                        text_bound(move || row.with_item(|n| format!("{:.2}", n.score)))
                                            .text_size(12.0)
                                            .font_weight(600)
                                            .tabular_nums(true),
                                    ),
                            )
                            .child(
                                text_bound(move || {
                                    point
                                        .with(|p| p.as_ref().and_then(|q| q.text.clone()))
                                        .unwrap_or_default()
                                })
                                .line_clamp(2)
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                            ),
                    )
            },
        ))
}

fn body(cx: Cx) -> Div {
    div()
        .display(Display::Flex)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(plot(cx))
                .child(legend(cx)),
        )
        .child(side(cx))
}
