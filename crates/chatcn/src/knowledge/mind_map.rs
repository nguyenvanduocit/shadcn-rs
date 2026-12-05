//! A mind map: topics branch left to right on soft curves, each parent centred on its children; choosing a topic
//! asks about its full path from the root.

use std::collections::HashSet;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, Icon, KeyEvent, NamedKey, Role, Signal, div, icon, text_bound};

use super::notebook_parts::{fl, narrow, row};
use crate::data::parts::{canvas, stroke};
use crate::theme::use_chatcn;

/// A topic and the topics under it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct MindMapNode {
    /// Unique id.
    pub id: String,
    /// Label.
    pub label: String,
    /// Sub-topics, in order.
    pub children: Vec<MindMapNode>,
}

impl MindMapNode {
    /// A topic.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children: Vec::new(),
        }
    }
    setters!(children: Vec<MindMapNode>);

    fn descendants(&self) -> usize {
        self.children
            .iter()
            .map(|c| c.descendants().saturating_add(1))
            .fold(0, usize::saturating_add)
    }
}

/// The map.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct MindMapProps {
    /// The root topic.
    pub root: MindMapNode,
}

impl MindMapProps {
    setters!(root: MindMapNode);
}

/// A shown topic and where it sits.
#[derive(Clone, Debug, PartialEq)]
pub struct MindMapPlaced {
    /// Its id.
    pub id: String,
    /// Its label.
    pub label: String,
    /// Its column: 0 for the root.
    pub depth: usize,
    /// Its row, in row heights from the top: a parent sits midway between its first and last shown child.
    pub row: f64,
    /// Its parent's id.
    pub parent: Option<String>,
    /// The labels from the root to it.
    pub path: Vec<String>,
    /// How many topics it holds, at every depth.
    pub holds: usize,
    /// Whether its children show.
    pub open: bool,
}

// `row` is a finite sum of halves of whole rows, never NaN, so equality is total.
impl Eq for MindMapPlaced {}

/// The shown topics of `root` in reading order, with `expanded` (ids) open, laid out as a left-to-right tree.
#[must_use]
pub fn mind_map_layout(root: &MindMapNode, expanded: &HashSet<String>) -> Vec<MindMapPlaced> {
    fn walk(
        node: &MindMapNode,
        depth: usize,
        parent: Option<&str>,
        path: &mut Vec<String>,
        expanded: &HashSet<String>,
        next: &mut f64,
        out: &mut Vec<MindMapPlaced>,
    ) -> f64 {
        path.push(node.label.clone());
        let open = !node.children.is_empty() && expanded.contains(&node.id);
        let at = out.len();
        out.push(MindMapPlaced {
            id: node.id.clone(),
            label: node.label.clone(),
            depth,
            row: 0.0,
            parent: parent.map(str::to_owned),
            path: path.clone(),
            holds: node.descendants(),
            open,
        });
        // Bounded by the tree: a map deeper than this shows its first levels.
        let row = if open && depth < 64 {
            let rows: Vec<f64> = node
                .children
                .iter()
                .map(|c| walk(c, depth.saturating_add(1), Some(&node.id), path, expanded, next, out))
                .collect();
            match (rows.first(), rows.last()) {
                (Some(a), Some(b)) => (a + b) / 2.0,
                _ => *next,
            }
        } else {
            let row = *next;
            *next += 1.0;
            row
        };
        if let Some(placed) = out.get_mut(at) {
            placed.row = row;
        }
        path.pop();
        row
    }
    let mut out = Vec::new();
    let mut next = 0.0;
    walk(root, 0, None, &mut Vec::new(), expanded, &mut next, &mut out);
    out
}

/// A mind map being built.
#[must_use]
pub struct MindMap {
    props: gui::value::Value<MindMapProps>,
    default_expanded: Option<Vec<String>>,
    on_ask: Option<Callback<Vec<String>>>,
}

/// Explore a topic and its sub-topics.
pub fn mind_map<M>(props: impl IntoValue<MindMapProps, M>) -> MindMap {
    MindMap {
        props: props.into_value(),
        default_expanded: None,
        on_ask: None,
    }
}

impl MindMap {
    /// The topics open at first; by default the root and its children.
    pub fn default_expanded(mut self, ids: Vec<String>) -> Self {
        self.default_expanded = Some(ids);
        self
    }
    /// Ask about a topic: called with the labels from the root to it.
    pub fn on_ask(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_ask = Some(Callback::new(f));
        self
    }
}

const COLUMN: f32 = 220.0;
const ROW: f32 = 44.0;
const NODE: f32 = 32.0;
const FAN: f32 = 190.0;

impl IntoElement for MindMap {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let c = use_chatcn();
            // The ids opened or closed by hand; none means the default, judged against the data as it is now.
            let chosen: Signal<Option<HashSet<String>>> =
                Signal::new(self.default_expanded.map(|ids| ids.into_iter().collect()));
            let expanded = Computed::new(move || {
                chosen.get().unwrap_or_else(|| {
                    data.with(|p| {
                        std::iter::once(p.root.id.clone())
                            .chain(p.root.children.iter().map(|c| c.id.clone()))
                            .collect()
                    })
                })
            });
            let placed = Computed::new(move || {
                let open = expanded.get();
                data.with(|p| mind_map_layout(&p.root, &open))
            });
            let on_ask = self.on_ask;
            let toggle = move |id: String| {
                let mut open = expanded.get_untracked();
                if !open.remove(&id) {
                    open.insert(id);
                }
                chosen.set(Some(open));
            };
            let ask = std::rc::Rc::new(move |path: Vec<String>| {
                if let Some(f) = &on_ask {
                    let _called = f.call(path);
                }
            });
            let rows = Computed::new(move || placed.with(|p| p.iter().filter(|n| !n.open).count()));
            let depth = Computed::new(move || placed.with(|p| p.iter().map(|n| n.depth).max().unwrap_or_default()));
            let curves = canvas(move || {
                let t = c.get();
                placed.with(|all| {
                    all.iter()
                        .filter_map(|n| {
                            let parent = all.iter().find(|p| Some(&p.id) == n.parent.as_ref())?;
                            let x0 = fl(parent.depth) * COLUMN + if parent.depth == 0 { FAN - 30.0 } else { FAN };
                            let y0 = narrow(parent.row) * ROW + ROW / 2.0;
                            let x1 = fl(n.depth) * COLUMN;
                            let y1 = narrow(n.row) * ROW + ROW / 2.0;
                            let mid = (x0 + x1) / 2.0;
                            let path = gui::Path::builder().move_to(x0, y0).cubic_to(mid, y0, mid, y1, x1, y1);
                            Some(stroke(path, t.border_strong, 1.0, None))
                        })
                        .collect()
                })
            })
            .position(Position::Absolute)
            .left(0.0)
            .top(0.0)
            .size(pct(100.0))
            .pass_through()
            .aria_hidden(true);
            div()
                .named("mind-map")
                .role(Role::Group)
                .aria_label(move || Some(data.with(|p| p.root.label.clone())))
                .position(Position::Relative)
                .width(move || fl(depth.get()) * COLUMN + FAN)
                .height(move || fl(rows.get().max(1)) * ROW)
                .child(curves)
                .child(each(
                    move || placed.get(),
                    |n| n.id.clone(),
                    move |node| {
                        let i = Interaction::new();
                        let root = move || node.with_item(|n| n.depth == 0);
                        let ask = ask.clone();
                        let chosen_ask = move || ask(node.with_item(|n| n.path.clone()));
                        let key_ask = chosen_ask.clone();
                        let toggle_here = move || toggle(node.key());
                        row(6.0)
                            .named("mind-map-node")
                            .position(Position::Absolute)
                            .left(move || node.with_item(|n| fl(n.depth) * COLUMN))
                            .top(move || node.with_item(|n| narrow(n.row) * ROW + (ROW - NODE) / 2.0))
                            .height(NODE)
                            .child(
                                div()
                                    .named("mind-map-topic")
                                    .interaction(i)
                                    .role(Role::Button)
                                    .focusable()
                                    .aria_label(move || Some(node.with_item(|n| n.label.clone())))
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .height(NODE)
                                    .padding_x(10.0)
                                    .max_width(move || if root() { FAN - 36.0 } else { FAN - 40.0 })
                                    .radius(move || c.get().radius.md)
                                    .border(1.0)
                                    .border_color(move || if root() { c.get().primary } else { c.get().border })
                                    .background(move || {
                                        let t = c.get();
                                        if root() {
                                            t.primary
                                        } else if i.hovered() {
                                            t.fill_hover
                                        } else {
                                            t.card
                                        }
                                    })
                                    .text_color(move || if root() { c.get().primary_fg } else { c.get().fg })
                                    .text_size(13.0)
                                    .font_weight(move || if root() { 600 } else { 500 })
                                    .cursor(Cursor::Pointer)
                                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                    .on_click(move |_| chosen_ask())
                                    .on_key_down(move |ev: &KeyEvent| {
                                        if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                                            key_ask();
                                            return true;
                                        }
                                        false
                                    })
                                    .child(
                                        text_bound(move || node.with_item(|n| n.label.clone()))
                                            .truncate(true)
                                            .aria_hidden(true),
                                    ),
                            )
                            .child(show(
                                move || node.with_item(|n| n.holds > 0 && n.depth > 0),
                                move || {
                                    let i = Interaction::new();
                                    div()
                                        .named("mind-map-toggle")
                                        .interaction(i)
                                        .role(Role::Button)
                                        .focusable()
                                        .aria_expanded(move || Some(node.with_item(|n| n.open)))
                                        .aria_label(move || {
                                            Some(node.with_item(|n| {
                                                format!(
                                                    "{} {}, {} {}",
                                                    if n.open { "Collapse" } else { "Expand" },
                                                    n.label,
                                                    n.holds,
                                                    if n.holds == 1 { "topic" } else { "topics" }
                                                )
                                            }))
                                        })
                                        .size(20.0)
                                        .hit_slop(12.0)
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .justify_content(Justify::Center)
                                        .radius(move || c.get().radius.sm)
                                        .background(move || i.hovered().then(|| c.get().fill_hover))
                                        .text_color(move || c.get().fg_muted)
                                        .cursor(Cursor::Pointer)
                                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                        .on_click(move |_| toggle_here())
                                        .on_key_down(move |ev: &KeyEvent| {
                                            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                                                toggle_here();
                                                return true;
                                            }
                                            false
                                        })
                                        .child(
                                            icon(Icon::ChevronLeft)
                                                .size(14.0)
                                                .aria_hidden(true)
                                                .rotate(move || if node.with_item(|n| n.open) { 0.0 } else { 180.0 }),
                                        )
                                },
                            ))
                    },
                ))
        })
        .into_element()
    }
}
