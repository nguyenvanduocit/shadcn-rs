//! Agent hierarchy: an orchestrator and its subagents as a live tree. Each node shows the agent's initials, name
//! and role, its state in a word beside its glyph, what it does now and how long it has run. Guide lines show
//! depth, and the reason for each handoff sits on the edge into the child, so each subagent says why it exists.
//!
//! It is an ARIA tree with roving focus: one node is in the tab order; Up and Down move, Right opens a node or
//! steps into it, Left closes it or steps out to the parent (mirrored right to left), Home and End jump, and Enter
//! or Space selects. The tree is drawn flat, one row per shown node with its level, so a deep tree is one list.

use std::collections::BTreeSet;
use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Callback, ComponentElement, Computed, Direction, FocusHandle, Icon, NamedKey, Role, Signal, div, icon, text_bound,
};

use crate::agents::format_span;
use crate::agents::parts::Latest;
use crate::agents::session_state_badge::{SessionState, state_glyph};
use crate::conversation::initials;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One agent in the tree, with the agents it handed work to.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct HierarchyNode {
    /// Its id, sent to `on_select`.
    pub id: String,
    /// Its name: "Coder".
    pub name: String,
    /// What it is for: "Writes the fix".
    pub role: Option<String>,
    /// Its state.
    pub state: SessionState,
    /// What it does now: "Editing routes/checkout.ts".
    pub activity: Option<String>,
    /// How long it has run.
    pub elapsed: Option<Duration>,
    /// Why its parent handed it work, shown on the edge into it.
    pub handoff: Option<String>,
    /// The agents it handed work to.
    pub children: Vec<HierarchyNode>,
}

impl HierarchyNode {
    /// Agent `id` named `name`, in `state`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, state: SessionState) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            role: None,
            state,
            activity: None,
            elapsed: None,
            handoff: None,
            children: Vec::new(),
        }
    }

    setters!(
        role: Option<String>,
        state: SessionState,
        activity: Option<String>,
        elapsed: Option<Duration>,
        handoff: Option<String>,
        children: Vec<HierarchyNode>,
    );

    /// Add `child`.
    #[must_use]
    pub fn child(mut self, child: Self) -> Self {
        self.children.push(child);
        self
    }

    /// Every node with children, depth first.
    fn parents(&self, out: &mut Vec<String>) {
        if !self.children.is_empty() {
            out.push(self.id.clone());
        }
        for c in &self.children {
            c.parents(out);
        }
    }
}

/// What an agent hierarchy shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentHierarchyProps {
    /// The orchestrator.
    pub root: HierarchyNode,
    /// The nodes open at first; `None` opens them all.
    pub default_expanded: Option<Vec<String>>,
    /// The selected node, when the caller keeps it: then Enter, Space or a click only tells `on_select`, and the
    /// selection shown is this one until the caller changes it.
    pub selected_id: Option<String>,
    /// Hears a selection.
    pub on_select: Option<Callback<String>>,
    /// Right to left: Right and Left swap.
    pub dir: Direction,
    /// The tree's name.
    pub label: String,
}

impl AgentHierarchyProps {
    /// A tree from `root`, every node open.
    #[must_use]
    pub fn new(root: HierarchyNode) -> Self {
        Self {
            root,
            default_expanded: None,
            selected_id: None,
            on_select: None,
            dir: Direction::Ltr,
            label: "Agents".to_owned(),
        }
    }

    setters!(
        root: HierarchyNode,
        default_expanded: Option<Vec<String>>,
        selected_id: Option<String>,
        dir: Direction,
        label: String,
    );

    /// Set [`on_select`](Self::on_select): `f(id)`.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }
}

/// One shown node: the node without its children, where it sits, and whether it is open.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Shown {
    node: HierarchyNode,
    depth: usize,
    parent: Option<String>,
    has_children: bool,
    open: bool,
}

/// The shown nodes in order: a closed node hides its subtree.
fn flatten(node: &HierarchyNode, depth: usize, parent: Option<&str>, open: &BTreeSet<String>, out: &mut Vec<Shown>) {
    let is_open = open.contains(&node.id);
    out.push(Shown {
        node: HierarchyNode {
            children: Vec::new(),
            ..node.clone()
        },
        depth,
        parent: parent.map(str::to_owned),
        has_children: !node.children.is_empty(),
        open: is_open,
    });
    if is_open {
        for c in &node.children {
            flatten(c, depth.saturating_add(1), Some(&node.id), open, out);
        }
    }
}

/// How far a level steps in.
const INDENT: f32 = 28.0;

/// An agent hierarchy showing `props` (a value, or a closure).
#[must_use]
pub fn agent_hierarchy<M>(props: impl IntoValue<AgentHierarchyProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let open: Signal<BTreeSet<String>> = Signal::new(gui::untrack(|| {
            data.with(|p| match &p.default_expanded {
                Some(ids) => ids.iter().cloned().collect(),
                None => {
                    let mut all = Vec::new();
                    p.root.parents(&mut all);
                    all.into_iter().collect()
                }
            })
        }));
        // A node that leaves the tree drops out of the open set: one that comes back under its id starts closed.
        gui::watch(
            move || {
                data.with(|p| {
                    let mut all = Vec::new();
                    p.root.parents(&mut all);
                    all
                })
            },
            move |now, _| {
                if open.with_untracked(|o| o.iter().any(|id| !now.contains(id))) {
                    open.update(|o| o.retain(|id| now.contains(id)));
                }
            },
        );
        // Kept here only while the caller keeps none: a caller's `selected_id` is the selection, always.
        let own: Signal<Option<String>> = Signal::new(None);
        let selected = Computed::new(move || data.with(|p| p.selected_id.clone()).or_else(|| own.get()));
        let shown = Computed::new(move || {
            let mut out = Vec::new();
            open.with(|o| data.with(|p| flatten(&p.root, 0, None, o, &mut out)));
            out
        });
        // The node in the tab order: the one focus was last moved to, else the selected one, else the root.
        let active: Signal<Option<String>> = Signal::new(None);
        let current = move || {
            let shown_ids = |id: &str| shown.with(|s| s.iter().any(|n| n.node.id == id));
            active
                .get()
                .filter(|id| shown_ids(id))
                .or_else(|| selected.get().filter(|id| shown_ids(id)))
                .or_else(|| shown.with(|s| s.first().map(|n| n.node.id.clone())))
        };
        let by_key = Signal::new(false);
        let select = move |id: String| {
            if latest.now(|p| p.selected_id.is_none()) {
                own.set(Some(id.clone()));
            }
            if let Some(f) = latest.now(|p| p.on_select.clone()) {
                let _ = f.call(id);
            }
        };
        let toggle = move |id: &str, to: bool| {
            open.update(|o| {
                if to {
                    o.insert(id.to_owned());
                } else {
                    o.remove(id);
                }
            });
        };
        let key = move |ev: &gui::KeyEvent| {
            let Some(id) = gui::untrack(current) else {
                return false;
            };
            let list = shown.get_untracked();
            let Some(at) = list.iter().position(|n| n.node.id == id) else {
                return false;
            };
            let Some(here) = list.get(at) else { return false };
            let rtl = data.with_untracked(|p| p.dir == Direction::Rtl);
            let (inward, outward) = if rtl {
                (NamedKey::ArrowLeft, NamedKey::ArrowRight)
            } else {
                (NamedKey::ArrowRight, NamedKey::ArrowLeft)
            };
            let go = |to: Option<&Shown>| {
                if let Some(n) = to {
                    by_key.set(true);
                    active.set(Some(n.node.id.clone()));
                }
            };
            if ev.is(NamedKey::ArrowDown) {
                go(list.get(at.saturating_add(1)));
            } else if ev.is(NamedKey::ArrowUp) {
                go(at.checked_sub(1).and_then(|i| list.get(i)));
            } else if ev.is(NamedKey::Home) {
                go(list.first());
            } else if ev.is(NamedKey::End) {
                go(list.last());
            } else if ev.is(inward) {
                if here.has_children && !here.open {
                    toggle(&id, true);
                } else if here.has_children {
                    go(list.get(at.saturating_add(1)));
                }
            } else if ev.is(outward) {
                if here.has_children && here.open {
                    toggle(&id, false);
                } else if let Some(p) = &here.parent {
                    go(list.iter().find(|n| n.node.id == *p));
                }
            } else if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                select(id);
            } else {
                return false;
            }
            true
        };
        div()
            .named("agent-hierarchy")
            .role(Role::Tree)
            .aria_label(move || Some(data.with(|p| p.label.clone())))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(2.0)
            .on_hover(move |h| {
                if h {
                    by_key.set(false);
                }
            })
            .on_key_down(key)
            .child(each(
                move || shown.get(),
                |n: &Shown| n.node.id.clone(),
                move |row| {
                    let id = move || row.key();
                    let is_current = move || current().as_deref() == Some(id().as_str());
                    let is_selected = move || selected.get().as_deref() == Some(id().as_str());
                    let handle = FocusHandle::new();
                    // A key moved focus here: focus follows it.
                    let _follow = gui::watch(is_current, move |on, _| {
                        if *on && by_key.get_untracked() {
                            handle.focus();
                        }
                    });
                    let depth = move || row.with_item(|n| n.depth);
                    let has_children = move || row.with_item(|n| n.has_children);
                    let is_open = move || row.with_item(|n| n.open);
                    let state = move || row.with_item(|n| n.node.state);
                    let i = Interaction::new();
                    let rtl = move || data.with(|p| p.dir == Direction::Rtl);
                    let pad = move || INDENT * f32::from(u16::try_from(depth()).unwrap_or(u16::MAX));
                    div()
                        .named("agent-hierarchy-node")
                        .role(Role::TreeItem)
                        .interaction(i)
                        .track_focus(handle)
                        .tab_stop(is_current)
                        .aria_level(move || depth().saturating_add(1))
                        .aria_expanded(move || has_children().then(is_open))
                        .aria_selected(move || Some(is_selected()))
                        .aria_label(move || {
                            Some(row.with_item(|n| format!("{}, {}", n.node.name, n.node.state.label())))
                        })
                        .aria_description(move || {
                            row.with_item(|n| {
                                [n.node.role.clone(), n.node.activity.clone(), n.node.handoff.clone()]
                                    .into_iter()
                                    .flatten()
                                    .collect::<Vec<_>>()
                                    .join(". ")
                            })
                        })
                        .position(Position::Relative)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .padding_y(8.0)
                        .padding_right(move || if rtl() { pad() } else { 10.0 })
                        .padding_left(move || if rtl() { 10.0 } else { pad() })
                        .radius(move || c.get().radius.lg)
                        .background(move || is_selected().then(|| c.get().fill))
                        .ring(move || i.focus_visible().then(|| gui::Ring::new(2.0, c.get().accent)))
                        .cursor(Cursor::Pointer)
                        .on_click(move |_| {
                            by_key.set(false);
                            active.set(Some(id()));
                            select(id());
                        })
                        .child(guides(c, depth, rtl))
                        .child(show(
                            move || row.with_item(|n| n.node.handoff.is_some()),
                            move || {
                                div()
                                    .named("agent-hierarchy-handoff")
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(6.0)
                                    .padding_left(INDENT)
                                    .icon_size(12.0)
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle)
                                    .child(icon(Icon::Forward))
                                    .child(text_bound(move || {
                                        row.with_item(|n| n.node.handoff.clone().unwrap_or_default())
                                    }))
                            },
                        ))
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Start)
                                .gap(8.0)
                                .child(
                                    div()
                                        .named("agent-hierarchy-disclosure")
                                        .aria_hidden(true)
                                        .size(20.0)
                                        .margin_top(2.0)
                                        .flex_shrink(0.0)
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .justify_content(Justify::Center)
                                        .icon_size(14.0)
                                        .text_color(move || c.get().fg_subtle)
                                        .opacity(move || if has_children() { 1.0 } else { 0.0 })
                                        .rotate(move || match (is_open(), rtl()) {
                                            (true, _) => 0.0,
                                            (false, false) => -90.0,
                                            (false, true) => 90.0,
                                        })
                                        .on_click(move |_| {
                                            if gui::untrack(has_children) {
                                                toggle(&id(), !gui::untrack(is_open));
                                            }
                                        })
                                        .child(icon(Icon::ChevronDown)),
                                )
                                .child(
                                    div()
                                        .named("agent-hierarchy-avatar")
                                        .aria_hidden(true)
                                        .size(24.0)
                                        .flex_shrink(0.0)
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .justify_content(Justify::Center)
                                        .radius(999.0)
                                        .border(1.0)
                                        .border_color(move || c.get().border)
                                        .background(move || c.get().fill)
                                        .text_size(10.0)
                                        .font_weight(600)
                                        .text_color(move || c.get().fg_muted)
                                        .child(text_bound(move || row.with_item(|n| initials(&n.node.name)))),
                                )
                                .child(
                                    div()
                                        .flex_grow(1.0)
                                        .min_width(0.0)
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .gap(2.0)
                                        .child(
                                            div()
                                                .display(Display::Flex)
                                                .align_items(Align::Baseline)
                                                .gap(8.0)
                                                .child(
                                                    text_bound(move || row.with_item(|n| n.node.name.clone()))
                                                        .named("agent-hierarchy-name")
                                                        .text_size(14.0)
                                                        .font_weight(600)
                                                        .text_color(move || c.get().fg),
                                                )
                                                .child(
                                                    text_bound(move || {
                                                        row.with_item(|n| n.node.role.clone().unwrap_or_default())
                                                    })
                                                    .text_size(12.0)
                                                    .truncate(true)
                                                    .text_color(move || c.get().fg_subtle),
                                                ),
                                        )
                                        .child(
                                            text_bound(move || {
                                                row.with_item(|n| n.node.activity.clone().unwrap_or_default())
                                            })
                                            .named("agent-hierarchy-activity")
                                            .text_size(13.0)
                                            .text_color(move || c.get().fg_muted),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_shrink(0.0)
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .align_items(Align::End)
                                        .gap(4.0)
                                        .child(
                                            div()
                                                .display(Display::Flex)
                                                .align_items(Align::Center)
                                                .gap(6.0)
                                                .child(state_glyph(c, "agent-hierarchy-glyph", state, 14.0))
                                                .child(
                                                    text_bound(move || state().label().to_owned())
                                                        .named("agent-hierarchy-state")
                                                        .text_size(12.0)
                                                        .font_weight(600)
                                                        .text_color(move || {
                                                            if state() == SessionState::Error {
                                                                state().tint(c)
                                                            } else {
                                                                c.get().fg
                                                            }
                                                        }),
                                                ),
                                        )
                                        .child(
                                            text_bound(move || {
                                                row.with_item(|n| n.node.elapsed.map(format_span).unwrap_or_default())
                                            })
                                            .named("agent-hierarchy-elapsed")
                                            .text_size(12.0)
                                            .tabular_nums(true)
                                            .text_color(move || c.get().fg_subtle),
                                        ),
                                ),
                        )
                },
            ))
    })
}

/// The guide lines of the levels above a row, one per level, through its full height.
fn guides(
    c: ChatcnHandle,
    depth: impl Fn() -> usize + Copy + 'static,
    rtl: impl Fn() -> bool + Copy + 'static,
) -> gui::Div {
    div()
        .aria_hidden(true)
        .position(Position::Absolute)
        .top(0.0)
        .bottom(0.0)
        .left(0.0)
        .right(0.0)
        .child(each(
            move || (0..depth()).collect::<Vec<_>>(),
            |l: &usize| *l,
            move |row| {
                let at = move || INDENT * f32::from(u16::try_from(row.key()).unwrap_or(0)) + 9.5;
                div()
                    .named("agent-hierarchy-guide")
                    .position(Position::Absolute)
                    .top(0.0)
                    .bottom(0.0)
                    .width(1.0)
                    .left(move || if rtl() { Length::Auto } else { Length::Px(at()) })
                    .right(move || if rtl() { Length::Px(at()) } else { Length::Auto })
                    .background(move || c.get().border)
            },
        ))
}
