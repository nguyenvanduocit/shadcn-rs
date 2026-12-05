//! The visited path through a directed graph alongside its current state.

use std::collections::{HashMap, VecDeque};

use gui::component::{each, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, FocusHandle, Key, Keyed, NamedKey, Role, Signal, div, text_bound};

use crate::content::{JsonViewerProps, json_viewer};
use crate::theme::use_chatcn;
use crate::{Json, read};

use super::parts::{Mark, Sketch, fl, panel, sketch};

/// One step in the state graph.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GraphStateNode {
    /// Stable graph node identifier.
    pub id: String,
    /// Node label.
    pub label: String,
}

/// A directed transition.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct GraphStateEdge {
    /// Id of the node the transition leaves.
    pub source: String,
    /// Id of the node the transition enters.
    pub target: String,
}

/// A graph, its live run, and the state object.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct GraphStateViewerProps {
    /// Available states.
    pub nodes: Vec<GraphStateNode>,
    /// Allowed transitions.
    pub edges: Vec<GraphStateEdge>,
    /// States visited in order, including repeated visits.
    pub path: Vec<String>,
    /// Whether the run is currently active.
    pub running: bool,
    /// Whether the run stopped with an error.
    pub failed: bool,
    /// Current state when supplied explicitly.
    pub current_id: Option<String>,
    /// State object displayed beneath the graph.
    pub state: Json,
    /// Keys changed by the latest step.
    pub changed_keys: Vec<String>,
    /// Node selected by the caller.
    pub selected_id: Option<String>,
    /// Handler for node activation.
    pub on_select: Option<Callback<String>>,
    pub(crate) graph_only: bool,
    pub(crate) animate_layout: bool,
    pub(crate) max_height: Option<f32>,
    pub(crate) failed_nodes: Vec<String>,
}

impl GraphStateViewerProps {
    setters!(
        nodes: Vec<GraphStateNode>, edges: Vec<GraphStateEdge>, path: Vec<String>, running: bool,
        failed: bool, current_id: Option<String>, state: Json, changed_keys: Vec<String>,
        selected_id: Option<String>,
    );

    /// Receive the id of an activated node.
    #[must_use]
    /// Handler for node activation.
    pub fn on_select(mut self, action: impl Fn(String) + 'static) -> Self {
        self.on_select = Some(Callback::new(action));
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Placement {
    points: HashMap<String, (f32, f32)>,
    columns: usize,
    rows: usize,
}

fn place(nodes: &[GraphStateNode], edges: &[GraphStateEdge]) -> Placement {
    let Some(first) = nodes.first() else {
        return Placement::default();
    };
    let mut outgoing: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut incoming = std::collections::HashSet::new();
    for edge in edges {
        incoming.insert(edge.target.as_str());
        outgoing.entry(&edge.source).or_default().push(&edge.target);
    }
    let start = nodes
        .iter()
        .find(|node| !incoming.contains(node.id.as_str()))
        .unwrap_or(first);
    let ids = nodes
        .iter()
        .map(|node| node.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    let mut depths = HashMap::new();
    let mut pending = VecDeque::from([(start.id.as_str(), 0_usize)]);
    while let Some((id, depth)) = pending.pop_front() {
        if !ids.contains(id) || depths.contains_key(id) {
            continue;
        }
        depths.insert(id, depth);
        if let Some(next) = outgoing.get(id) {
            pending.extend(next.iter().map(|id| (*id, depth.saturating_add(1))));
        }
    }
    let columns = depths.values().copied().max().unwrap_or_default().saturating_add(1);
    let mut lanes = vec![Vec::new(); columns];
    for node in nodes {
        if let Some(lane) = lanes.get_mut(depths.get(node.id.as_str()).copied().unwrap_or_default()) {
            lane.push(node.id.clone());
        }
    }
    let rows = lanes.iter().map(Vec::len).max().unwrap_or_default();
    let points = lanes
        .into_iter()
        .enumerate()
        .flat_map(|(col, lane)| {
            let count = fl(lane.len()).max(1.0);
            lane.into_iter()
                .enumerate()
                .map(move |(row, id)| (id, ((fl(col) + 0.5) / fl(columns), (fl(row) + 0.5) / count)))
        })
        .collect();
    Placement { points, columns, rows }
}

fn next_node<'a>(props: &'a GraphStateViewerProps, layout: &Placement, current: &str, key: &Key) -> Option<&'a str> {
    match key {
        Key::Named(NamedKey::Home) => props.nodes.first().map(|node| node.id.as_str()),
        Key::Named(NamedKey::End) => props.nodes.last().map(|node| node.id.as_str()),
        Key::Named(NamedKey::ArrowRight) => props
            .edges
            .iter()
            .find(|edge| edge.source == current)
            .map(|edge| edge.target.as_str()),
        Key::Named(NamedKey::ArrowLeft) => props
            .edges
            .iter()
            .find(|edge| edge.target == current)
            .map(|edge| edge.source.as_str()),
        Key::Named(NamedKey::ArrowUp | NamedKey::ArrowDown) => {
            let (column, y) = *layout.points.get(current)?;
            let up = matches!(key, Key::Named(NamedKey::ArrowUp));
            props
                .nodes
                .iter()
                .filter_map(|node| {
                    let (x, at) = *layout.points.get(&node.id)?;
                    let delta = if up { y - at } else { at - y };
                    (x == column && delta > 0.0).then_some((delta, node.id.as_str()))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, id)| id)
        }
        _ => None,
    }
}

/// Draw the graph and a live JSON viewer.
pub fn graph_state_viewer<M>(props: impl IntoValue<GraphStateViewerProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let c = use_chatcn();
        let latest = props.clone();
        let latest_action = props.clone();
        let data = Computed::new(move || read(&props));
        let focused = Signal::new(None::<String>);
        let handles = Keyed::<String, FocusHandle>::new();
        let select = move |id: String| {
            if let Some(action) = gui::untrack(|| read(&latest_action).on_select) {
                action.call(id);
            }
        };
        let shape = Computed::new(move || data.with(|p| place(&p.nodes, &p.edges)));
        let visits = Computed::new(move || {
            data.with(|p| {
                let mut nodes = HashMap::<String, usize>::new();
                let mut edges = HashMap::<(String, String), usize>::new();
                for id in &p.path {
                    let count = nodes.entry(id.clone()).or_default();
                    *count = count.saturating_add(1);
                }
                for step in p.path.windows(2) {
                    if let [source, target] = step {
                        let count = edges.entry((source.clone(), target.clone())).or_default();
                        *count = count.saturating_add(1);
                    }
                }
                (nodes, edges)
            })
        });
        let canvas = div()
            .named("graph-state-viewer-canvas")
            .position(Position::Relative)
            .height(move || {
                let height = (fl(shape.with(|p| p.rows)) * 90.0).max(150.0);
                data.with(|p| p.max_height.map_or(height, |max| max.max(80.0).min(height)))
            })
            .child(sketch(move || {
                let tokens = c.get();
                let placement = shape.get();
                let mut marks: Vec<Mark> = data.with(|p| {
                    p.edges
                        .iter()
                        .filter_map(|edge| {
                            let from = *placement.points.get(&edge.source)?;
                            let to = *placement.points.get(&edge.target)?;
                            let taken = p.current_id.as_ref() == Some(&edge.target)
                                || visits
                                    .with(|(_, edges)| edges.contains_key(&(edge.source.clone(), edge.target.clone())));
                            let color = if taken { tokens.status.blue.fg } else { tokens.border };
                            let dash = (!taken).then_some((4.0, 4.0));
                            Some(if from.0 >= to.0 {
                                Mark::Curve {
                                    from,
                                    to,
                                    c1: (from.0 + 0.12, 0.03),
                                    c2: (to.0 - 0.12, 0.03),
                                    color,
                                    width: 1.5,
                                    dash,
                                }
                            } else {
                                Mark::Line {
                                    pts: vec![from, to],
                                    color,
                                    width: 1.5,
                                    dash,
                                }
                            })
                        })
                        .collect()
                });
                if let Some(at) = data.with(|p| p.current_id.as_ref().and_then(|id| placement.points.get(id)).copied())
                {
                    marks.push(Mark::Dot {
                        at,
                        r: 4.0,
                        color: tokens.status.blue.fg,
                    });
                }
                Sketch { marks, relative: true }
            }))
            .child(each(
                move || data.with(|p| p.nodes.clone()),
                |node: &GraphStateNode| node.id.clone(),
                move |node| {
                    let id = node.key();
                    let pos_id = id.clone();
                    let point = move || shape.with(|p| p.points.get(&pos_id).copied().unwrap_or_default());
                    let horizontal = point.clone();
                    let visit_id = id.clone();
                    let visit = move || visits.with(|(nodes, _)| nodes.get(&visit_id).copied().unwrap_or_default());
                    let current_id = id.clone();
                    let status = move || {
                        data.with(|p| {
                            let current = p.current_id.as_ref().or_else(|| p.path.last());
                            if p.failed_nodes.contains(&current_id) {
                                " · Failed"
                            } else if current != Some(&current_id) {
                                ""
                            } else if p.failed {
                                " · Failed"
                            } else if p.running {
                                " · Now"
                            } else {
                                ""
                            }
                        })
                    };
                    let chosen = id.clone();
                    let selected = move || data.with(|p| p.selected_id.as_ref() == Some(&chosen));
                    let click_id = id.clone();
                    let click = select.clone();
                    let key_select = select.clone();
                    let handle = handles.hold(&id, FocusHandle::new);
                    let tab_id = id.clone();
                    let latest = latest.clone();
                    let available = move || read(&latest).on_select.is_some();
                    let name = {
                        let status = status.clone();
                        move || {
                            node.with_item(|n| {
                                if data.with(|p| p.graph_only) {
                                    format!("{}{}", n.label, status())
                                } else {
                                    format!("{} · {} visits{}", n.label, visit(), status())
                                }
                            })
                        }
                    };
                    let aria = name.clone();
                    div()
                        .named("graph-state-viewer-node")
                        .position(Position::Absolute)
                        .left(move || pct((horizontal().0 - 0.42 / fl(shape.with(|p| p.columns)).max(1.0)) * 100.0))
                        .top(move || pct((point().1 - 0.10) * 100.0))
                        .transition(move || {
                            if data.with(|p| p.animate_layout) && !gui::environment::reduced_motion() {
                                Properties::INSET | Properties::WIDTH
                            } else {
                                Properties::NONE
                            }
                        })
                        .duration_ms(280.0)
                        .width(move || pct(84.0 / fl(shape.with(|p| p.columns)).max(1.0)))
                        .role(Role::Button)
                        .aria_label(move || Some(aria()))
                        .track_focus(handle)
                        .tab_stop(move || {
                            let is_first = data.with(|p| p.nodes.first().is_some_and(|node| node.id == tab_id));
                            available()
                                && focused.with(|id| {
                                    id.as_deref() == Some(tab_id.as_str())
                                        || (is_first
                                            && id.as_ref().is_none_or(|id| !shape.with(|p| p.points.contains_key(id))))
                                })
                        })
                        .height(34.0)
                        .padding_x(6.0)
                        .radius(move || c.get().radius.md)
                        .background(move || c.get().card)
                        .border(1.0)
                        .border_color(move || {
                            if status() == " · Failed" {
                                c.get().status.red.fg
                            } else if selected() || !status().is_empty() {
                                c.get().status.blue.fg
                            } else {
                                c.get().border
                            }
                        })
                        .on_click(move |_| {
                            focused.set(Some(click_id.clone()));
                            click(click_id.clone());
                        })
                        .on_key_down(move |event| {
                            if matches!(event.key, Key::Named(NamedKey::Enter | NamedKey::Space)) {
                                key_select(id.clone());
                                true
                            } else {
                                let next = gui::untrack(|| {
                                    data.with(|props| {
                                        shape
                                            .with(|layout| next_node(props, layout, &id, &event.key).map(str::to_owned))
                                    })
                                });
                                if let Some(next) = next
                                    && let Some(handle) = handles.peek(&next)
                                {
                                    focused.set(Some(next));
                                    handle.focus();
                                    true
                                } else {
                                    false
                                }
                            }
                        })
                        .child(text_bound(name).truncate(true))
                },
            ));
        panel(c, "graph-state-viewer")
            .padding(14.0)
            .gap(10.0)
            .child(canvas)
            .child(show(
                move || data.with(|p| !p.graph_only && p.path.is_empty()),
                || gui::text("Run has not started."),
            ))
            .child(show(
                move || data.with(|p| !p.graph_only),
                move || {
                    super::parts::col(8.0)
                        .child(
                            text_bound(move || {
                                data.with(|p| {
                                    p.path
                                        .iter()
                                        .map(|id| {
                                            p.nodes
                                                .iter()
                                                .find(|node| node.id == *id)
                                                .map_or(id.as_str(), |node| node.label.as_str())
                                        })
                                        .collect::<Vec<_>>()
                                        .join(" → ")
                                })
                            })
                            .named("graph-state-viewer-path"),
                        )
                        .child(
                            text_bound(move || {
                                data.with(|p| {
                                    if p.changed_keys.is_empty() {
                                        String::new()
                                    } else {
                                        format!("Changed: {}", p.changed_keys.join(", "))
                                    }
                                })
                            })
                            .text_color(move || c.get().status.blue.fg),
                        )
                        .child(json_viewer(
                            JsonViewerProps::default()
                                .label("Graph state".to_owned())
                                .data(move || data.with(|p| p.state.clone())),
                        ))
                },
            ))
    })
    .into_element()
}
