//! Branching chat on a pannable canvas with caller-owned node positions.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Computed, DragPhase, Element, FocusHandle, KeyEvent, NamedKey, Signal, TextField, div, drawing, text,
    text_bound,
};

use super::BranchStatus;
use super::branches::{
    BranchProps, Edges, Graph, Placed, Tween, body, branch_composer, branch_setters, column, control, direction,
    excerpt, graph,
};
use crate::theme::use_chatcn;

const CARD: f32 = 320.0;
const GAP: f32 = 54.0;

/// A position in canvas coordinates, independent of the camera.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CanvasPosition {
    /// Horizontal coordinate.
    pub x: f32,
    /// Vertical coordinate.
    pub y: f32,
}

/// Builder for a branching canvas.
#[must_use]
pub struct CanvasChat {
    props: BranchProps,
    minimap: Value<bool>,
    clamp_height: Value<f32>,
    on_move: Option<Callback<(String, CanvasPosition)>>,
}

/// Build a conversation on a zoomable canvas.
pub fn canvas_chat() -> CanvasChat {
    CanvasChat {
        props: BranchProps::default(),
        minimap: Value::Fixed(true),
        clamp_height: Value::Fixed(240.0),
        on_move: None,
    }
}

impl CanvasChat {
    branch_setters!(
        selected_id,
        selected_model,
        default_selected_id,
        on_selected_change,
        render_answer
    );

    /// Show the overview when the canvas is wide enough.
    pub fn minimap<M>(mut self, visible: impl IntoValue<bool, M>) -> Self {
        self.minimap = visible.into_value();
        self
    }

    /// Height at which an answer folds behind Show all.
    pub fn clamp_height<M>(mut self, height: impl IntoValue<f32, M>) -> Self {
        self.clamp_height = height.into_value();
        self
    }

    /// Reports a completed drag or keyboard nudge in canvas coordinates.
    pub fn on_node_move(mut self, f: impl Fn(String, CanvasPosition) + 'static) -> Self {
        self.on_move = Some(Callback::new(move |(id, position)| f(id, position)));
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Camera {
    zoom: f32,
    x: f32,
    y: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            x: 0.0,
            y: 18.0,
        }
    }
}

impl Camera {
    fn screen(self, point: CanvasPosition, width: f32) -> (f32, f32) {
        (
            (point.x + CARD * 0.5) * self.zoom + self.x + width * 0.5,
            point.y * self.zoom + self.y,
        )
    }

    fn zoom_to(&mut self, zoom: f32, anchor: (f32, f32)) {
        let zoom = zoom.clamp(0.02, 2.5);
        let scale = zoom / self.zoom;
        self.x = anchor.0 + (self.x - anchor.0) * scale;
        self.y = anchor.1 + (self.y - anchor.1) * scale;
        self.zoom = zoom;
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Geometry {
    positions: HashMap<String, CanvasPosition>,
    heights: HashMap<String, f32>,
}

impl Geometry {
    fn new(graph: &Graph, heights: HashMap<String, f32>, clamp: f32) -> Self {
        let mut levels = Vec::<f32>::new();
        for row in &graph.rows {
            if row.depth == levels.len() {
                levels.push(0.0);
            }
            if let Some(height) = levels.get_mut(row.depth) {
                *height = height.max(heights.get(&row.node.id).copied().unwrap_or_else(|| {
                    if row.node.role == crate::Role::Assistant {
                        clamp + 42.0
                    } else {
                        52.0
                    }
                }));
            }
        }
        let start: Vec<_> = levels
            .into_iter()
            .scan(0.0, |y, height| {
                let at = *y;
                *y += height + GAP;
                Some(at)
            })
            .collect();
        let positions = graph
            .rows
            .iter()
            .map(|row| {
                let node = &row.node;
                let x = node
                    .x
                    .filter(|x| x.is_finite())
                    .unwrap_or(row.lane * (CARD + GAP) - CARD * 0.5);
                let y = node
                    .y
                    .filter(|y| y.is_finite())
                    .unwrap_or_else(|| start.get(row.depth).copied().unwrap_or_default());
                (node.id.clone(), CanvasPosition { x, y })
            })
            .collect();
        Self { positions, heights }
    }

    fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        self.positions
            .iter()
            .map(|(id, p)| {
                (
                    p.x,
                    p.y,
                    p.x + CARD,
                    p.y + self.heights.get(id).copied().unwrap_or(100.0),
                )
            })
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
    }
}

#[derive(Clone, Debug, PartialEq)]
struct NodeDrag {
    id: String,
    pointer: (f32, f32),
    start: CanvasPosition,
    position: CanvasPosition,
}

fn touch_span(contacts: &[(u64, f32, f32)]) -> Option<(f32, f32, f32)> {
    let [(_, x, y), (_, other_x, other_y), ..] = contacts else {
        return None;
    };
    Some((
        x.midpoint(*other_x),
        y.midpoint(*other_y),
        (x - other_x).hypot(y - other_y),
    ))
}

#[derive(Clone, Copy)]
struct Scene {
    graph: Computed<Rc<Graph>>,
    layout: Computed<Geometry>,
    camera: Signal<Camera>,
    camera_target: Signal<Camera>,
    flight: Tween,
    branch_origins: Signal<HashMap<String, CanvasPosition>>,
    branch_progress: Signal<f32>,
    size: Signal<(f32, f32)>,
    dragging: Signal<Option<NodeDrag>>,
    path: Computed<Vec<String>>,
}

impl Scene {
    fn position(self, id: &str) -> CanvasPosition {
        if let Some(point) = self
            .dragging
            .with(|drag| drag.as_ref().filter(|drag| drag.id == id).map(|drag| drag.position))
        {
            return point;
        }
        let target = self
            .layout
            .with(|layout| layout.positions.get(id).copied().unwrap_or_default());
        self.branch_origins.with(|origins| {
            let Some(origin) = origins.get(id) else { return target };
            let elapsed = self.branch_progress.get() * 8.0;
            let t = if elapsed >= 8.0 {
                1.0
            } else {
                1.0 - (1.0 + elapsed) * (-elapsed).exp()
            };
            CanvasPosition {
                x: origin.x + (target.x - origin.x) * t,
                y: origin.y + (target.y - origin.y) * t,
            }
        })
    }

    fn screen(self, id: &str) -> (f32, f32) {
        self.camera.get().screen(self.position(id), self.size.get().0)
    }

    fn move_camera(self, target: Camera, animated: bool) {
        let camera = self.camera;
        let from = camera.get_untracked();
        self.camera_target.set(target);
        if !animated || from == target {
            self.flight.cancel();
            camera.set(target);
            return;
        }
        self.flight.start(Duration::from_millis(280), move |progress| {
            let t = 1.0 - (1.0 - progress).powi(3);
            camera.set(Camera {
                zoom: from.zoom + (target.zoom - from.zoom) * t,
                x: from.x + (target.x - from.x) * t,
                y: from.y + (target.y - from.y) * t,
            });
        });
    }

    fn fit(self, animated: bool) {
        if let Some((left, top, right, bottom)) = self.layout.with(Geometry::bounds) {
            let (width, height) = self.size.get_untracked();
            let zoom = ((width - 48.0) / (right - left))
                .min((height - 100.0) / (bottom - top))
                .clamp(0.02, 1.0);
            self.move_camera(
                Camera {
                    zoom,
                    x: -left.midpoint(right) * zoom,
                    y: 20.0 - top * zoom,
                },
                animated,
            );
        }
    }

    fn reveal(self, id: &str) {
        self.flight.cancel();
        let ((x, y), height) = gui::untrack(|| {
            (
                self.screen(id),
                self.layout
                    .with(|layout| layout.heights.get(id).copied().unwrap_or(100.0)),
            )
        });
        let (w, h) = self.size.get_untracked();
        self.camera.update(|camera| {
            let inset = 18.0;
            let left = x - CARD * camera.zoom * 0.5;
            let right = x + CARD * camera.zoom * 0.5;
            camera.x += (inset - left).max(0.0) - (right - w + inset).max(0.0);
            camera.y += (inset - y).max(0.0) - (y + height * camera.zoom - h + 76.0).max(0.0);
        });
    }
}

impl IntoElement for CanvasChat {
    fn into_element(self) -> Element {
        let Self {
            props,
            minimap,
            clamp_height,
            on_move,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = graph(props.nodes.clone());
            let selected = once::use_model(props.selection.clone());
            let cleared = Signal::new(false);
            let selection = Computed::new(move || {
                data.with(|tree| {
                    selected
                        .get()
                        .flatten()
                        .filter(|id| tree.get(id).is_some())
                        .or_else(|| {
                            (!selected.is_controlled() && !cleared.get())
                                .then(|| tree.newest_answer.clone())
                                .flatten()
                        })
                })
            });
            let target = Computed::new(move || {
                data.with(|tree| {
                    let row = tree.get(&selection.get()?)?;
                    if row.node.status == BranchStatus::Failed {
                        row.parent
                            .as_ref()
                            .and_then(|id| tree.get(id))
                            .and_then(|row| row.parent.clone())
                    } else {
                        Some(row.node.id.clone())
                    }
                })
            });
            let select = move |id: Option<String>| {
                cleared.set(id.is_none());
                selected.set(id);
            };
            let path = Computed::new(move || data.with(|tree| tree.path(selection.get(), false)));
            let focus = Signal::new(None::<String>);
            let by_key = Signal::new(false);
            let size = Signal::new((0.0_f32, 0.0_f32));
            let camera = Signal::new(Camera::default());
            let dragging = Signal::new(None::<NodeDrag>);
            let heights = Signal::new(HashMap::<String, f32>::new());
            let clamp = Computed::new(move || {
                let height = crate::read(&clamp_height);
                if height.is_finite() {
                    height.clamp(24.0, 8192.0)
                } else {
                    240.0
                }
            });
            let layout = Computed::new(move || data.with(|tree| Geometry::new(tree, heights.get(), clamp.get())));
            let scene = Scene {
                graph: data,
                layout,
                camera,
                camera_target: Signal::new(Camera::default()),
                flight: Tween::new(),
                branch_origins: Signal::new(HashMap::new()),
                branch_progress: Signal::new(1.0),
                size,
                dragging,
                path,
            };
            let grow = Tween::new();
            let _grow = gui::watch(
                move || {
                    data.with(|tree| {
                        tree.rows
                            .iter()
                            .map(|row| row.node.id.clone())
                            .collect::<std::collections::HashSet<_>>()
                    })
                },
                move |ids, before| {
                    let origins = data.with(|tree| {
                        layout.with(|geometry| {
                            ids.difference(before)
                                .filter_map(|id| {
                                    let parent = tree.get(id)?.parent.as_deref()?;
                                    let origin = geometry.positions.get(parent).copied()?;
                                    Some((id.clone(), origin))
                                })
                                .collect::<HashMap<_, _>>()
                        })
                    });
                    if !origins.is_empty() {
                        scene.branch_origins.set(origins);
                        grow.start(Duration::from_millis(295), move |progress| {
                            scene.branch_progress.set(progress);
                            if progress >= 1.0 {
                                scene.branch_origins.set(HashMap::new());
                            }
                        });
                    }
                },
            );
            let _prune = gui::watch(
                move || data.get(),
                move |tree, _| {
                    heights.update(|heights| heights.retain(|id, _| tree.get(id).is_some()));
                    if dragging.with_untracked(|drag| drag.as_ref().is_some_and(|drag| tree.get(&drag.id).is_none())) {
                        dragging.set(None);
                    }
                },
            );
            let current = Computed::new(move || {
                data.with(|tree| {
                    focus
                        .get()
                        .filter(|id| tree.get(id).is_some())
                        .or_else(|| tree.rows.first().map(|row| row.node.id.clone()))
                })
            });
            let labels = props.labels.clone();
            let field = TextField::new("");
            let disabled_value = props.chat.disabled.clone();
            let disabled = Computed::new(move || crate::read(&disabled_value));
            let start_pan = Signal::new(None::<(Camera, f32, f32)>);
            let contacts = Signal::new(Vec::<(u64, f32, f32)>::new());
            let origin = Signal::new((0.0_f32, 0.0_f32));
            let touch = move |event: &gui::events::TouchEvent| {
                use gui::events::TouchPhase;
                let before = contacts.with_untracked(|contacts| touch_span(contacts));
                contacts.update(|contacts| match event.phase {
                    TouchPhase::Started => contacts.push((event.id, event.x, event.y)),
                    TouchPhase::Moved => {
                        if let Some(contact) = contacts.iter_mut().find(|contact| contact.0 == event.id) {
                            *contact = (event.id, event.x, event.y);
                        }
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => contacts.retain(|contact| contact.0 != event.id),
                });
                let after = contacts.with_untracked(|contacts| touch_span(contacts));
                if after.is_some() {
                    start_pan.set(None);
                }
                if let (Some((x, y, span)), Some((next_x, next_y, next_span))) = (before, after)
                    && event.phase == TouchPhase::Moved
                    && span > 1.0
                {
                    scene.flight.cancel();
                    let (left, top) = origin.get_untracked();
                    camera.update(|view| {
                        view.zoom_to(
                            view.zoom * next_span / span,
                            (x - left - size.get_untracked().0 * 0.5, y - top),
                        );
                        view.x += next_x - x;
                        view.y += next_y - y;
                    });
                }
            };
            let pan = move |e: &gui::DragEvent| match e.phase {
                DragPhase::Start => {
                    scene.flight.cancel();
                    if contacts.with_untracked(|contacts| contacts.len() <= 1) {
                        start_pan.set(Some((camera.get_untracked(), e.x, e.y)));
                    }
                }
                DragPhase::Move => {
                    if let Some((mut from, x, y)) = start_pan.get_untracked() {
                        from.x += e.x - x;
                        from.y += e.y - y;
                        camera.set(from);
                    }
                }
                DragPhase::End | DragPhase::Cancel => start_pan.set(None),
            };
            let zoom = move |factor: f32, animated: bool| {
                let mut view = if scene.flight.active() {
                    scene.camera_target.get_untracked()
                } else {
                    camera.get_untracked()
                };
                view.zoom_to(view.zoom * factor, (0.0, size.get_untracked().1 * 0.5));
                scene.move_camera(view, animated);
            };
            let zoom_key = move |event: &KeyEvent| {
                let Some(key) = event.text.as_deref().or(match &event.key {
                    gui::Key::Character(value) => Some(value.as_str()),
                    _ => None,
                }) else {
                    return false;
                };
                match key {
                    "+" | "=" if !event.modifiers.shift || key == "+" => zoom(1.2, false),
                    "-" => zoom(1.0 / 1.2, false),
                    "0" => scene.move_camera(Camera::default(), false),
                    "!" | "1" if event.modifiers.shift => scene.fit(false),
                    _ => return false,
                }
                true
            };
            let cards = {
                let labels = labels.clone();
                let render = props.render.clone();
                let composer = props.composer.clone();
                let has_composer = Computed::new(move || crate::read(&composer));
                each(
                    move || data.with(|tree| tree.rows.clone()),
                    |row: &Placed| row.node.id.clone(),
                    move |row| {
                        let id = move || row.key();
                        let node = Computed::new(move || row.with_item(|row| row.node.clone()));
                        let handle = FocusHandle::new();
                        let interaction = gui::Interaction::new();
                        let is_current = move || current.with(|current| current.as_ref() == Some(&id()));
                        let _follow = gui::watch(is_current, move |on, _| {
                            if *on && by_key.get_untracked() {
                                by_key.set(false);
                                handle.focus();
                            }
                        });
                        let _reveal = gui::watch(
                            move || interaction.focused(),
                            move |on, _| {
                                if *on {
                                    scene.reveal(&id());
                                }
                            },
                        );
                        let expanded = Signal::new(false);
                        let content_height = Signal::new(0.0_f32);
                        let is_answer = move || node.with(|node| node.role == crate::Role::Assistant);
                        let active = move || path.with(|path| path.contains(&id()));
                        let info = labels.clone();
                        let report = on_move.clone();
                        let nudge = on_move.clone();
                        let fold_labels = labels.clone();
                        let branch_label = labels.branch.clone();
                        let branch = move || {
                            if !disabled.get_untracked() {
                                select(Some(id()));
                                if has_composer.get_untracked() {
                                    field.focus.focus();
                                }
                            }
                        };
                        column()
                            .named("canvas-chat-node")
                            .position(Position::Absolute)
                            .left(move || scene.screen(&id()).0 - CARD * camera.get().zoom * 0.5)
                            .top(move || scene.screen(&id()).1)
                            .width(move || CARD * camera.get().zoom)
                            .padding(move || 14.0 * camera.get().zoom)
                            .gap(6.0)
                            .radius(move || c.get().radius.xl)
                            .border(1.0)
                            .border_color(move || {
                                if active() {
                                    c.get().border_strong
                                } else {
                                    c.get().border
                                }
                            })
                            .background(move || if is_answer() { c.get().card } else { c.get().inset })
                            .text_size(move || 14.0 * camera.get().zoom)
                            .interaction(interaction)
                            .track_focus(handle)
                            .tab_stop(is_current)
                            .aria_label(move || {
                                Some(node.with(|node| {
                                    let role = if is_answer() { &info.answer } else { &info.prompt };
                                    let count = data.with(|tree| tree.children(Some(id())).len());
                                    format!("{role}, {}, {count} {}", excerpt(node), info.branch_count)
                                }))
                            })
                            .aria_selected(move || Some(selection.with(|selected| selected.as_ref() == Some(&id()))))
                            .ring(move || interaction.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_measured(move |gui::Placed { bounds, .. }| {
                                let height = bounds.height / camera.get_untracked().zoom;
                                let id = id();
                                if heights
                                    .with_untracked(|map| map.get(&id).is_none_or(|old| (old - height).abs() > 0.5))
                                {
                                    heights.update(|map| {
                                        map.insert(id, height);
                                    });
                                }
                            })
                            .on_click(move |_| {
                                by_key.set(false);
                                focus.set(Some(id()));
                                select(Some(id()));
                            })
                            .on_key_down(move |event| {
                                if event.is(NamedKey::Enter) {
                                    branch();
                                    return true;
                                }
                                if let Some(key) = direction(event) {
                                    if event.modifiers.shift && !disabled.get_untracked() {
                                        let delta = match key {
                                            NamedKey::ArrowUp => (0.0, -24.0),
                                            NamedKey::ArrowDown => (0.0, 24.0),
                                            NamedKey::ArrowLeft => (-24.0, 0.0),
                                            NamedKey::ArrowRight => (24.0, 0.0),
                                            _ => return false,
                                        };
                                        let point = gui::untrack(|| scene.position(&id()));
                                        super::core::call(
                                            nudge.as_ref(),
                                            (
                                                id(),
                                                CanvasPosition {
                                                    x: point.x + delta.0,
                                                    y: point.y + delta.1,
                                                },
                                            ),
                                        );
                                    } else if let Some(next) =
                                        gui::untrack(|| data.with(|tree| tree.step(&id(), key, &path.get(), false)))
                                    {
                                        by_key.set(true);
                                        focus.set(Some(next));
                                    }
                                    return true;
                                }
                                zoom_key(event)
                            })
                            .on_drag(move |event| {
                                if disabled.get_untracked() {
                                    dragging.set(None);
                                    return;
                                }
                                match event.phase {
                                    DragPhase::Start => {
                                        scene.flight.cancel();
                                        if dragging.get_untracked().is_none() {
                                            let start = gui::untrack(|| scene.position(&id()));
                                            dragging.set(Some(NodeDrag {
                                                id: id(),
                                                pointer: (event.x, event.y),
                                                start,
                                                position: start,
                                            }));
                                        }
                                    }
                                    DragPhase::Move => dragging.update(|drag| {
                                        if let Some(drag) = drag.as_mut().filter(|drag| drag.id == id()) {
                                            let zoom = camera.get_untracked().zoom;
                                            drag.position = CanvasPosition {
                                                x: drag.start.x + (event.x - drag.pointer.0) / zoom,
                                                y: drag.start.y + (event.y - drag.pointer.1) / zoom,
                                            };
                                        }
                                    }),
                                    DragPhase::End | DragPhase::Cancel => {
                                        if let Some(drag) = dragging.get_untracked().filter(|drag| drag.id == id()) {
                                            dragging.set(None);
                                            if event.phase == DragPhase::End && drag.position != drag.start {
                                                super::core::call(report.as_ref(), (drag.id, drag.position));
                                            }
                                        }
                                    }
                                }
                            })
                            .child(
                                div()
                                    .overflow(Overflow::Hidden)
                                    .max_height(move || {
                                        if is_answer() && !expanded.get() {
                                            clamp.get() * camera.get().zoom
                                        } else {
                                            f32::MAX
                                        }
                                    })
                                    .child(
                                        div()
                                            .on_measured(move |gui::Placed { bounds, .. }| {
                                                if content_height.get_untracked() != bounds.height {
                                                    content_height.set(bounds.height);
                                                }
                                            })
                                            .child(body(node, render.as_ref(), labels.clone())),
                                    ),
                            )
                            .child(show(
                                move || {
                                    is_answer()
                                        && (expanded.get() || content_height.get() > clamp.get() * camera.get().zoom)
                                },
                                move || {
                                    let show_all = fold_labels.show_all.clone();
                                    let show_less = fold_labels.show_less.clone();
                                    gui::component::dynamic_view(
                                        move || expanded.get(),
                                        move |expanded_now| {
                                            let (label, name) = if *expanded_now {
                                                (&show_less, "canvas-chat-show-less")
                                            } else {
                                                (&show_all, "canvas-chat-show-all")
                                            };
                                            control(c, name, label.clone(), label.clone())
                                                .on_click(move |_| expanded.update(|on| *on = !*on))
                                        },
                                    )
                                },
                            ))
                            .child(show(
                                move || is_answer() && has_composer.get(),
                                move || {
                                    control(c, "canvas-chat-branch", branch_label.clone(), branch_label.clone())
                                        .disabled(move || disabled.get())
                                        .on_click(move |_| branch())
                                },
                            ))
                    },
                )
            };
            let view = div()
                .named("canvas-chat-viewport")
                .position(Position::Relative)
                .flex_grow(1.0)
                .min_height(0.0)
                .overflow(Overflow::Hidden)
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    if size.get_untracked() != (b.width, b.height) {
                        size.set((b.width, b.height));
                    }
                    if origin.get_untracked() != (b.x, b.y) {
                        origin.set((b.x, b.y));
                    }
                })
                .on_wheel(move |event| {
                    scene.flight.cancel();
                    camera.update(|view| {
                        view.x -= event.dx;
                        view.y -= event.dy;
                    });
                    true
                })
                .child(
                    div()
                        .position(Position::Absolute)
                        .inset(0.0)
                        .cursor(Cursor::Grab)
                        .multi_pointer()
                        .on_touch(touch)
                        .on_drag(pan),
                )
                .child(
                    drawing(move || {
                        let lines = scene.graph.with(|tree| {
                            tree.rows
                                .iter()
                                .filter_map(|row| {
                                    let parent = row.parent.as_ref()?;
                                    let (x, y) = scene.screen(parent);
                                    let offset = scene
                                        .layout
                                        .with(|layout| layout.heights.get(parent).copied().unwrap_or_default())
                                        * scene.camera.get().zoom;
                                    let end = scene.screen(&row.node.id);
                                    let color = scene.path.with(|path| {
                                        if path.contains(&row.node.id) {
                                            c.get().fg
                                        } else {
                                            c.get().border_strong
                                        }
                                    });
                                    Some(((x, y + offset), end, color))
                                })
                                .collect()
                        });
                        gui::chunk::Drawing::new(Edges {
                            lines,
                            ink: Vec::new(),
                            across: false,
                        })
                    })
                    .position(Position::Absolute)
                    .inset(0.0),
                )
                .child(cards)
                .child(show(move || data.with(|tree| !tree.rows.is_empty()), {
                    let labels = labels.clone();
                    move || {
                        div()
                            .position(Position::Absolute)
                            .top(10.0)
                            .right(10.0)
                            .role(gui::Role::Toolbar)
                            .aria_label(Some(labels.zoom.clone()))
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .padding(3.0)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .radius(move || c.get().radius.lg)
                            .background(move || c.get().card)
                            .child(shadcn::tooltip(
                                control(c, "canvas-chat-zoom-out", labels.zoom_out.clone(), "−")
                                    .on_click(move |_| zoom(1.0 / 1.2, true)),
                                text(labels.zoom_out.clone()),
                            ))
                            .child(text_bound(move || format!("{:.0}%", camera.get().zoom * 100.0)).text_size(12.0))
                            .child(shadcn::tooltip(
                                control(c, "canvas-chat-zoom-in", labels.zoom_in.clone(), "+")
                                    .on_click(move |_| zoom(1.2, true)),
                                text(labels.zoom_in.clone()),
                            ))
                            .child(shadcn::tooltip(
                                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
                                    .named("canvas-chat-fit")
                                    .aria_label(Some(labels.fit.clone()))
                                    .child(gui::icon(gui::Icon::Square).size(14.0).aria_hidden(true))
                                    .on_click(move |_| scene.fit(true)),
                                text(labels.fit.clone()),
                            ))
                    }
                }))
                .child(show(
                    move || crate::read(&minimap) && size.get().0 >= 560.0 && data.with(|tree| !tree.rows.is_empty()),
                    move || {
                        drawing(move || {
                            let mut lines = Vec::new();
                            layout.with(|layout| {
                                if let Some((left, top, right, bottom)) = layout.bounds() {
                                    let scale = (116.0 / (right - left)).min(68.0 / (bottom - top));
                                    for position in data.with(|tree| {
                                        tree.rows
                                            .iter()
                                            .filter_map(|row| layout.positions.get(&row.node.id).copied())
                                            .collect::<Vec<_>>()
                                    }) {
                                        let x = 6.0 + (position.x - left) * scale;
                                        let y = 6.0 + (position.y - top) * scale;
                                        lines.push(((x, y), (x + CARD * scale, y), c.get().fg_muted));
                                    }
                                    let camera = camera.get();
                                    let size = size.get();
                                    let x = 6.0 + ((-size.0 * 0.5 - camera.x) / camera.zoom - left) * scale;
                                    let y = 6.0 + (-camera.y / camera.zoom - top) * scale;
                                    let right = (x + size.0 / camera.zoom * scale).clamp(1.0, 127.0);
                                    let bottom = (y + size.1 / camera.zoom * scale).clamp(1.0, 79.0);
                                    let x = x.clamp(1.0, 127.0);
                                    let y = y.clamp(1.0, 79.0);
                                    for (a, b) in [
                                        ((x, y), (right, y)),
                                        ((right, y), (right, bottom)),
                                        ((right, bottom), (x, bottom)),
                                        ((x, bottom), (x, y)),
                                    ] {
                                        lines.push((a, b, c.get().border_strong));
                                    }
                                }
                            });
                            gui::chunk::Drawing::new(Edges {
                                lines,
                                ink: Vec::new(),
                                across: true,
                            })
                        })
                        .named("canvas-chat-minimap")
                        .position(Position::Absolute)
                        .right(10.0)
                        .bottom(10.0)
                        .width(130.0)
                        .height(82.0)
                        .overflow(Overflow::Hidden)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .radius(move || c.get().radius.lg)
                        .background(move || c.get().card)
                    },
                ))
                .child(show(move || data.with(|tree| tree.rows.is_empty()), {
                    let empty = labels.empty.clone();
                    move || {
                        div()
                            .position(Position::Absolute)
                            .inset(0.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .child(text(empty.clone()).text_size(14.0).text_color(move || c.get().fg_muted))
                    }
                }));
            let footer_visible = props.composer.clone();
            let clear_branch = props.labels.clear_branch.clone();
            let footer = column()
                .padding(10.0)
                .gap(4.0)
                .child(show(
                    move || crate::read(&footer_visible) && selection.get().is_some(),
                    move || {
                        let labels = labels.clone();
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .gap(8.0)
                            .child(
                                text_bound(move || {
                                    data.with(|tree| {
                                        let Some(row) = selection.get().as_deref().and_then(|id| tree.get(id)) else {
                                            return String::new();
                                        };
                                        if row.node.status == BranchStatus::Failed {
                                            let question =
                                                row.parent.as_deref().and_then(|id| tree.get(id)).unwrap_or(row);
                                            format!("{} “{}”", labels.retry_from, excerpt(&question.node))
                                        } else {
                                            let title = excerpt(&row.node);
                                            let title = if title.is_empty() {
                                                if row.node.status == BranchStatus::Writing {
                                                    &labels.writing
                                                } else {
                                                    &labels.answer
                                                }
                                            } else {
                                                &title
                                            };
                                            format!("{} “{title}”", labels.branching_from)
                                        }
                                    })
                                })
                                .named("canvas-chat-branch-target")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                            )
                            .child(
                                control(c, "canvas-chat-clear-branch", clear_branch.clone(), "×")
                                    .on_click(move |_| select(None)),
                            )
                    },
                ))
                .child(branch_composer(&props, data, move || target.get(), field));
            column()
                .named("canvas-chat")
                .width(pct(100.0))
                .height(pct(100.0))
                .overflow(Overflow::Hidden)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().bg)
                .text_color(move || c.get().fg)
                .child(view)
                .child(footer)
        })
        .into_element()
    }
}
