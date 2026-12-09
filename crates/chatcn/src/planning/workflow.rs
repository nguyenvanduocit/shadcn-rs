//! Workflow: an agent workflow as a graph of nodes with live status and rounded edges. Without positions, nodes go
//! left to right: a node's column is its longest path from a source, and a short column centres against the
//! tallest. Give every node `x` and `y` to place them yourself.
//!
//! Nodes are buttons on one roving Tab stop (it starts on the running node), named with their label, status and
//! detail. ArrowRight and ArrowLeft follow an edge forward or back, ArrowUp and ArrowDown move within a column, Home
//! and End go to the first and last node; Enter or Space selects. Edges are decorative: the structure is spoken by
//! moving along them.
//!
//! While the workflow runs, the edges into a running node carry dashes that flow toward it (a still, solid line
//! under reduced motion). An interactive workflow pans by dragging or scrolling, zooms with its controls, and pans
//! to keep the focused node in view.

use gui::component::{dynamic_view, each, once, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::{Calc, Corners};
use gui::value::{IntoValue, Value};
use gui::{
    Animation, Bind, Callback, Computed, Div, DragPhase, Element, FocusHandle, Icon, KeyEvent, Model, NamedKey, Role,
    Signal, Toggled, div, icon, text, text_bound,
};

use crate::motion;
use crate::planning::glyphs;
use crate::planning::task::{TaskStatus, task_status_glyph};
use crate::theme::{ChatcnHandle, use_chatcn};

/// The space between columns.
const COLUMN_GAP: f32 = 48.0;
/// The space between nodes in a column.
const ROW_GAP: f32 = 16.0;
/// An edge's corner radius.
const CORNER: f32 = 6.0;
/// One dash and its gap on a flowing edge.
const DASH: f32 = 4.0;
const PERIOD: f32 = 8.0;
/// The zoom steps of an interactive workflow.
const ZOOM_MIN: f32 = 0.25;
const ZOOM_MAX: f32 = 2.0;
const ZOOM_STEP: f32 = 1.25;

/// One node.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct WorkflowNode {
    /// Its id, which edges name.
    pub id: String,
    /// What it does ("Write the fix").
    pub label: String,
    /// A mono line under it (the model or the tool).
    pub detail: Option<String>,
    /// Where it is.
    pub status: TaskStatus,
    /// A short note at its end ("1.6 s").
    pub meta: Option<String>,
    /// Its place, when the caller lays the graph out.
    pub x: Option<f32>,
    /// Its place, when the caller lays the graph out.
    pub y: Option<f32>,
}

impl WorkflowNode {
    setters!(
        detail: Option<String>,
        status: TaskStatus,
        meta: Option<String>,
        x: Option<f32>,
        y: Option<f32>,
    );

    /// `label`, pending, as `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ..Self::default()
        }
    }
}

/// One edge.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct WorkflowEdge {
    /// The node it leaves.
    pub from: String,
    /// The node it enters.
    pub to: String,
    /// A word on it ("skipped").
    pub label: Option<String>,
}

impl WorkflowEdge {
    setters!(label: Option<String>);

    /// From `from` to `to`.
    #[must_use]
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            label: None,
        }
    }
}

/// What a workflow shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct WorkflowProps {
    /// The nodes.
    pub nodes: Vec<WorkflowNode>,
    /// The edges.
    pub edges: Vec<WorkflowEdge>,
    /// Whether it runs (the active edges flow); any node in progress when `None`.
    pub running: Option<bool>,
    /// Pan, zoom and the zoom controls.
    pub interactive: bool,
    /// The viewport's height when interactive.
    pub height: f32,
    /// A node's width.
    pub node_width: f32,
    /// A node's height.
    pub node_height: f32,
    /// The graph's accessible name.
    pub label: String,
}

impl Default for WorkflowProps {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            running: None,
            interactive: false,
            height: 320.0,
            node_width: 184.0,
            node_height: 52.0,
            label: "Workflow".to_owned(),
        }
    }
}

impl WorkflowProps {
    setters!(
        nodes: Vec<WorkflowNode>,
        edges: Vec<WorkflowEdge>,
        running: Option<bool>,
        interactive: bool,
        height: f32,
        node_width: f32,
        node_height: f32,
        label: String,
    );

    /// `nodes` joined by `edges`.
    #[must_use]
    pub fn new(nodes: Vec<WorkflowNode>, edges: Vec<WorkflowEdge>) -> Self {
        Self {
            nodes,
            edges,
            ..Self::default()
        }
    }

    /// Whether the active edges flow.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.running
            .unwrap_or_else(|| self.nodes.iter().any(|n| n.status == TaskStatus::InProgress))
    }

    fn node(&self, id: &str) -> Option<&WorkflowNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// The node's accessible name: label, status, detail.
    fn spoken(n: &WorkflowNode) -> String {
        let mut s = format!("{}, {}", n.label, n.status.label());
        if let Some(d) = &n.detail {
            s.push_str(", ");
            s.push_str(d);
        }
        s
    }
}

/// Where everything goes: each node's top left, and the canvas's size.
#[derive(Clone, Debug, PartialEq, Default)]
struct Layout {
    at: Vec<(String, f32, f32)>,
    columns: Vec<Vec<String>>,
    width: f32,
    height: f32,
}

impl Layout {
    fn of(&self, id: &str) -> Option<(f32, f32)> {
        self.at.iter().find(|(k, _, _)| k == id).map(|(_, x, y)| (*x, *y))
    }

    /// The column and row of `id`.
    fn cell(&self, id: &str) -> Option<(usize, usize)> {
        self.columns
            .iter()
            .enumerate()
            .find_map(|(c, col)| col.iter().position(|k| k == id).map(|r| (c, r)))
    }
}

fn count(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// Lay `p` out: the caller's places when every node has them, else columns by longest path from a source.
fn layout(p: &WorkflowProps) -> Layout {
    let (w, h) = (p.node_width, p.node_height);
    let n = p.nodes.len();
    // Longest path from a source, by relaxing each edge at most n times (a cycle stops there).
    let mut depth = vec![0usize; n];
    let index = |id: &str| p.nodes.iter().position(|x| x.id == id);
    for _ in 0..n {
        let mut changed = false;
        for e in &p.edges {
            if let (Some(a), Some(b)) = (index(&e.from), index(&e.to)) {
                let d = depth.get(a).copied().unwrap_or(0).saturating_add(1);
                if let Some(slot) = depth.get_mut(b)
                    && d > *slot
                    && d < n
                {
                    *slot = d;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let width_of = depth.iter().copied().max().map_or(0, |m| m.saturating_add(1));
    let mut columns: Vec<Vec<String>> = vec![Vec::new(); width_of];
    for (node, d) in p.nodes.iter().zip(&depth) {
        if let Some(col) = columns.get_mut(*d) {
            col.push(node.id.clone());
        }
    }
    if p.nodes.iter().all(|x| x.x.is_some() && x.y.is_some()) && !p.nodes.is_empty() {
        let at: Vec<_> = p
            .nodes
            .iter()
            .map(|x| (x.id.clone(), x.x.unwrap_or(0.0), x.y.unwrap_or(0.0)))
            .collect();
        let width = at.iter().map(|(_, x, _)| x + w).fold(0.0, f32::max);
        let height = at.iter().map(|(_, _, y)| y + h).fold(0.0, f32::max);
        return Layout {
            at,
            columns,
            width,
            height,
        };
    }
    let tall = columns.iter().map(Vec::len).max().unwrap_or(0);
    let col_h = |k: usize| count(k) * h + count(k.saturating_sub(1)) * ROW_GAP;
    let height = col_h(tall);
    let mut at = Vec::with_capacity(n);
    for (c, col) in columns.iter().enumerate() {
        let top = (height - col_h(col.len())) / 2.0;
        for (r, id) in col.iter().enumerate() {
            at.push((id.clone(), count(c) * (w + COLUMN_GAP), top + count(r) * (h + ROW_GAP)));
        }
    }
    let width = count(width_of) * w + count(width_of.saturating_sub(1)) * COLUMN_GAP;
    Layout {
        at,
        columns,
        width,
        height,
    }
}

/// An edge's ends in canvas pixels (whole pixels kept as their bits, so they can key its drawing), whether it
/// flows, and its label.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Path {
    x1: u32,
    y1: u32,
    x2: u32,
    y2: u32,
    tone: Tone,
    label: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tone {
    /// Into a node not yet reached.
    Dim,
    /// Walked.
    Plain,
    /// Into a running node while the workflow runs: dashes flow toward it.
    Flowing,
}

/// A canvas coordinate rounded to a whole pixel, as bits (`-0` made `0`, so equal pixels key equal).
fn px(v: f32) -> u32 {
    (v.round() + 0.0).to_bits()
}

fn path_of(p: &WorkflowProps, l: &Layout, e: &WorkflowEdge) -> Option<Path> {
    let (ax, ay) = l.of(&e.from)?;
    let (bx, by) = l.of(&e.to)?;
    let target = p.node(&e.to)?;
    let tone = if target.status == TaskStatus::InProgress && p.is_running() {
        Tone::Flowing
    } else if matches!(target.status, TaskStatus::Pending) {
        Tone::Dim
    } else {
        Tone::Plain
    };
    Some(Path {
        x1: px(ax + p.node_width),
        y1: px(ay + p.node_height / 2.0),
        x2: px(bx),
        y2: px(by + p.node_height / 2.0),
        tone,
        label: e.label.clone(),
    })
}

/// A workflow being built: which node is selected, the caller's or its own.
#[must_use]
pub struct Workflow {
    props: Value<WorkflowProps>,
    selected: Bind<Option<String>>,
    selectable: bool,
}

/// A workflow showing `props` (a value, or a closure that reads a run).
pub fn workflow<M>(props: impl IntoValue<WorkflowProps, M>) -> Workflow {
    Workflow {
        props: props.into_value(),
        selected: Bind::default_value(None),
        selectable: false,
    }
}

impl Workflow {
    /// The selected node is the caller's, both ways; nodes become toggle buttons.
    pub fn selected(mut self, selected: impl Into<Model<Option<String>>>) -> Self {
        self.selected = self.selected.with_model(selected);
        self.selectable = true;
        self
    }

    /// `id` starts selected, kept by the workflow; nodes become toggle buttons.
    pub fn default_selected(mut self, id: Option<String>) -> Self {
        self.selected = self.selected.with_default(id);
        self.selectable = true;
        self
    }

    /// Hears every selection; nodes become toggle buttons.
    pub fn on_select(mut self, f: impl Into<Callback<Option<String>>>) -> Self {
        self.selected = self.selected.on_change(f);
        self.selectable = true;
        self
    }
}

/// The view's pan and zoom, and the viewport's size.
#[derive(Clone, Copy)]
struct View {
    pan: Signal<(f32, f32)>,
    zoom: Signal<f32>,
    size: Signal<(f32, f32)>,
    /// The user panned or zoomed: the view no longer fits itself.
    touched: Signal<bool>,
    drag: Signal<Option<(f32, f32, f32, f32)>>,
}

impl View {
    fn fit(self, l: &Layout) -> f32 {
        let (vw, vh) = self.size.get_untracked();
        if l.width <= 0.0 || l.height <= 0.0 || vw <= 0.0 || vh <= 0.0 {
            return 1.0;
        }
        ((vw - 48.0) / l.width).min((vh - 48.0) / l.height).clamp(ZOOM_MIN, 1.0)
    }

    fn set_zoom(self, z: f32) {
        self.touched.set(true);
        self.zoom.set(z.clamp(ZOOM_MIN, ZOOM_MAX));
    }

    fn reset(self, l: &Layout) {
        self.touched.set(false);
        self.pan.set((0.0, 0.0));
        self.zoom.set(self.fit(l));
    }

    /// Pan so the node at `(x, y)` (canvas, its top left) is inside the viewport.
    fn reveal(self, l: &Layout, x: f32, y: f32, w: f32, h: f32) {
        let (vw, vh) = self.size.get_untracked();
        let z = self.zoom.get_untracked();
        let (px, py) = self.pan.get_untracked();
        let margin = 16.0;
        let shift = |lo: f32, hi: f32, view: f32| {
            if lo < margin {
                margin - lo
            } else if hi > view - margin {
                (view - margin - hi).max(margin - lo)
            } else {
                0.0
            }
        };
        let sx = vw / 2.0 + px + (x - l.width / 2.0) * z;
        let sy = vh / 2.0 + py + (y - l.height / 2.0) * z;
        let dx = shift(sx, sx + w * z, vw);
        let dy = shift(sy, sy + h * z, vh);
        if dx != 0.0 || dy != 0.0 {
            self.touched.set(true);
            self.pan.set((px + dx, py + dy));
        }
    }
}

impl IntoElement for Workflow {
    fn into_element(self) -> Element {
        let Self {
            props,
            selected,
            selectable,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let lay = Computed::new(move || data.with(layout));
            let selected = once::use_model(selected);
            // The node keys move focus to: its row focuses itself, from an effect.
            let want: Signal<Option<String>> = Signal::new(None);
            // The roving stop: the one the user moved to, else the running node, else the first.
            let moved: Signal<Option<String>> = Signal::new(None);
            let stop = Computed::new(move || {
                let moved = moved.get();
                data.with(|p| {
                    moved.filter(|id| p.node(id).is_some()).or_else(|| {
                        p.nodes
                            .iter()
                            .find(|n| n.status == TaskStatus::InProgress)
                            .or_else(|| p.nodes.first())
                            .map(|n| n.id.clone())
                    })
                })
            });
            let view = View {
                pan: Signal::new((0.0, 0.0)),
                zoom: Signal::new(1.0),
                size: Signal::new((0.0, 0.0)),
                touched: Signal::new(false),
                drag: Signal::new(None),
            };
            let interactive = move || data.with(|p| p.interactive);
            let go = move |id: String| {
                want.set(Some(id.clone()));
                if gui::untrack(interactive) {
                    let (w, h) = gui::untrack(|| data.with(|p| (p.node_width, p.node_height)));
                    gui::untrack(|| {
                        lay.with(|l| {
                            if let Some((x, y)) = l.of(&id) {
                                view.reveal(l, x, y, w, h);
                            }
                        });
                    });
                }
                moved.set(Some(id));
            };
            let toggle = move |id: &str| {
                if !selectable {
                    return;
                }
                let now = selected.get_untracked().flatten();
                selected.set(if now.as_deref() == Some(id) {
                    None
                } else {
                    Some(id.to_owned())
                });
            };
            let on_key = move |id: &str, ev: &KeyEvent| -> bool {
                let next = gui::untrack(|| {
                    data.with(|p| {
                        lay.with(|l| {
                            if ev.is(NamedKey::ArrowRight) {
                                p.edges.iter().find(|e| e.from == id).map(|e| e.to.clone())
                            } else if ev.is(NamedKey::ArrowLeft) {
                                p.edges.iter().find(|e| e.to == id).map(|e| e.from.clone())
                            } else if ev.is(NamedKey::ArrowUp) || ev.is(NamedKey::ArrowDown) {
                                let (col, row) = l.cell(id)?;
                                let col = l.columns.get(col)?;
                                let row = if ev.is(NamedKey::ArrowUp) {
                                    row.checked_sub(1)?
                                } else {
                                    row.saturating_add(1)
                                };
                                col.get(row).cloned()
                            } else if ev.is(NamedKey::Home) {
                                l.columns.iter().find_map(|c| c.first().cloned())
                            } else if ev.is(NamedKey::End) {
                                l.columns.iter().rev().find_map(|c| c.last().cloned())
                            } else {
                                None
                            }
                        })
                    })
                });
                if let Some(next) = next {
                    go(next);
                    return true;
                }
                if (ev.is(NamedKey::Enter) || ev.is(NamedKey::Space)) && selectable {
                    toggle(id);
                    return true;
                }
                ev.is(NamedKey::ArrowRight)
                    || ev.is(NamedKey::ArrowLeft)
                    || ev.is(NamedKey::ArrowUp)
                    || ev.is(NamedKey::ArrowDown)
                    || ev.is(NamedKey::Home)
                    || ev.is(NamedKey::End)
            };
            let canvas = move || {
                let node_ids = move || data.with(|p| p.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>());
                let nodes = each(
                    node_ids,
                    |id: &String| id.clone(),
                    move |row| {
                        let id = row.key();
                        let key = Signal::new(id);
                        let node = move || {
                            key.with_untracked(|id| data.with(|p| p.node(id).cloned()))
                                .unwrap_or_default()
                        };
                        let at = move || key.with_untracked(|id| lay.with(|l| l.of(id))).unwrap_or((0.0, 0.0));
                        let is_stop = move || key.with_untracked(|id| stop.with(|s| s.as_deref() == Some(id.as_str())));
                        let is_selected =
                            move || key.with_untracked(|id| selected.get().flatten().as_deref() == Some(id.as_str()));
                        let focus = FocusHandle::new();
                        gui::watch(
                            move || key.with_untracked(|id| want.with(|w| w.as_deref() == Some(id.as_str()))),
                            move |hit, _| {
                                if *hit {
                                    focus.focus();
                                    want.set(None);
                                }
                            },
                        );
                        node_view(
                            c,
                            NodeView {
                                data,
                                focus,
                                selectable,
                            },
                            node,
                            at,
                            is_stop,
                            is_selected,
                            move |ev| key.with_untracked(|id| on_key(id, ev)),
                            move || {
                                let id = key.get_untracked();
                                moved.set(Some(id.clone()));
                                toggle(&id);
                            },
                        )
                    },
                );
                let edges = each(
                    move || {
                        data.with(|p| {
                            lay.with(|l| {
                                p.edges
                                    .iter()
                                    .filter_map(|e| path_of(p, l, e).map(|path| ((e.from.clone(), e.to.clone()), path)))
                                    .collect::<Vec<_>>()
                            })
                        })
                    },
                    |(k, _): &((String, String), Path)| k.clone(),
                    move |row| {
                        div().aria_hidden(true).child(dynamic_view(
                            move || row.with_item(|(_, p)| p.clone()),
                            move |p: &Path| edge(c, p),
                        ))
                    },
                );
                div()
                    .named("workflow-canvas")
                    .position(Position::Relative)
                    .flex_shrink(0.0)
                    .width(move || lay.with(|l| l.width))
                    .height(move || lay.with(|l| l.height))
                    .child(edges)
                    .child(nodes)
            };
            div()
                .named("workflow")
                .role(Role::Group)
                .aria_label(move || Some(data.with(|p| p.label.clone())))
                .radius(move || c.get().radius.lg)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .overflow(Overflow::Hidden)
                .child(
                    show(interactive, move || {
                        // The view fits itself until the user pans or zooms.
                        gui::watch(
                            move || (view.size.get(), lay.with(|l| (l.width, l.height))),
                            move |_, _| {
                                if !view.touched.get_untracked() {
                                    lay.with_untracked(|l| view.zoom.set(view.fit(l)));
                                }
                            },
                        );
                        interactive_view(c, view, data, lay, canvas())
                    })
                    .or_else(move || {
                        div()
                            .display(Display::Flex)
                            .justify_content(Justify::Center)
                            .padding(24.0)
                            .overflow(Overflow::Hidden)
                            .child(canvas())
                    }),
                )
        })
        .into_element()
    }
}

/// What every node reads.
#[derive(Clone, Copy)]
struct NodeView {
    data: Computed<WorkflowProps>,
    focus: FocusHandle,
    selectable: bool,
}

/// A node: its status glyph, label and detail, its note; a button on the roving stop.
#[expect(
    clippy::too_many_arguments,
    reason = "the node's reads, each a closure over its own key"
)]
fn node_view(
    c: ChatcnHandle,
    v: NodeView,
    node: impl Fn() -> WorkflowNode + Copy + 'static,
    at: impl Fn() -> (f32, f32) + Copy + 'static,
    is_stop: impl Fn() -> bool + Copy + 'static,
    is_selected: impl Fn() -> bool + Copy + 'static,
    on_key: impl Fn(&KeyEvent) -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> Div {
    let i = Interaction::new();
    let data = v.data;
    let status = move || node().status;
    let running = move || status() == TaskStatus::InProgress;
    let reached = move || !matches!(status(), TaskStatus::Pending | TaskStatus::Skipped);
    let el = div()
        .named("workflow-node")
        .interaction(i)
        .role(Role::Button)
        .track_focus(v.focus)
        .tab_stop(is_stop)
        .aria_label(move || Some(WorkflowProps::spoken(&node())))
        .position(Position::Absolute)
        .left(move || at().0)
        .top(move || at().1)
        .width(move || data.with(|p| p.node_width))
        .height(move || data.with(|p| p.node_height))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .padding_x(12.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || {
            let t = c.get();
            if running() || is_selected() {
                t.fg
            } else if i.hovered() {
                t.border_strong
            } else {
                t.border
            }
        })
        .background(move || {
            let t = c.get();
            if is_selected() { t.fill_active } else { t.card }
        })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .cursor(Cursor::Pointer)
        .on_key_down(on_key)
        .on_click(move |_| on_press())
        .child(task_status_glyph(status))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || node().label)
                        .named("workflow-node-label")
                        .text_size(13.0)
                        .font_weight(500)
                        .truncate(true)
                        .text_color(move || if reached() { c.get().fg } else { c.get().fg_muted }),
                )
                .child(show(
                    move || node().detail.is_some(),
                    move || {
                        text_bound(move || node().detail.unwrap_or_default())
                            .named("workflow-node-detail")
                            .font_family(move || c.mono())
                            .text_size(12.0)
                            .truncate(true)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        )
        .child(
            text_bound(move || {
                let n = node();
                match (n.meta, n.status) {
                    (Some(m), _) => m,
                    (None, TaskStatus::Failed) => "Failed".to_owned(),
                    (None, _) => String::new(),
                }
            })
            .named("workflow-node-meta")
            .flex_shrink(0.0)
            .text_size(11.0)
            .tabular_nums(true)
            .text_color(move || {
                if status() == TaskStatus::Failed {
                    c.get().status.red.fg
                } else {
                    c.get().fg_subtle
                }
            }),
        );
    if v.selectable {
        el.aria_pressed(move || Some(if is_selected() { Toggled::True } else { Toggled::False }))
    } else {
        el
    }
}

/// An edge: out of its source, along to the middle of the gap, up or down with rounded corners, into its target.
fn edge(c: ChatcnHandle, p: &Path) -> Div {
    let (x1, y1, x2, y2) = (fl(p.x1), fl(p.y1), fl(p.x2), fl(p.y2));
    let tone = p.tone;
    let colour = move || {
        let t = c.get();
        match tone {
            Tone::Dim => t.border,
            Tone::Plain => t.border_strong,
            Tone::Flowing => t.fg_muted,
        }
    };
    let mid = (x1 + x2) / 2.0;
    let dy = y2 - y1;
    let r = CORNER.min(dy.abs() / 2.0).min((x2 - x1).abs() / 2.0).max(0.0);
    let line = |x: f32, y: f32, w: f32, h: f32, along_x: bool, ahead: bool| {
        let seg = div()
            .position(Position::Absolute)
            .left(x)
            .top(y)
            .width(w.max(0.0))
            .height(h.max(0.0))
            .background(colour);
        if tone == Tone::Flowing {
            seg.child(flow(c, along_x, ahead))
        } else {
            seg
        }
    };
    let root = div().named("workflow-edge").position(Position::Absolute).inset(0.0);
    let root = if dy.abs() < 1.0 {
        root.child(line(x1, y1 - 0.5, x2 - x1, 1.0, true, true))
    } else {
        let down = dy > 0.0;
        let corner = |x: f32, y: f32, top: bool, right: bool| {
            let d = div()
                .position(Position::Absolute)
                .left(x)
                .top(y)
                .size(r)
                .border_color(colour);
            let d = if top { d.border_top(1.0) } else { d.border_bottom(1.0) };
            let d = if right { d.border_right(1.0) } else { d.border_left(1.0) };
            let mut k = Corners::default();
            match (top, right) {
                (true, true) => k.top_right = r,
                (true, false) => k.top_left = r,
                (false, true) => k.bottom_right = r,
                (false, false) => k.bottom_left = r,
            }
            d.radius(k)
        };
        let (top_y, bottom_y) = if down { (y1, y2) } else { (y2, y1) };
        root.child(line(x1, y1 - 0.5, mid - r - x1, 1.0, true, true))
            .child(if down {
                corner(mid - r, y1 - 0.5, true, true)
            } else {
                corner(mid - r, y1 - r + 0.5, false, true)
            })
            .child(line(mid - 0.5, top_y + r, 1.0, bottom_y - top_y - 2.0 * r, false, down))
            .child(if down {
                corner(mid - 0.5, y2 - r + 0.5, false, false)
            } else {
                corner(mid - 0.5, y2 - 0.5, true, false)
            })
            .child(line(mid + r, y2 - 0.5, x2 - mid - r, 1.0, true, true))
    };
    match &p.label {
        Some(label) => root.child(
            text(label.clone())
                .named("workflow-edge-label")
                .position(Position::Absolute)
                .left(mid + 4.0)
                .top((y1 + y2) / 2.0 - 8.0)
                .padding_x(4.0)
                .radius(move || c.get().radius.xs)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_size(10.0)
                .line_height(LineHeight::Px(14.0))
                .text_color(move || c.get().fg_subtle),
        ),
        None => root,
    }
}

fn fl(v: u32) -> f32 {
    f32::from_bits(v)
}

/// Dashes over a segment that move toward its end, one period per 400 ms; still under reduced motion.
fn flow(c: ChatcnHandle, along_x: bool, ahead: bool) -> Div {
    const DASHES: u16 = 160;
    let dash = move || {
        let d = div().flex_shrink(0.0).background(move || c.get().fg);
        if along_x {
            d.width(DASH).height(1.0)
        } else {
            d.width(1.0).height(DASH)
        }
    };
    let strip = div()
        .named("workflow-flow")
        .position(Position::Absolute)
        .left(0.0)
        .top(0.0)
        .display(Display::Flex)
        .flex_direction(if along_x {
            FlexDirection::Row
        } else {
            FlexDirection::Column
        })
        .gap(PERIOD - DASH)
        .children((0..DASHES).map(|_| dash()));
    let sign = if ahead { 1.0 } else { -1.0 };
    let strip = if along_x {
        strip.left(-PERIOD)
    } else {
        strip.top(-PERIOD)
    };
    let strip = if motion::reduced() {
        strip
    } else {
        let to = if along_x {
            Pose::default().translate_x(Some(Calc::px(PERIOD * sign)))
        } else {
            Pose::default().translate_y(Some(Calc::px(PERIOD * sign)))
        };
        strip.animation(Animation::new(vec![Keyframe::new(1.0, to)], 0.4, gui::Easing::Linear).infinite())
    };
    div()
        .position(Position::Absolute)
        .inset(0.0)
        .overflow(Overflow::Hidden)
        .background(move || c.get().card)
        .child(strip)
}

/// The viewport of an interactive workflow: drag or scroll to pan, the zoom controls in its corner.
fn interactive_view(
    c: ChatcnHandle,
    view: View,
    data: Computed<WorkflowProps>,
    lay: Computed<Layout>,
    canvas: Div,
) -> Div {
    let percent = move || format!("{:.0}%", view.zoom.get() * 100.0);
    let zoom_button = |name: &'static str, label: &'static str, glyph: Icon, f: fn(View, &Layout)| {
        let i = Interaction::new();
        div()
            .named(name)
            .interaction(i)
            .role(Role::Button)
            .focusable()
            .aria_label(label)
            .size(28.0)
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .radius(move || c.get().radius.sm)
            .icon_size(14.0)
            .cursor(Cursor::Pointer)
            .background(move || i.hovered().then(|| c.get().fill_hover))
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .text_color(move || c.get().fg_muted)
            .on_click(move |_| lay.with_untracked(|l| f(view, l)))
            .child(icon(glyph))
    };
    let controls = div()
        .named("workflow-controls")
        .role(Role::Toolbar)
        .aria_label("Zoom")
        .position(Position::Absolute)
        .right(8.0)
        .bottom(8.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(2.0)
        .padding(2.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .child(zoom_button("workflow-zoom-out", "Zoom out", Icon::Minus, |v, _| {
            v.set_zoom(v.zoom.get_untracked() / ZOOM_STEP);
        }))
        .child(
            text_bound(percent)
                .named("workflow-zoom")
                .width(44.0)
                .text_align(TextAlign::Center)
                .text_size(12.0)
                .tabular_nums(true)
                .text_color(move || c.get().fg_muted),
        )
        .child(zoom_button("workflow-zoom-in", "Zoom in", Icon::Plus, |v, _| {
            v.set_zoom(v.zoom.get_untracked() * ZOOM_STEP);
        }))
        .child(div().width(1.0).height(16.0).background(move || c.get().border))
        .child(zoom_button("workflow-fit", "Fit to view", glyphs::scan(), View::reset));
    div()
        .named("workflow-viewport")
        .position(Position::Relative)
        .height(move || data.with(|p| p.height))
        .overflow(Overflow::Hidden)
        .cursor(Cursor::Grab)
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            let size = (b.width, b.height);
            if view.size.get_untracked() != size {
                view.size.set(size);
            }
        })
        .on_drag(move |ev| match ev.phase {
            DragPhase::Start => {
                let (px, py) = view.pan.get_untracked();
                view.drag.set(Some((ev.x, ev.y, px, py)));
            }
            DragPhase::Move => {
                if let Some((sx, sy, px, py)) = view.drag.get_untracked() {
                    view.touched.set(true);
                    view.pan.set((px + ev.x - sx, py + ev.y - sy));
                }
            }
            _ => view.drag.set(None),
        })
        .on_wheel(move |ev| {
            let (px, py) = view.pan.get_untracked();
            view.touched.set(true);
            view.pan.set((px - ev.dx, py - ev.dy));
            true
        })
        .child(
            div()
                .position(Position::Absolute)
                .left(move || (view.size.get().0 - lay.with(|l| l.width)) / 2.0)
                .top(move || (view.size.get().1 - lay.with(|l| l.height)) / 2.0)
                .translate_x(move || Calc::px(view.pan.get().0))
                .translate_y(move || Calc::px(view.pan.get().1))
                .scale(move || view.zoom.get())
                .child(canvas),
        )
        .child(controls)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph() -> WorkflowProps {
        WorkflowProps::new(
            vec![
                WorkflowNode::new("triage", "Triage issue").status(TaskStatus::Done),
                WorkflowNode::new("repro", "Reproduce").status(TaskStatus::Done),
                WorkflowNode::new("search", "Search code").status(TaskStatus::Done),
                WorkflowNode::new("fix", "Write the fix").status(TaskStatus::InProgress),
                WorkflowNode::new("pr", "Open pull request"),
            ],
            vec![
                WorkflowEdge::new("triage", "repro"),
                WorkflowEdge::new("triage", "search"),
                WorkflowEdge::new("repro", "fix"),
                WorkflowEdge::new("search", "fix"),
                WorkflowEdge::new("fix", "pr"),
            ],
        )
    }

    #[test]
    fn columns_are_longest_paths_and_short_columns_centre() {
        let l = layout(&graph());
        assert_eq!(l.columns.len(), 4);
        assert_eq!(l.cell("search"), Some((1, 1)));
        assert_eq!(l.cell("pr"), Some((3, 0)));
        // Two rows tall; the single nodes sit at the middle.
        assert_eq!(l.height, 52.0 * 2.0 + ROW_GAP);
        assert_eq!(l.of("triage"), Some((0.0, (l.height - 52.0) / 2.0)));
        assert_eq!(l.of("pr").map(|p| p.0), Some(3.0 * (184.0 + COLUMN_GAP)));
    }

    #[test]
    fn a_cycle_does_not_loop_and_edges_into_the_running_node_flow() {
        let mut p = graph();
        p.edges.push(WorkflowEdge::new("pr", "triage"));
        let l = layout(&p);
        assert!(l.columns.len() <= p.nodes.len());
        let p = graph();
        let l = layout(&p);
        let tones: Vec<_> = p
            .edges
            .iter()
            .filter_map(|e| path_of(&p, &l, e))
            .map(|x| x.tone)
            .collect();
        assert_eq!(
            tones,
            vec![Tone::Plain, Tone::Plain, Tone::Flowing, Tone::Flowing, Tone::Dim]
        );
        let stopped = graph().running(Some(false));
        let l = layout(&stopped);
        assert!(
            stopped
                .edges
                .iter()
                .filter_map(|e| path_of(&stopped, &l, e))
                .all(|x| x.tone != Tone::Flowing)
        );
    }

    #[test]
    fn given_places_are_kept() {
        let p = WorkflowProps::new(
            vec![
                WorkflowNode::new("a", "A").x(Some(10.0)).y(Some(20.0)),
                WorkflowNode::new("b", "B").x(Some(300.0)).y(Some(0.0)),
            ],
            vec![WorkflowEdge::new("a", "b")],
        );
        let l = layout(&p);
        assert_eq!(l.of("a"), Some((10.0, 20.0)));
        assert_eq!(l.width, 300.0 + 184.0);
    }
}
