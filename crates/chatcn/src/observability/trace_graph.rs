//! A trace graph with optional aggregation of matching sibling spans.

use std::collections::{HashMap, HashSet};

use gui::component::{
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Signal, text_bound};

use super::graph_state_viewer::{GraphStateEdge, GraphStateNode, GraphStateViewerProps, graph_state_viewer};
use super::parts::{SpanStatus, TraceSpan, format_span_ms, panel, segmented_with_input, span_rows};
use super::trace_waterfall::latest_spans;
use crate::read;
use crate::theme::use_chatcn;

/// How spans are represented in the graph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TraceGraphMode {
    /// Merge siblings with the same name, recursively.
    #[default]
    Aggregated,
    /// Keep one node per span.
    Expanded,
}

/// The trace graph's mounted inputs.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TraceGraphProps {
    /// The spans, including parent ids.
    pub spans: Vec<TraceSpan>,
    /// The running span.
    pub current_id: Option<String>,
    /// The span selected by the caller.
    pub selected_id: Option<String>,
    /// The largest canvas height.
    pub max_height: f32,
    /// Show a loading state.
    pub loading: bool,
    /// Name above the mode switch.
    pub title: String,
    /// Receive the ids represented by an activated node.
    pub on_select: Option<Callback<Vec<String>>>,
}

impl Default for TraceGraphProps {
    fn default() -> Self {
        Self {
            spans: Vec::new(),
            current_id: None,
            selected_id: None,
            max_height: 420.0,
            loading: false,
            title: "Trace graph".to_owned(),
            on_select: None,
        }
    }
}

impl TraceGraphProps {
    setters!(spans: Vec<TraceSpan>, current_id: Option<String>, selected_id: Option<String>,
        max_height: f32, loading: bool, title: String);

    /// Set the handler for selecting one or more spans.
    #[must_use]
    pub fn on_select(mut self, action: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_select = Some(Callback::new(action));
        self
    }
}

/// A graph builder.
#[must_use]
pub struct TraceGraph {
    props: Value<TraceGraphProps>,
    mode: Bind<TraceGraphMode>,
}

/// Show the structure of a trace.
pub fn trace_graph<M>(props: impl IntoValue<TraceGraphProps, M>) -> TraceGraph {
    TraceGraph {
        props: props.into_value(),
        mode: Bind::default(),
    }
}

impl TraceGraph {
    bind_setters!(mode: TraceGraphMode, mode_model, mode, default_mode, on_mode_change);
}

#[derive(Clone, Debug, PartialEq)]
struct Group {
    label: String,
    ids: Vec<String>,
    duration: f64,
    failed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Graph {
    groups: Vec<Group>,
    edges: Vec<GraphStateEdge>,
    membership: HashMap<String, usize>,
}

fn graph(spans: &[TraceSpan], mode: TraceGraphMode) -> Graph {
    let spans = latest_spans(spans);
    let mut result = Graph::default();
    let mut keys = HashMap::new();
    let mut edges = HashSet::new();
    for row in span_rows(&spans) {
        let Some(span) = spans.get(row.index) else { continue };
        let parent = row
            .parent
            .as_ref()
            .and_then(|parent| result.membership.get(parent).copied());
        let key_name = if mode == TraceGraphMode::Aggregated {
            &span.name
        } else {
            &span.id
        };
        let index = *keys.entry((parent, key_name)).or_insert_with(|| {
            let index = result.groups.len();
            result.groups.push(Group {
                label: span.name.clone(),
                ids: Vec::new(),
                duration: 0.0,
                failed: false,
            });
            index
        });
        if let Some(group) = result.groups.get_mut(index) {
            group.ids.push(span.id.clone());
            group.duration += span.duration_ms.unwrap_or_default();
            group.failed |= span.status == SpanStatus::Error;
            result.membership.insert(span.id.clone(), index);
        }
        if let Some(parent) = parent
            && edges.insert((parent, index))
            && let Some(source) = result.groups.get(parent).and_then(|group| group.ids.first())
            && let Some(target) = result.groups.get(index).and_then(|group| group.ids.first())
        {
            result.edges.push(GraphStateEdge {
                source: source.clone(),
                target: target.clone(),
            });
        }
    }
    result
}

impl IntoElement for TraceGraph {
    fn into_element(self) -> Element {
        let Self { props, mode } = self;
        component(move || {
            let c = use_chatcn();
            let latest = props.clone();
            let data = Computed::new(move || read(&props));
            let mode = use_model(mode);
            let pointer_mode = Signal::new(None::<TraceGraphMode>);
            let graph = Computed::new(move || data.with(|p| graph(&p.spans, mode.get().unwrap_or_default())));
            panel(c, "trace-graph")
                .padding(12.0)
                .gap(8.0)
                .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                .child(segmented_with_input(
                    c,
                    "trace-graph-mode",
                    "Graph mode",
                    vec![
                        ("Aggregated", TraceGraphMode::Aggregated),
                        ("Expanded", TraceGraphMode::Expanded),
                    ],
                    move || mode.get().unwrap_or_default(),
                    move |value, pointer| {
                        pointer_mode.set(pointer.then_some(value));
                        mode.set(value);
                    },
                ))
                .child(show(
                    move || data.with(|p| p.loading),
                    || shadcn::skeleton().height(120.0),
                ))
                .child(show(
                    move || data.with(|p| !p.loading && p.spans.is_empty()),
                    || gui::text("No steps yet"),
                ))
                .child(show(
                    move || data.with(|p| !p.loading && !p.spans.is_empty()),
                    move || {
                        let latest = latest.clone();
                        graph_state_viewer(move || {
                            let latest = latest.clone();
                            let info = graph.get();
                            let id_of = |id: &str| {
                                info.membership
                                    .get(id)
                                    .and_then(|index| info.groups.get(*index))
                                    .and_then(|group| group.ids.first())
                                    .cloned()
                            };
                            let (current, selected, max_height) = data.with(|p| {
                                (
                                    p.current_id.as_deref().and_then(id_of),
                                    p.selected_id.as_deref().and_then(id_of),
                                    p.max_height,
                                )
                            });
                            let nodes = info
                                .groups
                                .iter()
                                .map(|group| GraphStateNode {
                                    id: group.ids.first().cloned().unwrap_or_default(),
                                    label: format!(
                                        "{} · {} {} · {}",
                                        group.label,
                                        group.ids.len(),
                                        if group.ids.len() == 1 { "call" } else { "calls" },
                                        format_span_ms(group.duration)
                                    ),
                                })
                                .collect();
                            let mut result = GraphStateViewerProps::default()
                                .nodes(nodes)
                                .edges(info.edges)
                                .current_id(current.clone())
                                .running(current.is_some())
                                .selected_id(selected);
                            result.graph_only = true;
                            result.animate_layout = pointer_mode.get().is_some_and(|target| mode.get() == Some(target));
                            result.max_height = Some(max_height);
                            result.failed_nodes = info
                                .groups
                                .iter()
                                .filter(|group| group.failed)
                                .filter_map(|group| group.ids.first().cloned())
                                .collect();
                            if read(&latest).on_select.is_some() {
                                result = result.on_select(move |id| {
                                    let ids = gui::untrack(|| {
                                        graph.with(|graph| {
                                            graph
                                                .membership
                                                .get(&id)
                                                .and_then(|index| graph.groups.get(*index))
                                                .map(|group| group.ids.clone())
                                        })
                                    });
                                    if let (Some(ids), Some(action)) = (ids, gui::untrack(|| read(&latest).on_select)) {
                                        action.call(ids);
                                    }
                                });
                            }
                            result
                        })
                    },
                ))
        })
        .into_element()
    }
}
