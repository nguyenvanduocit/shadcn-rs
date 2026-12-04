//! Git graph: commit history with its graph. One lane per branch in a steady colour from the chart palette,
//! first parents straight and merges curving in, the checked-out commit ringed, agent commits drawn as squares
//! with an Agent label. A commit opens in place to its message and files.
//!
//! The list is a listbox: arrows (or J and K) move, Home and End jump, Enter, Space and the side arrows open and
//! close a commit. Each row reads its subject, author (agent or person), time, short sha and refs; the graph is
//! decorative. "Agent only" quiets everything but agent commits. Shas listed in `fresh` fade up into place.
//!
//! The lanes ([`graph_rows`]) follow the usual rule for a topological log: a commit takes the lane that expects
//! it (the leftmost if several do; the others end there), its first parent continues that lane, and each further
//! parent joins the lane already expecting it or opens the first free one.

use std::collections::BTreeSet;
use std::rc::Rc;

use gui::component::{Row, dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Figure, FocusHandle, Icon, Model, NamedKey, Role, Signal, div, figures,
    icon, text, text_bound,
};
use shadcn::theme::ColorRole;

use crate::code::parts::{bar, card, counts, is_letter, outline, path_text, pressed, short_sha, status_letter};
use crate::code::{ChangedFile, FileStatus};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One commit of the log.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct GitCommit {
    /// Its sha.
    pub sha: String,
    /// Its parents' shas, the first parent first.
    pub parents: Vec<String>,
    /// Its subject line.
    pub subject: String,
    /// The rest of its message.
    pub body: Option<String>,
    /// Who wrote it.
    pub author: String,
    /// An agent wrote it.
    pub agent: bool,
    /// When, as shown (`2 h ago`).
    pub date: String,
    /// When, in full, for a reader.
    pub date_title: Option<String>,
    /// Branches and tags on it (`HEAD -> main`, `origin/main`, `v1.4.0`).
    pub refs: Vec<String>,
    /// The files it changed.
    pub files: Vec<ChangedFile>,
}

impl GitCommit {
    setters!(
        sha: String,
        parents: Vec<String>,
        subject: String,
        body: Option<String>,
        author: String,
        agent: bool,
        date: String,
        date_title: Option<String>,
        refs: Vec<String>,
        files: Vec<ChangedFile>,
    );

    /// Commit `sha` with `parents`.
    #[must_use]
    pub fn new(sha: impl Into<String>, parents: Vec<String>, subject: impl Into<String>) -> Self {
        Self {
            sha: sha.into(),
            parents,
            subject: subject.into(),
            ..Self::default()
        }
    }

    /// Whether it is checked out (a ref starts with `HEAD`).
    #[must_use]
    pub fn is_head(&self) -> bool {
        self.refs.iter().any(|r| r.starts_with("HEAD"))
    }

    /// The row as a reader hears it.
    #[must_use]
    pub fn heard(&self) -> String {
        let who = if self.agent {
            format!("{}, agent", self.author)
        } else {
            self.author.clone()
        };
        let mut s = format!(
            "{}, {who}, {}, {}",
            self.subject,
            self.date_title.as_deref().unwrap_or(&self.date),
            short_sha(&self.sha)
        );
        if !self.refs.is_empty() {
            s.push_str(&format!(", {}", self.refs.join(", ")));
        }
        s
    }
}

/// How a lane meets a row's node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LaneEdge {
    /// From the lane at the top edge to the node.
    In(usize),
    /// From the node to the lane at the bottom edge.
    Out(usize),
    /// Straight through the row.
    Through(usize),
}

/// One row of the graph: its commit, the lane its node sits in, the edges it draws and how many lanes it spans.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct GraphRow {
    /// The commit.
    pub commit: GitCommit,
    /// The node's lane.
    pub lane: usize,
    /// The edges.
    pub edges: Vec<LaneEdge>,
    /// Lanes open below the row (for the lines under an opened commit).
    pub below: Vec<usize>,
    /// Lanes the row spans.
    pub width: usize,
}

/// The graph of `commits` (newest first, in topological order).
#[must_use]
pub fn graph_rows(commits: &[GitCommit]) -> Vec<GraphRow> {
    let mut lanes: Vec<Option<String>> = Vec::new();
    let mut out = Vec::with_capacity(commits.len());
    for c in commits {
        let expecting: Vec<usize> = lanes
            .iter()
            .enumerate()
            .filter(|(_, l)| l.as_deref() == Some(c.sha.as_str()))
            .map(|(i, _)| i)
            .collect();
        let lane = match expecting.first() {
            Some(i) => *i,
            None => match lanes.iter().position(Option::is_none) {
                Some(free) => free,
                None => {
                    lanes.push(None);
                    lanes.len().saturating_sub(1)
                }
            },
        };
        let mut edges: Vec<LaneEdge> = Vec::new();
        for (i, l) in lanes.iter().enumerate() {
            if l.is_some() && !expecting.contains(&i) {
                edges.push(LaneEdge::Through(i));
            }
        }
        edges.extend(expecting.iter().map(|i| LaneEdge::In(*i)));
        for i in &expecting {
            if let Some(slot) = lanes.get_mut(*i) {
                *slot = None;
            }
        }
        for (k, p) in c.parents.iter().enumerate() {
            let target = if k == 0 {
                lane
            } else if let Some(i) = lanes.iter().position(|l| l.as_deref() == Some(p.as_str())) {
                i
            } else {
                match lanes.iter().enumerate().position(|(i, l)| l.is_none() && i != lane) {
                    Some(free) => free,
                    None => {
                        lanes.push(None);
                        lanes.len().saturating_sub(1)
                    }
                }
            };
            // A first parent already expected in another lane is still carried down this one: both meet at it.
            if let Some(slot) = lanes.get_mut(target) {
                *slot = Some(p.clone());
            }
            edges.push(LaneEdge::Out(target));
        }
        while lanes.last().is_some_and(Option::is_none) {
            lanes.pop();
        }
        let below: Vec<usize> = lanes
            .iter()
            .enumerate()
            .filter(|(_, l)| l.is_some())
            .map(|(i, _)| i)
            .collect();
        let width = edges
            .iter()
            .map(|e| match e {
                LaneEdge::In(i) | LaneEdge::Out(i) | LaneEdge::Through(i) => *i,
            })
            .chain([lane])
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        out.push(GraphRow {
            commit: c.clone(),
            lane,
            edges,
            below,
            width,
        });
    }
    let span = out.iter().map(|r| r.width).max().unwrap_or(1);
    for r in &mut out {
        r.width = span;
    }
    out
}

/// A card, or plain inside your surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum GitGraphVariant {
    /// Its own card.
    #[default]
    Card,
    /// No border or fill.
    Plain,
}

/// What a git graph shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GitGraphProps {
    /// The log, newest first in topological order.
    pub commits: Vec<GitCommit>,
    /// The header's title; none hides the header.
    pub title: Option<String>,
    /// Not loaded: a skeleton.
    pub loading: bool,
    /// Why the log could not load and how to fix it.
    pub error: Option<String>,
    /// Words for an empty log.
    pub empty: String,
    /// Shas that just arrived: they fade up into place.
    pub fresh: Vec<String>,
    /// A height cap: the list scrolls past it.
    pub height: Option<f32>,
    /// Card or plain.
    pub variant: GitGraphVariant,
}

impl Default for GitGraphProps {
    fn default() -> Self {
        Self {
            commits: Vec::new(),
            title: Some("History".to_owned()),
            loading: false,
            error: None,
            empty: "No commits yet".to_owned(),
            fresh: Vec::new(),
            height: None,
            variant: GitGraphVariant::Card,
        }
    }
}

impl GitGraphProps {
    setters!(
        commits: Vec<GitCommit>,
        title: Option<String>,
        loading: bool,
        error: Option<String>,
        empty: String,
        fresh: Vec<String>,
        height: Option<f32>,
        variant: GitGraphVariant,
    );

    /// A graph of `commits`.
    #[must_use]
    pub fn new(commits: Vec<GitCommit>) -> Self {
        Self {
            commits,
            ..Self::default()
        }
    }
}

/// A git graph being built.
#[must_use]
pub struct GitGraph {
    props: Value<GitGraphProps>,
    value: Bind<String>,
    expanded: Bind<Vec<String>>,
    agent_only: Bind<bool>,
    on_retry: Option<Callback<()>>,
    actions: Option<Rc<dyn Fn() -> Element>>,
}

/// A git graph of `props` (a value, or a closure that reads the log as it grows).
pub fn git_graph<M>(props: impl IntoValue<GitGraphProps, M>) -> GitGraph {
    GitGraph {
        props: props.into_value(),
        value: Bind::default(),
        expanded: Bind::default(),
        agent_only: Bind::default(),
        on_retry: None,
        actions: None,
    }
}

impl GitGraph {
    /// The selected sha is the caller's, both ways.
    pub fn value(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The sha selected at first.
    pub fn default_value(mut self, sha: impl Into<String>) -> Self {
        self.value = self.value.with_default(sha.into());
        self
    }

    /// Hears the selection change.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// The opened commits are the caller's, both ways.
    pub fn expanded(mut self, model: impl Into<Model<Vec<String>>>) -> Self {
        self.expanded = self.expanded.with_model(model);
        self
    }

    /// The commits open at first.
    pub fn default_expanded(mut self, shas: Vec<String>) -> Self {
        self.expanded = self.expanded.with_default(shas);
        self
    }

    /// Hears commits open and close.
    pub fn on_expanded_change(mut self, f: impl Into<Callback<Vec<String>>>) -> Self {
        self.expanded = self.expanded.on_change(f);
        self
    }

    /// Agent only is the caller's, both ways.
    pub fn agent_only(mut self, model: impl Into<Model<bool>>) -> Self {
        self.agent_only = self.agent_only.with_model(model);
        self
    }

    /// Agent only at first.
    pub fn default_agent_only(mut self, on: bool) -> Self {
        self.agent_only = self.agent_only.with_default(on);
        self
    }

    /// Hears Agent only change.
    pub fn on_agent_only_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.agent_only = self.agent_only.on_change(f);
        self
    }

    /// Shows Try again beside an error.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Extra controls in the header.
    pub fn actions<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || f().into_element()));
        self
    }
}

const ROW: f32 = 36.0;
const LANE: f32 = 14.0;

fn lane_x(i: usize) -> f32 {
    10.0 + f32::from(u16::try_from(i).unwrap_or(u16::MAX)) * LANE
}

fn lane_ink(c: ChatcnHandle, i: usize) -> gui::Color {
    let roles = [
        ColorRole::Chart1,
        ColorRole::Chart2,
        ColorRole::Chart3,
        ColorRole::Chart4,
        ColorRole::Chart5,
    ];
    c.shadcn().color(
        roles
            .get(i.checked_rem(roles.len()).unwrap_or(0))
            .copied()
            .unwrap_or(ColorRole::Chart1),
    )
}

/// The figures of a row: its edges, then its node (a circle for a person, a square for an agent, ringed when
/// checked out).
fn row_figures(c: ChatcnHandle, g: &GraphRow, quiet: bool) -> Vec<Figure> {
    let mid = ROW / 2.0;
    let fade = |col: gui::Color| if quiet { col.opacity(0.35) } else { col };
    let mut out = Vec::new();
    for e in &g.edges {
        let (from, to, lane) = match e {
            LaneEdge::Through(i) => ((lane_x(*i), 0.0), (lane_x(*i), ROW), *i),
            LaneEdge::In(i) => ((lane_x(*i), 0.0), (lane_x(g.lane), mid), *i),
            LaneEdge::Out(i) => ((lane_x(g.lane), mid), (lane_x(*i), ROW), *i),
        };
        let path = if (from.0 - to.0).abs() < 0.1 {
            gui::Path::builder().move_to(from.0, from.1).line_to(to.0, to.1)
        } else {
            let half = (to.1 + from.1) / 2.0;
            gui::Path::builder()
                .move_to(from.0, from.1)
                .cubic_to(from.0, half, to.0, half, to.0, to.1)
        };
        out.push(path.stroke(fade(lane_ink(c, lane)), 1.5));
    }
    let x = lane_x(g.lane);
    let ink = fade(lane_ink(c, g.lane));
    let card_fill = c.get().card;
    if g.commit.agent {
        out.push(gui::Path::rect(x - 4.5, mid - 4.5, 9.0, 9.0).fill(ink));
    } else {
        out.push(gui::Path::circle(x, mid, 4.5).fill(card_fill));
        out.push(gui::Path::circle(x, mid, 4.5).stroke(ink, 2.0));
    }
    if g.commit.is_head() {
        out.push(gui::Path::circle(x, mid, 8.0).stroke(ink, 1.5));
    }
    out
}

/// The graph's state behind its rows. `Copy`.
#[derive(Clone, Copy)]
struct Graph {
    c: ChatcnHandle,
    data: Computed<GitGraphProps>,
    value: once::UseModel<String>,
    expanded: once::UseModel<Vec<String>>,
    agent_only: once::UseModel<bool>,
    /// A row to focus: it focuses itself.
    want: Signal<Option<String>>,
}

impl Graph {
    fn selected(self) -> Option<String> {
        let v = self.value.get();
        self.data.with(|p| {
            p.commits
                .iter()
                .find(|c| Some(&c.sha) == v.as_ref())
                .or_else(|| p.commits.first())
                .map(|c| c.sha.clone())
        })
    }

    fn is_open(self, sha: &str) -> bool {
        self.expanded.with(|e| e.iter().any(|s| s == sha)).unwrap_or(false)
    }

    fn set_open(self, sha: &str, on: bool) {
        let mut now = self.expanded.get_untracked().unwrap_or_default();
        let has = now.iter().any(|s| s == sha);
        if on && !has {
            now.push(sha.to_owned());
        } else if !on && has {
            now.retain(|s| s != sha);
        } else {
            return;
        }
        self.expanded.set(now);
    }

    fn step(self, from: &str, key: NamedKey) {
        let shas: Vec<String> = self
            .data
            .with_untracked(|p| p.commits.iter().map(|c| c.sha.clone()).collect());
        let Some(at) = shas.iter().position(|s| s == from) else {
            return;
        };
        let to = match key {
            NamedKey::ArrowDown => at.saturating_add(1).min(shas.len().saturating_sub(1)),
            NamedKey::ArrowUp => at.saturating_sub(1),
            NamedKey::Home => 0,
            _ => shas.len().saturating_sub(1),
        };
        if let Some(next) = shas.get(to) {
            self.value.set(next.clone());
            self.want.set(Some(next.clone()));
        }
    }
}

impl IntoElement for GitGraph {
    fn into_element(self) -> Element {
        let Self {
            props,
            value,
            expanded,
            agent_only,
            on_retry,
            actions,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let g = Graph {
                c,
                data,
                value: once::use_model(value),
                expanded: once::use_model(expanded),
                agent_only: once::use_model(agent_only),
                want: Signal::new(None),
            };
            // Opened shas that left the log are forgotten.
            let _prune = gui::watch(
                move || data.with(|p| p.commits.iter().map(|c| c.sha.clone()).collect::<BTreeSet<_>>()),
                move |shas, _| {
                    let now = g.expanded.get_untracked().unwrap_or_default();
                    if now.iter().any(|s| !shas.contains(s)) {
                        g.expanded.set(now.into_iter().filter(|s| shas.contains(s)).collect());
                    }
                },
            );
            let plain = move || data.with(|p| p.variant) == GitGraphVariant::Plain;
            let actions = actions.clone();
            card(c, "git-graph")
                .border(move || if plain() { 0.0 } else { 1.0 })
                .background(move || (!plain()).then(|| c.get().card))
                .child(show(
                    move || data.with(|p| p.title.is_some()),
                    move || {
                        let actions = actions.clone();
                        let on = move || g.agent_only.get().unwrap_or(false);
                        div()
                            .named("git-graph-header")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .padding_x(14.0)
                            .height(44.0)
                            .border_bottom(1.0)
                            .border_color(move || c.get().border)
                            .child(
                                icon(Icon::GitBranch)
                                    .size(14.0)
                                    .aria_hidden(true)
                                    .text_color(move || c.get().fg_subtle),
                            )
                            .child(
                                text_bound(move || data.with(|p| p.title.clone().unwrap_or_default()))
                                    .role(Role::Heading)
                                    .text_size(13.0)
                                    .font_weight(600)
                                    .flex_grow(1.0),
                            )
                            .children(actions.as_ref().map(|f| f()))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
                                    .named("git-graph-agent-only")
                                    .into_div()
                                    .aria_label("Agent only")
                                    .aria_pressed(move || pressed(on()))
                                    .background(move || on().then(|| c.get().fill_active))
                                    .on_click(move |_| g.agent_only.set(!g.agent_only.get_untracked().unwrap_or(false)))
                                    .child(icon(Icon::Bot).size(13.0))
                                    .child(text("Agent only")),
                            )
                    },
                ))
                .child(
                    show(
                        move || data.with(|p| p.loading),
                        move || {
                            div()
                                .named("git-graph-skeleton")
                                .aria_label("Loading history")
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(14.0)
                                .padding(16.0)
                                .children((0..5).map(move |k| bar(c, if k % 2 == 0 { 260.0 } else { 200.0 })))
                        },
                    )
                    .or_else(move || {
                        let retry = on_retry.clone();
                        show(
                            move || data.with(|p| p.error.is_some()),
                            move || {
                                let retry = retry.clone();
                                div()
                                    .named("git-graph-error")
                                    .role(Role::Alert)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .padding(16.0)
                                    .text_size(13.0)
                                    .child(
                                        icon(Icon::CircleAlert)
                                            .size(14.0)
                                            .text_color(move || c.get().status.red.fg),
                                    )
                                    .child(
                                        text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                                            .flex_grow(1.0),
                                    )
                                    .child(show(
                                        {
                                            let has = retry.is_some();
                                            move || has
                                        },
                                        move || {
                                            let retry = retry.clone();
                                            outline("git-graph-retry")
                                                .aria_label("Try again")
                                                .child(text("Try again"))
                                                .on_click(move |_| {
                                                    if let Some(f) = &retry {
                                                        let _ = f.call(());
                                                    }
                                                })
                                        },
                                    ))
                            },
                        )
                        .or_else(move || {
                            show(
                                move || data.with(|p| p.commits.is_empty()),
                                move || {
                                    text_bound(move || data.with(|p| p.empty.clone()))
                                        .named("git-graph-empty")
                                        .padding(24.0)
                                        .text_size(13.0)
                                        .text_color(move || c.get().fg_muted)
                                },
                            )
                            .or_else(move || {
                                div()
                                    .named("git-graph-list")
                                    .role(Role::ListBox)
                                    .aria_label(move || {
                                        Some(data.with(|p| p.title.clone().unwrap_or_else(|| "History".to_owned())))
                                    })
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .max_height(move || data.with(|p| p.height).map_or(Length::Auto, Length::Px))
                                    .overflow_y(Overflow::Scroll)
                                    .padding_y(4.0)
                                    .child(each(
                                        move || data.with(|p| graph_rows(&p.commits)),
                                        |r: &GraphRow| r.commit.sha.clone(),
                                        move |row| once::component(move || commit_row(g, row)).into_element(),
                                    ))
                            })
                        })
                    }),
                )
        })
        .into_element()
    }
}

fn commit_row(g: Graph, row: Row<GraphRow, String>) -> Div {
    let c = g.c;
    let key = Signal::new(row.key());
    let is_selected = move || key.with_untracked(|k| g.selected().as_deref() == Some(k.as_str()));
    let open = move || key.with_untracked(|k| g.is_open(k));
    let quiet = move || g.agent_only.get().unwrap_or(false) && !row.with_item(|r| r.commit.agent);
    let focus = FocusHandle::new();
    let wanted = move || key.with_untracked(|k| g.want.with(|w| w.as_deref() == Some(k.as_str())));
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            g.want.set(None);
        }
    });
    // Whether this row fades up: read once, when it mounts, since the fade only plays then.
    let fresh = gui::untrack(|| key.with(|k| g.data.with(|p| p.fresh.iter().any(|f| f == k))));
    let i = Interaction::new();
    let toggle = move || key.with_untracked(|k| g.set_open(k, !g.is_open(k)));
    let base = div()
        .named("git-commit")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column);
    let base = if fresh {
        let rise = if motion::reduced() {
            motion::fade_in(0.22)
        } else {
            gui::Animation::new(
                vec![gui::motion::Keyframe::new(
                    0.0,
                    gui::motion::Pose::default()
                        .opacity(Some(0.0))
                        .translate_y(Some(gui::Calc::px(6.0))),
                )],
                0.22,
                motion::EASE_OUT,
            )
        };
        base.animation(rise)
    } else {
        base
    };
    base.child(
        div()
            .named("git-commit-row")
            .role(Role::ListBoxOption)
            .interaction(i)
            .track_focus(focus)
            .focusable()
            .tab_stop(is_selected)
            .aria_selected(move || Some(is_selected()))
            .aria_expanded(move || Some(open()))
            .aria_label(move || Some(row.with_item(|r| r.commit.heard())))
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(8.0)
            .height(ROW)
            .padding_right(12.0)
            .cursor(Cursor::Pointer)
            .opacity(move || if quiet() { 0.45 } else { 1.0 })
            .background(move || {
                if is_selected() {
                    Some(c.get().fill_active)
                } else {
                    i.hovered().then(|| c.get().fill)
                }
            })
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| {
                g.value.set(key.get_untracked());
                toggle();
            })
            .on_key_down(move |ev| {
                let k = key.get_untracked();
                if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                    toggle();
                    return true;
                }
                if ev.is(NamedKey::ArrowRight) {
                    g.set_open(&k, true);
                    return true;
                }
                if ev.is(NamedKey::ArrowLeft) {
                    g.set_open(&k, false);
                    return true;
                }
                let step = if ev.is(NamedKey::ArrowDown) || is_letter(ev, "j") {
                    NamedKey::ArrowDown
                } else if ev.is(NamedKey::ArrowUp) || is_letter(ev, "k") {
                    NamedKey::ArrowUp
                } else if ev.is(NamedKey::Home) {
                    NamedKey::Home
                } else if ev.is(NamedKey::End) {
                    NamedKey::End
                } else {
                    return false;
                };
                g.step(&k, step);
                true
            })
            .child(dynamic_view(
                move || {
                    let r = row.with_item(Clone::clone);
                    let q = quiet();
                    let inks: Vec<[u8; 4]> = (0..r.width).map(|l| lane_ink(c, l).to_rgba8()).collect();
                    (
                        r.lane,
                        r.edges,
                        r.width,
                        r.commit.agent,
                        r.commit.is_head(),
                        q,
                        inks,
                        c.get().card.to_rgba8(),
                    )
                },
                move |_| {
                    let r = gui::untrack(|| row.with_item(Clone::clone));
                    let q = gui::untrack(quiet);
                    let w = lane_x(r.width.saturating_sub(1)) + 10.0;
                    figures(gui::untrack(|| row_figures(c, &r, q)))
                        .named("git-commit-graph")
                        .aria_hidden(true)
                        .width(w)
                        .height(ROW)
                        .flex_shrink(0.0)
                },
            ))
            .child(
                text_bound(move || row.with_item(|r| r.commit.subject.clone()))
                    .named("git-commit-subject")
                    .aria_hidden(true)
                    .text_size(13.0)
                    .font_weight(move || {
                        if row.with_item(|r| r.commit.is_head()) {
                            600
                        } else {
                            400
                        }
                    })
                    .truncate(true)
                    .nowrap(true)
                    .min_width(0.0)
                    .flex_grow(1.0),
            )
            .child(show(
                move || row.with_item(|r| !r.commit.refs.is_empty()),
                move || {
                    text_bound(move || row.with_item(|r| r.commit.refs.join(", ")))
                        .named("git-commit-refs")
                        .aria_hidden(true)
                        .text_size(11.0)
                        .font_family(move || c.mono())
                        .padding_x(6.0)
                        .radius(999.0)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .text_color(move || c.get().fg_muted)
                        .nowrap(true)
                        .flex_shrink(0.0)
                },
            ))
            .child(show(
                move || row.with_item(|r| r.commit.agent),
                move || {
                    div()
                        .named("git-commit-agent")
                        .aria_hidden(true)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(3.0)
                        .text_size(11.0)
                        .text_color(move || c.get().status.purple.fg)
                        .child(icon(Icon::Bot).size(12.0))
                        .child(text("Agent"))
                },
            ))
            .child(
                text_bound(move || row.with_item(|r| r.commit.author.clone()))
                    .aria_hidden(true)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .nowrap(true)
                    .flex_shrink(0.0),
            )
            .child(
                text_bound(move || row.with_item(|r| r.commit.date.clone()))
                    .aria_hidden(true)
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_subtle)
                    .nowrap(true)
                    .flex_shrink(0.0),
            )
            .child(
                text_bound(move || row.with_item(|r| short_sha(&r.commit.sha)))
                    .aria_hidden(true)
                    .text_size(12.0)
                    .font_family(move || c.mono())
                    .text_color(move || c.get().fg_subtle)
                    .flex_shrink(0.0),
            ),
    )
    .child(show(open, move || {
        // The lanes still open below carry on beside the message.
        let w = move || row.with_item(|r| lane_x(r.width.saturating_sub(1)) + 10.0);
        div()
            .named("git-commit-detail")
            .display(Display::Flex)
            .child(
                div()
                    .aria_hidden(true)
                    .position(Position::Relative)
                    .width(w)
                    .flex_shrink(0.0)
                    .child(each(
                        move || row.with_item(|r| r.below.clone()),
                        |l: &usize| *l,
                        move |lr: Row<usize, usize>| {
                            div()
                                .position(Position::Absolute)
                                .top(0.0)
                                .bottom(0.0)
                                .left(lane_x(lr.key()) - 0.75)
                                .width(1.5)
                                .background(move || lane_ink(c, lr.key()))
                        },
                    )),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(6.0)
                    .padding_y(8.0)
                    .padding_right(12.0)
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .child(show(
                        move || row.with_item(|r| r.commit.body.is_some()),
                        move || {
                            text_bound(move || row.with_item(|r| r.commit.body.clone().unwrap_or_default()))
                                .named("git-commit-body")
                                .text_size(12.0)
                                .line_height(18.0)
                                .text_color(move || c.get().fg_muted)
                        },
                    ))
                    .child(
                        div()
                            .role(Role::List)
                            .aria_label("Files")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .child(each(
                                move || row.with_item(|r| r.commit.files.clone()),
                                |f: &ChangedFile| f.path.clone(),
                                move |fr: Row<ChangedFile, String>| {
                                    div()
                                        .named("git-commit-file")
                                        .role(Role::ListItem)
                                        .aria_label(move || {
                                            Some(fr.with_item(|f| {
                                                format!(
                                                    "{}, {}, {} added, {} removed",
                                                    f.path,
                                                    f.status.word(),
                                                    f.additions,
                                                    f.deletions
                                                )
                                            }))
                                        })
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .gap(8.0)
                                        .height(22.0)
                                        .text_size(12.0)
                                        .child(status_letter(c, move || fr.with_item(|f| f.status)).aria_hidden(true))
                                        .child(
                                            path_text(
                                                c,
                                                move || fr.with_item(|f| f.path.clone()),
                                                move || fr.with_item(|f| f.status == FileStatus::Deleted),
                                            )
                                            .aria_hidden(true)
                                            .flex_grow(1.0),
                                        )
                                        .child(
                                            counts(c, move || fr.with_item(|f| (f.additions, f.deletions)))
                                                .aria_hidden(true),
                                        )
                                },
                            )),
                    ),
            )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(sha: &str, parents: &[&str]) -> GitCommit {
        GitCommit::new(sha, parents.iter().map(|p| (*p).to_owned()).collect(), sha)
    }

    #[test]
    fn a_branch_keeps_its_lane_and_a_merge_curves_in() {
        // m merges f into main; f1 sits on a side lane; a is the base.
        let rows = graph_rows(&[c("m", &["b", "f1"]), c("b", &["a"]), c("f1", &["a"]), c("a", &[])]);
        let lanes: Vec<usize> = rows.iter().map(|r| r.lane).collect();
        assert_eq!(lanes, vec![0, 0, 1, 0]);
        assert!(
            rows.first().is_some_and(|r| r.edges.contains(&LaneEdge::Out(1))),
            "the merge opens lane 1"
        );
        assert!(rows.get(1).is_some_and(|r| r.edges.contains(&LaneEdge::Through(1))));
        assert!(
            rows.get(3)
                .is_some_and(|r| r.edges.contains(&LaneEdge::In(1)) && r.edges.contains(&LaneEdge::In(0))),
            "both lanes meet at the base"
        );
        assert!(rows.iter().all(|r| r.width == 2));
    }
}
