//! The node and path contract shared by the two branching chats.

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::time::Duration;

use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Computed, Element, TextField, div, text, text_bound};

use super::core::{Chat, ComposerParts, Sender, composer};
use crate::composer::PromptInputVariant;
use crate::content::{MarkdownProps, markdown};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Owns the timer for a retargetable animation. Timer cleanup stays inside each flight's scope.
#[derive(Clone, Copy)]
pub(super) struct Tween {
    owner: gui::Scope,
    flight: gui::Signal<Option<gui::Scope>>,
}

impl Tween {
    pub fn new() -> Self {
        Self {
            owner: gui::Scope::new(),
            flight: gui::Signal::new(None),
        }
    }

    pub fn cancel(self) {
        if let Some(flight) = self.flight.get_untracked() {
            self.flight.set(None);
            flight.dispose();
        }
    }

    pub fn active(self) -> bool {
        self.flight.with_untracked(Option::is_some)
    }

    pub fn start(self, duration: Duration, sample: impl Fn(f32) + Copy + 'static) {
        self.cancel();
        if crate::motion::reduced() || duration.is_zero() {
            sample(1.0);
            return;
        }
        let scope = self.owner.run(gui::Scope::new);
        self.flight.set(Some(scope));
        sample(0.0);
        if self.flight.is_alive() && self.flight.get_untracked() == Some(scope) {
            self.tick(scope, gui::clock::current_time(), duration, sample);
        }
    }

    fn tick(self, scope: gui::Scope, started: Duration, duration: Duration, sample: impl Fn(f32) + Copy + 'static) {
        let elapsed = gui::clock::current_time().saturating_sub(started);
        let delay = duration.saturating_sub(elapsed).min(Duration::from_millis(16));
        let _timer = scope.run(|| {
            gui::clock::after(delay, move || {
                let elapsed = gui::clock::current_time().saturating_sub(started);
                let progress = (elapsed.as_secs_f32() / duration.as_secs_f32()).min(1.0);
                sample(progress);
                if self.flight.is_alive() && self.flight.get_untracked() == Some(scope) {
                    if elapsed >= duration {
                        self.cancel();
                    } else {
                        self.tick(scope, started, duration, sample);
                    }
                }
            })
        });
    }
}

/// The state of an individual branch answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BranchStatus {
    #[default]
    /// The turn is complete.
    Ready,
    /// The answer is still arriving.
    Writing,
    /// The answer ended in an error.
    Failed,
}

/// A question or answer in a branching conversation.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BranchNode {
    /// Stable identifier within the conversation.
    pub id: String,
    /// Id of the preceding node, or none for a root.
    pub parent_id: Option<String>,
    /// Author of the turn.
    pub role: crate::Role,
    /// Question or answer content.
    pub text: String,
    /// Whether the turn is complete, writing or failed.
    pub status: BranchStatus,
    /// Detail shown on a failed turn.
    pub error: Option<String>,
    /// Short title for the map and branch picker.
    pub label: Option<String>,
    /// Pinned horizontal canvas coordinate.
    pub x: Option<f32>,
    /// Pinned vertical canvas coordinate.
    pub y: Option<f32>,
}

impl BranchNode {
    /// A completed root turn with the given content.
    pub fn new(id: impl Into<String>, role: crate::Role, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            parent_id: None,
            role,
            text: text.into(),
            status: BranchStatus::Ready,
            error: None,
            label: None,
            x: None,
            y: None,
        }
    }

    /// Place this turn after the node with this id.
    pub fn parent(mut self, id: impl Into<String>) -> Self {
        self.parent_id = Some(id.into());
        self
    }
}

/// A prompt and the node from which it continues.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchSend {
    /// The submitted draft.
    pub text: String,
    /// Id of the preceding node, or none for a root.
    pub parent_id: Option<String>,
}

/// Localized labels shared by the map, canvas, and composer.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct BranchLabels {
    /// Input placeholder and accessible name.
    pub placeholder: String,
    /// Empty conversation guidance.
    pub empty: String,
    /// Loading announcement.
    pub loading: String,
    /// Name of the path map.
    pub map: String,
    /// Name of the transcript.
    pub thread: String,
    /// Name prefix for question nodes.
    pub prompt: String,
    /// Name prefix for answer nodes.
    pub answer: String,
    /// Status while an answer arrives.
    pub writing: String,
    /// Status when an answer fails.
    pub failed: String,
    /// Action that targets an answer for the next prompt.
    pub branch: String,
    /// Prefix before the parent excerpt.
    pub branching_from: String,
    /// Prefix before the original question when retrying.
    pub retry_from: String,
    /// Action that clears an explicit branch.
    pub clear_branch: String,
    /// Action that opens the previous sibling.
    pub previous: String,
    /// Action that opens the next sibling.
    pub next: String,
    /// Action that unfolds an answer.
    pub show_all: String,
    /// Action that folds an answer.
    pub show_less: String,
    /// Name of the zoom toolbar.
    pub zoom: String,
    /// Name and shortcut for zooming in.
    pub zoom_in: String,
    /// Name and shortcut for zooming out.
    pub zoom_out: String,
    /// Name and shortcut for fitting the canvas.
    pub fit: String,
    /// Unit after the number of child branches.
    pub branch_count: String,
}

impl Default for BranchLabels {
    fn default() -> Self {
        Self {
            placeholder: "Ask a question…".into(),
            empty: "Ask a question to begin a conversation.".into(),
            loading: "Loading conversation…".into(),
            map: "Map".into(),
            thread: "Conversation".into(),
            prompt: "Question".into(),
            answer: "Answer".into(),
            writing: "Writing".into(),
            failed: "Failed".into(),
            branch: "Branch from here".into(),
            branching_from: "Continuing from".into(),
            retry_from: "Another take on".into(),
            clear_branch: "Clear branch target".into(),
            previous: "Previous version".into(),
            next: "Next version".into(),
            show_all: "Show all".into(),
            show_less: "Show less".into(),
            zoom: "Canvas zoom".into(),
            zoom_in: "Zoom in (+)".into(),
            zoom_out: "Zoom out (-)".into(),
            fit: "Fit to view (Shift+1)".into(),
            branch_count: "branches".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Placed {
    pub node: BranchNode,
    pub depth: usize,
    pub lane: f32,
    pub parent: Option<String>,
}

// Graph construction removes non-finite pins and only assigns finite lane numbers.
impl Eq for Placed {}

#[derive(Default, PartialEq)]
pub(super) struct Graph {
    pub rows: Vec<Placed>,
    index: HashMap<String, usize>,
    children: HashMap<Option<String>, Vec<String>>,
    pub newest: Option<String>,
    pub newest_answer: Option<String>,
}

impl Graph {
    /// Normalize a flat list into a forest and assign its lanes.
    pub fn new(mut nodes: Vec<BranchNode>) -> Self {
        let mut seen = HashSet::new();
        nodes.reverse();
        nodes.retain(|node| seen.insert(node.id.clone()));
        nodes.reverse();
        let newest = nodes.last().map(|node| node.id.clone());
        let newest_answer = nodes
            .iter()
            .rev()
            .find(|node| node.role == crate::Role::Assistant)
            .map(|node| node.id.clone());
        let mut buckets = HashMap::<Option<String>, Vec<BranchNode>>::new();
        for mut node in nodes {
            node.x = node.x.filter(|x| x.is_finite());
            node.y = node.y.filter(|y| y.is_finite());
            let parent = node.parent_id.clone().filter(|id| id != &node.id && seen.contains(id));
            buckets.entry(parent).or_default().push(node);
        }
        let roots = buckets.remove(&None).unwrap_or_default();
        let mut graph = Self {
            newest,
            newest_answer,
            ..Self::default()
        };
        let mut queue = VecDeque::new();
        let mut next_lane = 0.0;
        for node in roots {
            queue.push_back((node, None, 0_usize, next_lane));
            next_lane += 1.0;
        }
        let mut detached: Vec<_> = buckets.values().flatten().map(|node| node.id.clone()).collect();
        detached.sort_unstable();
        let mut detached = detached.into_iter();
        loop {
            if let Some((node, parent, depth, lane)) = queue.pop_front() {
                let id = node.id.clone();
                if graph.index.contains_key(&id) {
                    continue;
                }
                graph.index.insert(id.clone(), graph.rows.len());
                graph.children.entry(parent.clone()).or_default().push(id.clone());
                graph.rows.push(Placed {
                    node,
                    depth,
                    lane,
                    parent,
                });
                for (index, child) in buckets
                    .remove(&Some(id.clone()))
                    .unwrap_or_default()
                    .into_iter()
                    .enumerate()
                {
                    let child_lane = if index == 0 {
                        lane
                    } else {
                        let lane = next_lane;
                        next_lane += 1.0;
                        lane
                    };
                    queue.push_back((child, Some(id.clone()), depth.saturating_add(1), child_lane));
                }
            } else if let Some(id) = detached.find(|id| !graph.index.contains_key(id)) {
                // A parent cycle has no root. Cut one edge deterministically.
                if let Some(node) = buckets.values().flatten().find(|node| node.id == id).cloned() {
                    queue.push_back((node, None, 0, next_lane));
                    next_lane += 1.0;
                }
            } else {
                break;
            }
        }
        graph
    }

    pub fn get(&self, id: &str) -> Option<&Placed> {
        self.index.get(id).and_then(|index| self.rows.get(*index))
    }

    pub fn children(&self, parent: Option<String>) -> &[String] {
        self.children.get(&parent).map_or(&[], Vec::as_slice)
    }

    pub fn siblings(&self, id: &str) -> (usize, &[String]) {
        let siblings = self.children(self.get(id).and_then(|row| row.parent.clone()));
        (siblings.iter().position(|sibling| sibling == id).unwrap_or(0), siblings)
    }

    pub fn path(&self, selected: Option<String>, to_leaf: bool) -> Vec<String> {
        let Some(mut id) = selected.filter(|id| self.get(id).is_some()) else {
            return Vec::new();
        };
        if to_leaf {
            while let Some(child) = self.children(Some(id.clone())).last() {
                id.clone_from(child);
            }
        }
        let mut path = Vec::new();
        while let Some(row) = self.get(&id) {
            path.push(id);
            let Some(parent) = row.parent.clone() else { break };
            id = parent;
        }
        path.reverse();
        path
    }

    pub fn step(&self, id: &str, direction: gui::NamedKey, path: &[String], across: bool) -> Option<String> {
        use gui::NamedKey::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, End, Home};
        let (up, down, previous, next) = if across {
            (ArrowLeft, ArrowRight, ArrowUp, ArrowDown)
        } else {
            (ArrowUp, ArrowDown, ArrowLeft, ArrowRight)
        };
        if direction == up {
            return self.get(id)?.parent.clone();
        }
        if direction == down {
            let children = self.children(Some(id.to_owned()));
            return children
                .iter()
                .find(|child| path.contains(child))
                .or_else(|| children.last())
                .cloned();
        }
        if direction == previous || direction == next {
            let (index, siblings) = self.siblings(id);
            let adjacent = if direction == previous {
                index.checked_sub(1)?
            } else {
                index.saturating_add(1)
            };
            return siblings.get(adjacent).cloned();
        }
        match direction {
            Home => self.rows.first().map(|row| row.node.id.clone()),
            End => path.last().cloned(),
            _ => None,
        }
    }
}

pub(super) type RenderNode = Rc<dyn Fn(Computed<BranchNode>) -> Element>;

#[derive(Clone)]
pub(super) struct BranchProps {
    pub nodes: Value<Vec<BranchNode>>,
    pub selection: Bind<Option<String>>,
    pub chat: Chat,
    pub on_send: Option<Callback<BranchSend>>,
    pub composer: Value<bool>,
    pub labels: BranchLabels,
    pub render: Option<RenderNode>,
}

impl Default for BranchProps {
    fn default() -> Self {
        Self {
            nodes: Value::Fixed(Vec::new()),
            selection: Bind::default(),
            chat: Chat::default(),
            on_send: None,
            composer: Value::Fixed(true),
            labels: BranchLabels::default(),
            render: None,
        }
    }
}

macro_rules! branch_setters {
    ($value:ident, $model:ident, $default:ident, $change:ident, $render:ident) => {
        /// Flat list of turns, as a value or a binding.
        pub fn nodes<M>(mut self, nodes: impl gui::value::IntoValue<Vec<super::BranchNode>, M>) -> Self {
            self.props.nodes = nodes.into_value();
            self
        }

        /// Selection kept by the caller, as a value or a binding.
        pub fn $value<M>(mut self, value: impl gui::value::IntoValue<Option<String>, M>) -> Self {
            self.props.selection = self.props.selection.with_value(value);
            self
        }

        /// Selection shared with the caller.
        pub fn $model(mut self, model: impl Into<gui::Model<Option<String>>>) -> Self {
            self.props.selection = self.props.selection.with_model(model);
            self
        }

        /// Initial selection kept by the layout.
        pub fn $default(mut self, value: Option<String>) -> Self {
            self.props.selection = self.props.selection.with_default(value);
            self
        }

        /// Called when the layout requests a different selection.
        pub fn $change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
            self.props.selection = self.props.selection.on_change(gui::Callback::new(f));
            self
        }

        /// Stream status, as a value or a binding.
        pub fn status<M>(mut self, status: impl gui::value::IntoValue<crate::StreamStatus, M>) -> Self {
            self.props.chat.status = status.into_value();
            self
        }

        /// Disable editing and submitting.
        pub fn disabled<M>(mut self, disabled: impl gui::value::IntoValue<bool, M>) -> Self {
            self.props.chat.disabled = disabled.into_value();
            self
        }

        /// Show the built-in composer.
        pub fn composer<M>(mut self, composer: impl gui::value::IntoValue<bool, M>) -> Self {
            self.props.composer = composer.into_value();
            self
        }

        /// Called with an accepted prompt and its branch target.
        pub fn on_send(mut self, f: impl Fn(super::BranchSend) + 'static) -> Self {
            self.props.on_send = Some(gui::Callback::new(f));
            self
        }

        /// Called when the user stops the current stream.
        pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
            self.props.chat.on_stop = Some(gui::Callback::new(move |()| f()));
            self
        }

        /// Localized UI labels.
        pub fn labels(mut self, labels: super::BranchLabels) -> Self {
            self.props.labels = labels;
            self
        }

        /// Render a live node using application content.
        pub fn $render<E: gui::IntoElement>(
            mut self,
            f: impl Fn(gui::Computed<super::BranchNode>) -> E + 'static,
        ) -> Self {
            self.props.render = Some(std::rc::Rc::new(move |node| f(node).into_element()));
            self
        }
    };
}
pub(super) use branch_setters;

pub(super) fn graph(nodes: Value<Vec<BranchNode>>) -> Computed<Rc<Graph>> {
    Computed::new(move || Rc::new(Graph::new(crate::read(&nodes))))
}

pub(super) fn excerpt(node: &BranchNode) -> String {
    node.label.clone().unwrap_or_else(|| {
        node.text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(96)
            .collect()
    })
}

pub(super) fn column() -> gui::Div {
    div().display(Display::Flex).flex_direction(FlexDirection::Column)
}

pub(super) fn control(c: ChatcnHandle, name: &'static str, label: String, caption: impl Into<String>) -> gui::Div {
    div()
        .named(name)
        .role(gui::Role::Button)
        .aria_label(Some(label))
        .focusable()
        .cursor(Cursor::Pointer)
        .padding_x(8.0)
        .padding_y(4.0)
        .hit_slop(4.0)
        .radius(move || c.get().radius.sm)
        .with_interaction(move |d, i| {
            d.background(move || i.hovered().then(|| c.get().inset))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        })
        .child(text(caption.into()).text_size(12.0))
}

pub(super) fn body(node: Computed<BranchNode>, render: Option<&RenderNode>, labels: BranchLabels) -> Element {
    let c = use_chatcn();
    let content = if let Some(render) = render {
        render(node)
    } else {
        gui::component::dynamic_view(
            move || node.with(|node| node.role),
            move |role| {
                if *role == crate::Role::Assistant {
                    markdown(
                        MarkdownProps::default()
                            .text(move || node.with(|node| node.text.clone()))
                            .streaming(move || node.with(|node| node.status == BranchStatus::Writing)),
                    )
                } else {
                    text_bound(move || node.with(|node| node.text.clone())).into_element()
                }
            },
        )
        .into_element()
    };
    column()
        .gap(6.0)
        .child(content)
        .child(gui::component::show(
            move || node.with(|node| node.status != BranchStatus::Ready),
            move || {
                let labels = labels.clone();
                text_bound(move || {
                    node.with(|node| match node.status {
                        BranchStatus::Writing => labels.writing.clone(),
                        BranchStatus::Failed => match &node.error {
                            Some(error) => format!("{} · {error}", labels.failed),
                            None => labels.failed.clone(),
                        },
                        BranchStatus::Ready => String::new(),
                    })
                })
                .text_size(12.0)
                .text_color(move || {
                    if node.with(|node| node.status == BranchStatus::Failed) {
                        c.get().status.red.fg
                    } else {
                        c.get().fg_muted
                    }
                })
            },
        ))
        .into_element()
}

pub(super) fn branch_composer(
    props: &BranchProps,
    graph: Computed<Rc<Graph>>,
    target: impl Fn() -> Option<String> + Copy + 'static,
    field: TextField,
) -> Element {
    let chat = props.chat.clone();
    let on_send = props.on_send.clone();
    let label = props.labels.placeholder.clone();
    let visible = props.composer.clone();
    let sender = Sender::watching(
        &chat,
        move || graph.with(|graph| graph.rows.len()),
        move |text| {
            super::core::call(
                on_send.as_ref(),
                BranchSend {
                    text,
                    parent_id: gui::untrack(target),
                },
            );
        },
    );
    gui::component::show(
        move || crate::read(&visible),
        move || {
            composer(
                &chat,
                ComposerParts {
                    label: label.clone(),
                    placeholder: Value::Fixed(label.clone()),
                    variant: PromptInputVariant::Minimal,
                    field,
                },
                &sender,
            )
        },
    )
    .into_element()
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Edges {
    pub lines: Vec<Edge>,
    pub ink: Vec<(Edge, f32)>,
    pub across: bool,
}

pub(super) type Edge = ((f32, f32), (f32, f32), gui::Color);

impl gui::chunk::Picture for Edges {
    fn draw(&self, area: gui::Bounds, _scale: f32, _key: u64, out: &mut Vec<gui::scene::Item>) {
        for (((x, y), (end_x, end_y), color), t) in self
            .lines
            .iter()
            .copied()
            .map(|edge| (edge, 1.0))
            .chain(self.ink.iter().copied())
        {
            if t <= 0.0 {
                continue;
            }
            let (p1, p2) = if self.across {
                let middle = x.midpoint(end_x);
                ((middle, y), (middle, end_y))
            } else {
                let middle = y.midpoint(end_y);
                ((x, middle), (end_x, middle))
            };
            let lerp =
                |(x, y): (f32, f32), (other_x, other_y): (f32, f32)| (x + (other_x - x) * t, y + (other_y - y) * t);
            let a = lerp((x, y), p1);
            let b = lerp(p1, p2);
            let c = lerp(p2, (end_x, end_y));
            let d = lerp(a, b);
            let e = lerp(b, c);
            let end = lerp(d, e);
            let path = gui::Path::builder()
                .move_to(x, y)
                .cubic_to(a.0, a.1, d.0, d.1, end.0, end.1);
            out.push(gui::scene::Item::Path {
                origin: (area.x, area.y),
                path: path.build(),
                style: gui::PathStyle::stroke(gui::scene::Gradient::Solid(color), gui::Stroke::round(1.5)),
            });
        }
    }
}

pub(super) fn direction(event: &gui::KeyEvent) -> Option<gui::NamedKey> {
    match event.key {
        gui::Key::Named(
            key @ (gui::NamedKey::ArrowUp
            | gui::NamedKey::ArrowDown
            | gui::NamedKey::ArrowLeft
            | gui::NamedKey::ArrowRight
            | gui::NamedKey::Home
            | gui::NamedKey::End),
        ) => Some(key),
        _ => None,
    }
}
