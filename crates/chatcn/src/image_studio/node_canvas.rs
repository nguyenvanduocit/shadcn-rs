//! Connect typed ports and edit a graph with pointer and keyboard.

use super::studio_parts::{StudioStatus, action, arrow, button, card, character, checked, col, finite, row};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, DragPhase, FocusHandle, Key, NamedKey, Role, Signal, text, text_bound};

/// A port's graph-wide address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanvasPortId {
    /// Node id.
    pub node: String,
    /// Port id within the node.
    pub port: String,
}
/// One typed input or output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanvasPort {
    /// Stable port id.
    pub id: String,
    /// Port label.
    pub label: String,
    /// Data type name, such as image or text.
    pub kind: String,
    /// Whether the port supplies data.
    pub output: bool,
    /// Whether several wires can target this input.
    pub multiple: bool,
}
/// A workflow node.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CanvasNode {
    /// Stable id.
    pub id: String,
    /// Renderer type id.
    pub kind: String,
    /// Display title.
    pub label: String,
    /// Horizontal graph coordinate.
    pub x: f32,
    /// Vertical graph coordinate.
    pub y: f32,
    /// In and out ports.
    pub ports: Vec<CanvasPort>,
    /// Generation state.
    pub status: StudioStatus,
    /// Failure details.
    pub error: Option<String>,
    /// Application data.
    pub data: crate::Json,
}
#[derive(Clone, PartialEq)]
struct NodeKey(CanvasNode);
impl Eq for NodeKey {}
/// Directed connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanvasEdge {
    /// Stable edge id.
    pub id: String,
    /// Output.
    pub source: CanvasPortId,
    /// Input.
    pub target: CanvasPortId,
}
/// Graph viewport transform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasViewport {
    /// Horizontal offset.
    pub x: f32,
    /// Vertical offset.
    pub y: f32,
    /// Zoom factor.
    pub zoom: f32,
}
impl Default for CanvasViewport {
    fn default() -> Self {
        Self {
            x: 16.0,
            y: 16.0,
            zoom: 1.0,
        }
    }
}
/// Color selection for wires.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CanvasWireColor {
    /// Type colors.
    #[default]
    Type,
    /// Neutral.
    Neutral,
}
fn project(v: CanvasViewport, x: f32, y: f32) -> (f32, f32) {
    (v.x + x * v.zoom, v.y + y * v.zoom)
}
fn toggle(selection: gui::UseModel<Vec<String>>, id: &str) {
    selection.update(|ids| {
        if ids.iter().any(|i| i == id) {
            ids.retain(|i| i != id);
        } else {
            ids.push(id.into());
        }
    });
}
fn edge_id(a: &CanvasPortId, b: &CanvasPortId) -> String {
    format!(
        "{}:{}{}:{}{}:{}{}:{}",
        a.node.len(),
        a.node,
        a.port.len(),
        a.port,
        b.node.len(),
        b.node,
        b.port.len(),
        b.port
    )
}
fn connection_ports(
    nodes: &[CanvasNode],
    a: CanvasPortId,
    b: CanvasPortId,
) -> Option<(CanvasPortId, CanvasPortId, bool)> {
    if a.node == b.node {
        return None;
    }
    let port = |id: &CanvasPortId| {
        nodes
            .iter()
            .find(|n| n.id == id.node)?
            .ports
            .iter()
            .find(|p| p.id == id.port)
    };
    let left = port(&a)?;
    let right = port(&b)?;
    if left.output == right.output || left.kind != right.kind {
        return None;
    }
    if left.output {
        Some((a, b, right.multiple))
    } else {
        Some((b, a, left.multiple))
    }
}
/// Configuration for node canvas.
#[non_exhaustive]
#[derive(Clone)]
pub struct NodeCanvasProps {
    /// Graph nodes.
    pub nodes: Bind<Vec<CanvasNode>>,
    /// Graph connections.
    pub edges: Bind<Vec<CanvasEdge>>,
    /// Selected nodes.
    pub selection: Bind<Vec<String>>,
    /// Report accepted connections and any displaced edge.
    pub on_connect: Option<Callback<(CanvasEdge, Option<CanvasEdge>)>>,
    /// Return a rejection reason.
    pub validate_connection: Option<Callback<(CanvasPortId, CanvasPortId), Option<String>>>,
    /// Report a palette drop from the host.
    pub on_node_drop: Option<Callback<(String, (f32, f32))>>,
    /// Retry a failed node.
    pub on_node_retry: Option<Callback<String>>,
    /// Optional renderer by node kind.
    pub node_types: std::collections::BTreeMap<String, std::rc::Rc<dyn Fn(NodeRenderContext) -> Element>>,
    /// Receive the viewport handle after mount.
    pub on_api: Option<Callback<NodeCanvasApi>>,
    /// Pan and zoom only.
    pub read_only: Value<bool>,
    /// Show overview.
    pub minimap: Value<bool>,
    /// Show navigation controls.
    pub controls: Value<bool>,
    /// Grid step, or zero for free movement.
    pub snap_grid: Value<f32>,
    /// Wire color policy.
    pub wire_color: Value<CanvasWireColor>,
    /// Initial pan and zoom.
    pub default_viewport: CanvasViewport,
    /// Minimum zoom.
    pub min_zoom: Value<f32>,
    /// Maximum zoom.
    pub max_zoom: Value<f32>,
    /// Toolbar content.
    pub toolbar: Option<Element>,
    /// Empty graph content.
    pub empty_state: Option<Element>,
    /// Graph loading status.
    pub loading: Value<bool>,
    /// Graph accessible name.
    pub label: Value<String>,
}

impl Default for NodeCanvasProps {
    fn default() -> Self {
        Self {
            nodes: Bind::default_value(Vec::new()),
            edges: Bind::default_value(Vec::new()),
            selection: Bind::default_value(Vec::new()),
            on_connect: None,
            validate_connection: None,
            on_node_drop: None,
            on_node_retry: None,
            node_types: Default::default(),
            on_api: None,
            read_only: Value::Fixed(false),
            minimap: Value::Fixed(true),
            controls: Value::Fixed(true),
            snap_grid: Value::Fixed(8.0),
            wire_color: Value::Fixed(CanvasWireColor::Type),
            default_viewport: CanvasViewport::default(),
            min_zoom: Value::Fixed(0.25),
            max_zoom: Value::Fixed(2.5),
            toolbar: None,
            empty_state: None,
            loading: Value::Fixed(false),
            label: Value::Fixed("Node canvas".into()),
        }
    }
}

impl NodeCanvasProps {
    setters!(node_types: std::collections::BTreeMap<String, std::rc::Rc<dyn Fn(NodeRenderContext) -> Element>>, validate_connection: Option<Callback<(CanvasPortId,CanvasPortId),Option<String>>>, default_viewport: CanvasViewport, toolbar: Option<Element>, empty_state: Option<Element>);
    reactive!(read_only: bool, minimap: bool, controls: bool, snap_grid: f32, wire_color: CanvasWireColor, min_zoom: f32, max_zoom: f32, loading: bool, label: String);
    handler!(on_api: NodeCanvasApi, on_connect: (CanvasEdge,Option<CanvasEdge>), on_node_drop: (String,(f32,f32)), on_node_retry: String);
    binding!(nodes, Vec<CanvasNode>, nodes_model, default_nodes, on_nodes_change);
    binding!(edges, Vec<CanvasEdge>, edges_model, default_edges, on_edges_change);
    binding!(
        selection,
        Vec<String>,
        selection_model,
        default_selection,
        on_selection_change
    );
}

/// Connect typed ports and edit a graph with pointer and keyboard.
pub fn node_canvas(props: NodeCanvasProps) -> Element {
    component(move || {
        let nodes = use_model(props.nodes);
        let edges = use_model(props.edges);
        let selected = use_model(props.selection);
        let viewport = Signal::new(props.default_viewport);
        let wire = Signal::new(None::<CanvasPortId>);
        let message = Signal::new(String::new());
        let grid = props.snap_grid;
        let readonly = props.read_only;
        let drop_lock = readonly.clone();
        let edit_lock = readonly.clone();
        let min = props.min_zoom;
        let max = props.max_zoom;
        let set_zoom = move |amount: f32| {
            let low = finite(read(&min), 0.05, 8.0, 0.25);
            let high = finite(read(&max), low, 8.0, 2.5);
            viewport.update(|v| v.zoom = finite(amount, low, high, 1.0));
        };
        let zoom = move || finite(viewport.get().zoom, 0.05, 8.0, 1.0);
        let sync_nodes = Computed::new(move || nodes.get().unwrap_or_default());
        let sync_edges = Computed::new(move || edges.get().unwrap_or_default());
        let validate = props.validate_connection;
        let connected = props.on_connect;
        let pick_port = Callback::new(move |port: CanvasPortId| {
            if read(&edit_lock) {
                return;
            }
            let Some(first) = wire.get_untracked() else {
                wire.set(Some(port));
                message.set("Connection started".into());
                return;
            };
            wire.set(None);
            let all = nodes.get_untracked().unwrap_or_default();
            let Some((source, target, multiple)) = connection_ports(&all, first, port) else {
                message.set("Connect different nodes with matching input and output types".into());
                return;
            };
            if let Some(reason) = validate
                .as_ref()
                .and_then(|f| f.call((source.clone(), target.clone())))
                .flatten()
            {
                message.set(reason);
                return;
            }
            let mut all_edges = edges.get_untracked().unwrap_or_default();
            if all_edges.iter().any(|e| e.source == source && e.target == target) {
                return;
            }
            let replaced = if multiple {
                None
            } else {
                all_edges
                    .iter()
                    .position(|e| e.target == target)
                    .map(|n| all_edges.remove(n))
            };
            let id = edge_id(&source, &target);
            if all_edges.iter().any(|e| e.id == id) {
                message.set("This connection id is already in use".into());
                return;
            }
            let next = CanvasEdge { id, source, target };
            all_edges.push(next.clone());
            edges.set(all_edges);
            if let Some(f) = &connected {
                f.call((next, replaced));
            }
            message.set("Connected ports".into());
        });
        let key_lock = readonly.clone();
        let move_lock = readonly.clone();
        let movement = Callback::new(move |(id, dx, dy, snap): (String, f32, f32, bool)| {
            if read(&move_lock) {
                return;
            }
            let marked = selected.get_untracked().unwrap_or_default();
            let group = marked.contains(&id);
            let grid = read(&grid);
            nodes.update(|nodes| {
                for n in nodes
                    .iter_mut()
                    .filter(|n| n.id == id || (group && marked.contains(&n.id)))
                {
                    n.x += dx;
                    n.y += dy;
                    if snap && grid.is_finite() && grid > 0.0 {
                        n.x = (n.x / grid).round() * grid;
                        n.y = (n.y / grid).round() * grid;
                    }
                }
            });
        });
        let delete = move || {
            let ids = selected.get_untracked().unwrap_or_default();
            nodes.update(|all| all.retain(|n| !ids.contains(&n.id)));
            edges.update(|all| all.retain(|e| !ids.contains(&e.source.node) && !ids.contains(&e.target.node)));
            selected.set(Vec::new());
            wire.set(None);
        };
        let stage_drag = Signal::new(None::<(f32, f32, CanvasViewport)>);
        let zoom_in = set_zoom.clone();
        let zoom_out = set_zoom.clone();
        let keyboard_zoom = set_zoom.clone();
        let zoom_api = set_zoom.clone();
        let on_drop = props.on_node_drop;
        let api = NodeCanvasApi {
            viewport,
            zoom: Callback::new(zoom_api),
            drop: Callback::new(move |(kind, at)| {
                if !read(&drop_lock) {
                    if let Some(f) = &on_drop {
                        f.call((kind, at));
                    }
                }
            }),
        };
        if let Some(receive) = props.on_api {
            gui::on_mounted(move || {
                receive.call(api);
            });
        }
        let c = crate::use_chatcn();
        let controls = props.controls;
        let wire_color = props.wire_color;
        card()
            .named("node-canvas")
            .child(row(4.0).children(props.toolbar).child(show(
                move || read(&controls),
                move || {
                    let up = zoom_in.clone();
                    let down = zoom_out.clone();
                    row(4.0)
                        .child(action("node-canvas-zoom-in", "Zoom in", move || {
                            up(gui::untrack(zoom) + 0.1)
                        }))
                        .child(action("node-canvas-zoom-out", "Zoom out", move || {
                            down(gui::untrack(zoom) - 0.1)
                        }))
                        .child(action("node-canvas-fit", "Fit", move || {
                            viewport.set(CanvasViewport::default())
                        }))
                },
            )))
            .child(
                col(0.0)
                    .named("node-canvas-plane")
                    .focusable()
                    .role(Role::Group)
                    .aria_label(move || Some(read(&props.label)))
                    .height(480.0)
                    .position(Position::Relative)
                    .overflow(Overflow::Hidden)
                    .radius(move || c.get().radius.lg)
                    .background(move || c.get().inset)
                    .on_key_down(move |e| {
                        if character(e, "+") {
                            keyboard_zoom(gui::untrack(zoom) + 0.1);
                            return true;
                        }
                        if character(e, "-") {
                            keyboard_zoom(gui::untrack(zoom) - 0.1);
                            return true;
                        }
                        if e.modifiers.shift
                            && (character(e, "1") || character(e, "0") || character(e, "!") || character(e, ")"))
                        {
                            viewport.set(CanvasViewport::default());
                            return true;
                        }
                        if e.key == Key::Named(NamedKey::Escape) {
                            wire.set(None);
                            return true;
                        }
                        if !read(&key_lock) {
                            if e.modifiers.primary() && character(e, "a") {
                                selected.set(
                                    nodes
                                        .with(|n| n.iter().map(|n| n.id.clone()).collect())
                                        .unwrap_or_default(),
                                );
                                return true;
                            }
                            if matches!(e.key, Key::Named(NamedKey::Backspace | NamedKey::Delete)) {
                                delete();
                                return true;
                            }
                        }
                        if let Some((x, y)) = arrow(e) {
                            let step = if e.modifiers.shift { 64.0 } else { 16.0 };
                            viewport.update(|v| {
                                v.x += x * step;
                                v.y += y * step;
                            });
                            true
                        } else {
                            false
                        }
                    })
                    .on_drag(move |e| match e.phase {
                        DragPhase::Start if !e.on_control => stage_drag.set(Some((e.x, e.y, viewport.get_untracked()))),
                        DragPhase::Move | DragPhase::End => {
                            if let Some((x, y, v)) = stage_drag.get_untracked() {
                                viewport.set(CanvasViewport {
                                    x: v.x + e.x - x,
                                    y: v.y + e.y - y,
                                    ..v
                                });
                            }
                            if e.phase == DragPhase::End {
                                stage_drag.set(None);
                            }
                        }
                        DragPhase::Cancel => stage_drag.set(None),
                        DragPhase::Start => {}
                    })
                    .child(gui::component::dynamic_view(
                        move || {
                            let v = viewport.get();
                            let ns = sync_nodes.get();
                            let es = sync_edges.get();
                            let neutral = read(&wire_color) == CanvasWireColor::Neutral;
                            es.iter()
                                .filter_map(|e| {
                                    let a = ns.iter().find(|n| n.id == e.source.node)?;
                                    let b = ns.iter().find(|n| n.id == e.target.node)?;
                                    Some(WireShape(
                                        project(v, a.x + 162.0, a.y + 40.0),
                                        project(v, b.x, b.y + 40.0),
                                        if neutral { c.get().border_strong } else { c.get().accent },
                                    ))
                                })
                                .collect::<Vec<_>>()
                        },
                        |wires| {
                            gui::figures(
                                wires
                                    .iter()
                                    .map(|&WireShape((ax, ay), (bx, by), color)| {
                                        let bend = (bx - ax).abs().max(16.0) * 0.5;
                                        gui::Path::builder()
                                            .move_to(ax, ay)
                                            .cubic_to(ax + bend, ay, bx - bend, by, bx, by)
                                            .stroke(color, 2.0)
                                    })
                                    .collect(),
                            )
                            .position(Position::Absolute)
                            .width(pct(100.0))
                            .height(pct(100.0))
                            .pass_through()
                        },
                    ))
                    .child(each(
                        move || {
                            sync_nodes
                                .get()
                                .into_iter()
                                .map(|mut node| {
                                    node.x = finite(node.x, -1e6, 1e6, 0.0);
                                    node.y = finite(node.y, -1e6, 1e6, 0.0);
                                    NodeKey(node)
                                })
                                .collect()
                        },
                        |n| n.0.id.clone(),
                        move |item| {
                            let id = item.key();
                            let action_id = id.clone();
                            let label_id = id.clone();
                            let click_id = id.clone();
                            let selected_node =
                                move || selected.with(|ids| ids.contains(&label_id)).unwrap_or_default();
                            let selected_node = std::rc::Rc::new(selected_node);
                            let highlight = selected_node.clone();
                            let readonly = readonly.clone();
                            let key_lock = readonly.clone();
                            let drag_lock = readonly.clone();
                            let controls = FocusHandle::new();
                            let node_focus = FocusHandle::new();
                            let port = pick_port.clone();
                            let move_key = movement.clone();
                            let drag = movement.clone();
                            let last = Signal::new(None::<(f32, f32)>);
                            let retry = props.on_node_retry.clone();
                            let body_lock = readonly.clone();
                            let requested = props.node_types.clone();
                            let body_id = id.clone();
                            let edit = Callback::new(move |data: crate::Json| {
                                if !read(&body_lock) {
                                    nodes.update(|all| {
                                        if let Some(n) = all.iter_mut().find(|n| n.id == body_id) {
                                            n.data = data;
                                        }
                                    });
                                }
                            });
                            let edit_lock = readonly.clone();
                            let port_lock = readonly.clone();
                            let badge_id = id.clone();
                            let port_id = id.clone();
                            col(4.0)
                                .position(Position::Absolute)
                                .width(move || 162.0 * zoom())
                                .padding(8.0)
                                .left(move || item.with_item(|n| project(viewport.get(), n.0.x, n.0.y).0))
                                .top(move || item.with_item(|n| project(viewport.get(), n.0.x, n.0.y).1))
                                .border(1.0)
                                .border_color(move || if highlight() { c.get().accent } else { c.get().border })
                                .radius(move || c.get().radius.md)
                                .background(move || c.get().card)
                                .child(
                                    button("node-canvas-node", move || item.with_item(|n| n.0.label.clone()))
                                        .track_focus(node_focus)
                                        .aria_selected(move || Some(selected_node()))
                                        .disabled(move || read(&readonly))
                                        .on_click(move |_| selected.set(vec![click_id.clone()]))
                                        .on_key_down(move |e| {
                                            if read(&key_lock) {
                                                return false;
                                            }
                                            if e.key == Key::Named(NamedKey::Space) {
                                                toggle(selected, &action_id);
                                                return true;
                                            }
                                            if e.key == Key::Named(NamedKey::Enter) {
                                                controls.focus();
                                                return true;
                                            }
                                            if let Some((x, y)) = arrow(e) {
                                                let step = if e.modifiers.shift { 40.0 } else { 8.0 };
                                                move_key.call((action_id.clone(), x * step, y * step, true));
                                                true
                                            } else {
                                                false
                                            }
                                        })
                                        .on_drag(move |e| {
                                            if read(&drag_lock) {
                                                return;
                                            }
                                            match e.phase {
                                                DragPhase::Start => last.set(Some((e.x, e.y))),
                                                DragPhase::Move | DragPhase::End => {
                                                    if let Some((x, y)) = last.get_untracked() {
                                                        let zoom = gui::untrack(zoom);
                                                        drag.call((
                                                            id.clone(),
                                                            (e.x - x) / zoom,
                                                            (e.y - y) / zoom,
                                                            e.phase == DragPhase::End,
                                                        ));
                                                    }
                                                    last.set((e.phase == DragPhase::Move).then_some((e.x, e.y)));
                                                }
                                                DragPhase::Cancel => last.set(None),
                                            }
                                        }),
                                )
                                .child(gui::component::dynamic_view(
                                    move || item.with_item(|n| n.0.kind.clone()),
                                    move |kind| {
                                        let edit = edit.clone();
                                        let locked = edit_lock.clone();
                                        if let Some(render) = requested.get(kind) {
                                            render(NodeRenderContext {
                                                node: Computed::new(move || item.with_item(|n| n.0.clone())),
                                                selected: Computed::new(move || {
                                                    selected
                                                        .with(|ids| item.with_item(|n| ids.contains(&n.0.id)))
                                                        .unwrap_or_default()
                                                }),
                                                update_data: edit.clone(),
                                            })
                                        } else {
                                            super::node_card_set::node_card(
                                                super::node_card_set::NodeCardProps::default()
                                                    .node(move || item.with_item(|n| n.0.clone()))
                                                    .read_only(move || read(&locked))
                                                    .on_node_change(move |node| {
                                                        edit.call(node.data);
                                                    }),
                                            )
                                        }
                                    },
                                ))
                                .child(
                                    row(4.0)
                                        .focusable()
                                        .track_focus(controls)
                                        .on_key_down(move |e| {
                                            if e.key == Key::Named(NamedKey::Escape) {
                                                wire.set(None);
                                                node_focus.focus();
                                                true
                                            } else {
                                                false
                                            }
                                        })
                                        .child(each(
                                            move || item.with_item(|n| n.0.ports.clone()),
                                            |p| p.id.clone(),
                                            move |io| {
                                                let id = CanvasPortId {
                                                    node: port_id.clone(),
                                                    port: io.key(),
                                                };
                                                let selected = id.clone();
                                                let delete = id.clone();
                                                let connect = port.clone();
                                                let lock = port_lock.clone();
                                                let remove_lock = lock.clone();
                                                button("node-canvas-port", move || io.with_item(|p| p.label.clone()))
                                                    .disabled(move || read(&lock))
                                                    .aria_pressed(move || {
                                                        checked(wire.with(|w| w.as_ref() == Some(&selected)))
                                                    })
                                                    .on_click(move |_| {
                                                        connect.call(id.clone());
                                                    })
                                                    .on_key_down(move |e| {
                                                        if e.key == Key::Named(NamedKey::Delete) && !read(&remove_lock)
                                                        {
                                                            edges.update(|edges| {
                                                                edges.retain(|e| {
                                                                    e.source != delete && e.target != delete
                                                                })
                                                            });
                                                            true
                                                        } else {
                                                            false
                                                        }
                                                    })
                                            },
                                        )),
                                )
                                .child(show(
                                    move || item.with_item(|n| n.0.status == StudioStatus::Failed),
                                    move || {
                                        let retry = retry.clone();
                                        let id = badge_id.clone();
                                        action("node-canvas-retry", "Retry node", move || {
                                            if let Some(f) = &retry {
                                                f.call(id.clone());
                                            }
                                        })
                                    },
                                ))
                        },
                    ))
                    .child(show(
                        move || read(&props.loading),
                        || text("Loading graph…").role(Role::Status),
                    ))
                    .child(show(
                        move || sync_nodes.with(Vec::is_empty),
                        move || {
                            col(4.0)
                                .children(props.empty_state.clone())
                                .child(text("Add a node to start a workflow"))
                        },
                    ))
                    .child(show(
                        move || {
                            read(&props.minimap) && gui::environment::window_size().is_some_and(|(w, _)| w >= 520.0)
                        },
                        move || {
                            text_bound(move || format!("{} nodes · {:.0}%", sync_nodes.with(Vec::len), 100.0 * zoom()))
                                .position(Position::Absolute)
                                .bottom(8.0)
                                .right(8.0)
                                .padding(4.0)
                                .background(move || c.get().card)
                        },
                    )),
            )
            .child(crate::conversation::parts::announcer("node-canvas-live", move || {
                message.get()
            }))
    })
    .into_element()
}

#[derive(Clone, Copy, Debug)]
struct WireShape((f32, f32), (f32, f32), gui::Color);
impl PartialEq for WireShape {
    fn eq(&self, other: &Self) -> bool {
        self.0.0.to_bits() == other.0.0.to_bits()
            && self.0.1.to_bits() == other.0.1.to_bits()
            && self.1.0.to_bits() == other.1.0.to_bits()
            && self.1.1.to_bits() == other.1.1.to_bits()
            && self.2.to_rgba().map(f32::to_bits) == other.2.to_rgba().map(f32::to_bits)
    }
}
impl Eq for WireShape {}

/// Data and writer supplied to a custom node renderer.
#[derive(Clone)]
pub struct NodeRenderContext {
    /// Live node data.
    pub node: Computed<CanvasNode>,
    /// Live selection.
    pub selected: Computed<bool>,
    /// Update this node's data.
    pub update_data: Callback<crate::Json>,
}
/// Viewport and palette-drop commands for a mounted graph.
#[derive(Clone)]
pub struct NodeCanvasApi {
    viewport: Signal<CanvasViewport>,
    zoom: Callback<f32>,
    drop: Callback<(String, (f32, f32))>,
}
impl NodeCanvasApi {
    /// Set the viewport transform.
    pub fn set_viewport(&self, viewport: CanvasViewport) {
        if self.viewport.is_alive() {
            self.viewport.set(CanvasViewport {
                x: viewport.x,
                y: viewport.y,
                ..self.viewport.get_untracked()
            });
            self.zoom.call(viewport.zoom);
        }
    }
    /// Zoom in around the viewport origin.
    pub fn zoom_in(&self) {
        if self.viewport.is_alive() {
            self.zoom.call(self.viewport.get_untracked().zoom + 0.1);
        }
    }
    /// Zoom out around the viewport origin.
    pub fn zoom_out(&self) {
        if self.viewport.is_alive() {
            self.zoom.call(self.viewport.get_untracked().zoom - 0.1);
        }
    }
    /// Reset pan and zoom.
    pub fn fit_view(&self) {
        self.set_viewport(CanvasViewport::default());
    }
    /// Put a graph coordinate at a viewport position.
    pub fn reveal(&self, at: (f32, f32), position: (f32, f32)) {
        if self.viewport.is_alive() {
            let v = self.viewport.get_untracked();
            self.set_viewport(CanvasViewport {
                x: position.0 - at.0 * v.zoom,
                y: position.1 - at.1 * v.zoom,
                ..v
            });
        }
    }
    /// Pass a host palette drop to the graph.
    pub fn drop_node(&self, kind: String, at: (f32, f32)) {
        self.drop.call((kind, at));
    }
}
