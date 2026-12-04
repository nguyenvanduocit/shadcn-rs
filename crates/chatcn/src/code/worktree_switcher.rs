//! Worktree switcher: the worktree and branch the agent works in, with its uncommitted files and its drift from the
//! base branch. The trigger opens a list that filters as you type; the highlighted worktree previews what Apply to
//! main would bring: the commits and lines it merges, a dot per commit ahead and behind, and the files that would
//! conflict, which must be resolved before Apply is offered. The result of an apply shows in place.
//!
//! The filter is a combobox driving a listbox through its active descendant, so focus stays in the field while the
//! arrows move the highlight and the preview; Enter switches, Tab reaches Apply to main and New worktree, Escape
//! closes. Uncommitted changes and drift are words (2 uncommitted, 4 ahead, 1 behind), never only dots or colour.
//! The list opens from the trigger over 180 ms; the highlight moves instantly.

use gui::Keyed;
use gui::access::NodeRef;
use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Icon, Model, NamedKey, Role, Signal, TextField, div, icon, text,
    text_bound, text_input,
};
use shadcn::ShimmerExt;

use crate::code::PrStats;
use crate::code::glyphs;
use crate::code::parts::{bar, counts, ghost, once_per, short_sha, solid};
use crate::motion;
use crate::primitives::popover::popover;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The agent working in a worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct WorktreeAgent {
    /// Its name or model.
    pub name: String,
    /// Working now.
    pub running: bool,
}

impl WorktreeAgent {
    /// `name`, working or idle.
    #[must_use]
    pub fn new(name: impl Into<String>, running: bool) -> Self {
        Self {
            name: name.into(),
            running,
        }
    }
}

/// One worktree of the repository.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Worktree {
    /// Stable id.
    pub id: String,
    /// Its checked-out branch.
    pub branch: String,
    /// Where it is on disk.
    pub path: String,
    /// The main checkout.
    pub is_main: bool,
    /// Uncommitted files.
    pub dirty: u32,
    /// Commits ahead of the base branch.
    pub ahead: u32,
    /// Commits behind it.
    pub behind: u32,
    /// What applying it would merge.
    pub stats: Option<PrStats>,
    /// Files that would conflict.
    pub conflicts: Vec<String>,
    /// The agent working in it.
    pub agent: Option<WorktreeAgent>,
}

impl Worktree {
    /// Worktree `id` on `branch` at `path`.
    #[must_use]
    pub fn new(id: impl Into<String>, branch: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            branch: branch.into(),
            path: path.into(),
            ..Self::default()
        }
    }

    setters!(
        is_main: bool,
        dirty: u32,
        ahead: u32,
        behind: u32,
        stats: Option<PrStats>,
        conflicts: Vec<String>,
        agent: Option<WorktreeAgent>,
    );

    /// Its state in words: `2 uncommitted, 4 ahead, 1 behind`, or `clean, up to date`.
    #[must_use]
    pub fn state_words(&self) -> String {
        let mut parts = Vec::new();
        parts.push(if self.dirty == 0 {
            "clean".to_owned()
        } else {
            format!("{} uncommitted", self.dirty)
        });
        if self.ahead == 0 && self.behind == 0 {
            parts.push("up to date".to_owned());
        } else {
            if self.ahead > 0 {
                parts.push(format!("{} ahead", self.ahead));
            }
            if self.behind > 0 {
                parts.push(format!("{} behind", self.behind));
            }
        }
        parts.join(", ")
    }

    fn matches(&self, q: &str) -> bool {
        q.is_empty() || self.branch.to_lowercase().contains(q) || self.path.to_lowercase().contains(q)
    }
}

/// What a worktree switcher shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct WorktreeSwitcherProps {
    /// The worktrees.
    pub worktrees: Vec<Worktree>,
    /// The branch Apply merges into.
    pub base_branch: String,
    /// The worktree being applied.
    pub applying: Option<String>,
    /// The commit the last apply made.
    pub applied: Option<String>,
    /// Why the apply failed and what to do.
    pub apply_error: Option<String>,
    /// Not loaded: a skeleton trigger.
    pub loading: bool,
    /// Switching is off, as while the agent runs.
    pub disabled: bool,
}

impl Default for WorktreeSwitcherProps {
    fn default() -> Self {
        Self {
            worktrees: Vec::new(),
            base_branch: "main".to_owned(),
            applying: None,
            applied: None,
            apply_error: None,
            loading: false,
            disabled: false,
        }
    }
}

impl WorktreeSwitcherProps {
    setters!(
        worktrees: Vec<Worktree>,
        base_branch: String,
        applying: Option<String>,
        applied: Option<String>,
        apply_error: Option<String>,
        loading: bool,
        disabled: bool,
    );

    /// A switcher over `worktrees`.
    #[must_use]
    pub fn new(worktrees: Vec<Worktree>) -> Self {
        Self {
            worktrees,
            ..Self::default()
        }
    }
}

/// A worktree switcher being built.
#[must_use]
pub struct WorktreeSwitcher {
    props: Value<WorktreeSwitcherProps>,
    value: Bind<String>,
    open: Bind<bool>,
    on_apply: Option<Callback<String>>,
    on_create: Option<Callback<()>>,
}

/// A worktree switcher of `props` (a value, or a closure that reads the worktrees as they change).
pub fn worktree_switcher<M>(props: impl IntoValue<WorktreeSwitcherProps, M>) -> WorktreeSwitcher {
    WorktreeSwitcher {
        props: props.into_value(),
        value: Bind::default(),
        open: Bind::default(),
        on_apply: None,
        on_create: None,
    }
}

impl WorktreeSwitcher {
    /// The current worktree is the caller's, both ways.
    pub fn value(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The current worktree at first.
    pub fn default_value(mut self, id: impl Into<String>) -> Self {
        self.value = self.value.with_default(id.into());
        self
    }

    /// Hears a switch.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// Whether the list is open is the caller's, both ways.
    pub fn open(mut self, model: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(model);
        self
    }

    /// Open at first.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears the list open and close.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    /// Hears Apply to main, with the highlighted worktree's id.
    pub fn on_apply(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_apply = Some(Callback::new(f));
        self
    }

    /// Shows New worktree at the end of the list.
    pub fn on_create(mut self, f: impl Fn() + 'static) -> Self {
        self.on_create = Some(Callback::new(move |()| f()));
        self
    }
}

/// The switcher's state. `Copy`.
#[derive(Clone, Copy)]
struct Switcher {
    c: ChatcnHandle,
    data: Computed<WorktreeSwitcherProps>,
    value: once::UseModel<String>,
    open: once::UseModel<bool>,
    query: Computed<String>,
    highlight: Signal<Option<String>>,
}

impl Switcher {
    fn current(self) -> Option<Worktree> {
        let v = self.value.get().unwrap_or_default();
        self.data.with(|p| {
            p.worktrees
                .iter()
                .find(|w| w.id == v)
                .or_else(|| p.worktrees.iter().find(|w| w.is_main))
                .or_else(|| p.worktrees.first())
                .cloned()
        })
    }

    fn shown(self) -> Vec<Worktree> {
        let q = self.query.get();
        self.data
            .with(|p| p.worktrees.iter().filter(|w| w.matches(&q)).cloned().collect())
    }

    fn lit(self) -> Option<Worktree> {
        let h = self.highlight.get();
        let shown = self.shown();
        h.and_then(|h| shown.iter().find(|w| w.id == h).cloned())
            .or_else(|| shown.first().cloned())
    }

    fn step(self, forward: bool) {
        let ids: Vec<String> = gui::untrack(move || self.shown()).into_iter().map(|w| w.id).collect();
        if ids.is_empty() {
            return;
        }
        let cur = gui::untrack(move || self.lit()).map(|w| w.id);
        let at = cur.and_then(|c| ids.iter().position(|i| *i == c));
        let len = ids.len();
        let next = match (at, forward) {
            (None, _) => 0,
            (Some(i), true) => i.saturating_add(1).checked_rem(len).unwrap_or(0),
            (Some(i), false) => i.checked_sub(1).unwrap_or(len.saturating_sub(1)),
        };
        self.highlight.set(ids.get(next).cloned());
    }

    fn pick(self, id: String) {
        if self.data.with_untracked(|p| p.disabled) {
            return;
        }
        self.value.set(id);
        self.open.set(false);
    }
}

impl IntoElement for WorktreeSwitcher {
    fn into_element(self) -> Element {
        let Self {
            props,
            value,
            open,
            on_apply,
            on_create,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let search = TextField::new("");
            let query = Computed::new(move || search.text().trim().to_lowercase());
            let s = Switcher {
                c,
                data,
                value: once::use_model(value),
                open: once::use_model(open),
                query,
                highlight: Signal::new(None),
            };
            // Each opening highlights the current worktree and clears the filter; open at first, it starts there.
            s.highlight.set(gui::untrack(move || s.current()).map(|w| w.id));
            let _o = gui::watch(
                move || s.open.get().unwrap_or(false),
                move |o, _| {
                    if *o {
                        s.highlight.set(gui::untrack(move || s.current()).map(|w| w.id));
                    } else {
                        search.set_text("");
                    }
                },
            );
            // The popover's own open state, kept equal to the model both ways.
            let shown = Signal::new(s.open.get_untracked().unwrap_or(false));
            let _m = gui::watch(move || s.open.get().unwrap_or(false), move |o, _| shown.set(*o));
            let refs: Refs = Keyed::new();
            let hands = (on_apply.clone(), on_create);
            div().named("worktree-switcher").child(
                show(
                    move || data.with(|p| p.loading),
                    move || {
                        div()
                            .named("worktree-switcher-skeleton")
                            .aria_label("Loading worktrees")
                            .child(bar(c, 180.0).height(28.0))
                    },
                )
                .or_else(move || {
                    let hands = hands.clone();
                    popover(trigger(s), move |p| {
                        p.width(360.0).padding(0.0).child(panel(s, search, refs, hands))
                    })
                    .open(Model::bind(shown).on_change(move |o: bool| s.open.set(o)))
                }),
            )
        })
        .into_element()
    }
}

/// The option node of each listed worktree, by id: a row holds its node while it is mounted, so the field's active
/// descendant and the row agree, and an id that left the list keeps nothing.
type Refs = Keyed<String, NodeRef>;

/// The open list: the filter, the worktrees, the apply preview and New worktree.
fn panel(s: Switcher, search: TextField, refs: Refs, hands: (Option<Callback<String>>, Option<Callback<()>>)) -> Div {
    let c = s.c;
    let (on_apply, on_create) = hands;
    {
        {
            let field = div()
                .named("worktree-switcher-search-row")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .height(38.0)
                .padding_x(10.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .text_color(move || c.get().fg_subtle)
                .child(icon(Icon::Search).size(14.0).aria_hidden(true))
                .child(
                    text_input(&search)
                        .named("worktree-switcher-search")
                        .role(Role::ComboBox)
                        .aria_label("Find a worktree or branch")
                        .aria_expanded(Some(true))
                        .active_descendant(move || {
                            let id = s.lit()?.id;
                            Some(refs.get(&id, NodeRef::new))
                        })
                        .placeholder("Find a worktree or branch…")
                        .placeholder_color(move || Some(c.get().fg_subtle))
                        .text_color(move || c.get().fg)
                        .text_size(13.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .on_key_down(move |ev| {
                            if ev.is(NamedKey::ArrowDown) {
                                s.step(true);
                                true
                            } else if ev.is(NamedKey::ArrowUp) {
                                s.step(false);
                                true
                            } else if ev.is(NamedKey::Enter) {
                                if let Some(w) = gui::untrack(move || s.lit()) {
                                    s.pick(w.id);
                                }
                                true
                            } else {
                                false
                            }
                        }),
                );
            let list = div()
                .named("worktree-switcher-list")
                .role(Role::ListBox)
                .aria_label("Worktrees")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .max_height(280.0)
                .overflow_y(Overflow::Scroll)
                .padding(4.0)
                .child(each(
                    move || s.shown(),
                    |w: &Worktree| w.id.clone(),
                    move |row| {
                        once::component(move || {
                            let node = refs.hold(&row.key(), NodeRef::new);
                            option(s, row, node)
                        })
                        .into_element()
                    },
                ))
                .child(show(
                    move || s.shown().is_empty(),
                    move || {
                        text("No worktree matches")
                            .named("worktree-switcher-none")
                            .padding_y(16.0)
                            .align_self(Align::Center)
                            .text_size(13.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                ));
            let has_create = on_create.is_some();
            let create = on_create;
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(field)
                .child(list)
                .child(preview(s, on_apply))
                .child(show(
                    move || has_create,
                    move || {
                        let create = create.clone();
                        div()
                            .padding(4.0)
                            .border_top(1.0)
                            .border_color(move || c.get().border)
                            .child(
                                ghost("worktree-switcher-create")
                                    .aria_label("New worktree")
                                    .width(pct(100.0))
                                    .justify_content(Justify::Start)
                                    .on_click(move |_| {
                                        if let Some(f) = &create {
                                            let _ = f.call(());
                                        }
                                    })
                                    .child(icon(Icon::Plus).size(14.0))
                                    .child(text("New worktree")),
                            )
                    },
                ))
        }
    }
}

/// `↑4 ↓1` in the subtle ink; heard through the owner's label.
fn drift(c: ChatcnHandle, w: impl Fn() -> (u32, u32) + Copy + 'static) -> Div {
    let arrow = move |glyph: Icon, n: u32| {
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(2.0)
            .child(icon(glyph).size(11.0))
            .child(text(n.to_string()).tabular_nums(true))
    };
    div()
        .named("worktree-drift")
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .text_size(11.5)
        .text_color(move || c.get().fg_muted)
        .child(gui::component::dynamic_view(w, move |(a, b)| {
            div()
                .display(Display::Flex)
                .gap(6.0)
                .child(arrow(Icon::ArrowUp, *a))
                .child(arrow(Icon::ArrowDown, *b))
        }))
}

fn trigger(s: Switcher) -> Div {
    let c = s.c;
    let data = s.data;
    let cur = move || s.current();
    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
        .named("worktree-switcher-trigger")
        .into_div()
        .aria_label(move || {
            Some(match cur() {
                Some(w) => format!("Worktree {}, {}", w.branch, w.state_words()),
                None => "No worktree".to_owned(),
            })
        })
        .unavailable(move || data.with(|p| p.disabled))
        .border(1.0)
        .border_color(move || c.get().border)
        .gap(8.0)
        .child(
            icon(Icon::GitBranch)
                .size(14.0)
                .aria_hidden(true)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            text_bound(move || cur().map(|w| w.branch).unwrap_or_default())
                .named("worktree-switcher-branch")
                .font_family(move || c.mono())
                .text_size(12.5)
                .truncate(true)
                .nowrap(true)
                .max_width(220.0),
        )
        .child(show(
            move || cur().is_some_and(|w| w.ahead > 0 || w.behind > 0),
            move || drift(c, move || cur().map_or((0, 0), |w| (w.ahead, w.behind))),
        ))
        .child(show(
            move || cur().is_some_and(|w| w.dirty > 0),
            move || {
                div()
                    .named("worktree-switcher-dirty")
                    .aria_hidden(true)
                    .size(6.0)
                    .radius(3.0)
                    .background(move || c.get().status.amber.fg)
            },
        ))
        .child(
            icon(Icon::ChevronsUpDown)
                .size(13.0)
                .aria_hidden(true)
                .text_color(move || c.get().fg_subtle),
        )
}

fn option(s: Switcher, row: Row<Worktree, String>, node: NodeRef) -> Element {
    let c = s.c;
    let key = Signal::new(row.key());
    let is_current = move || key.with_untracked(|k| s.current().is_some_and(|w| &w.id == k));
    let is_lit = move || key.with_untracked(|k| s.highlight.with(|h| h.as_deref() == Some(k.as_str())));
    let w = move || row.with_item(Clone::clone);
    div()
        .named("worktree-switcher-option")
        .node_ref(Some(node))
        .role(Role::ListBoxOption)
        .aria_label(move || {
            let w = w();
            let main = if w.is_main { ", main checkout" } else { "" };
            let agent = w
                .agent
                .as_ref()
                .map(|a| format!(", {} {}", a.name, if a.running { "working" } else { "idle" }))
                .unwrap_or_default();
            Some(format!("{}{main}, {}{agent}", w.branch, w.state_words()))
        })
        .aria_selected(move || Some(is_current()))
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(8.0)
        .padding_x(8.0)
        .padding_y(6.0)
        .radius(move || c.get().radius.md)
        .cursor(Cursor::Pointer)
        .background(move || is_lit().then(|| c.get().fill_hover))
        .on_hover(move |h| {
            if h {
                s.highlight.set(Some(key.get_untracked()));
            }
        })
        .on_click(move |_| s.pick(key.get_untracked()))
        .child(
            div()
                .width(14.0)
                .flex_shrink(0.0)
                .padding_top(3.0)
                .child(show(is_current, || icon(Icon::Check).size(13.0).aria_hidden(true))),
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
                        .gap(8.0)
                        .child(
                            text_bound(move || row.with_item(|w| w.branch.clone()))
                                .font_family(move || c.mono())
                                .text_size(13.0)
                                .truncate(true)
                                .nowrap(true)
                                .min_width(0.0),
                        )
                        .child(show(
                            move || row.with_item(|w| w.is_main),
                            move || {
                                text("main checkout")
                                    .aria_hidden(true)
                                    .text_size(11.5)
                                    .text_color(move || c.get().fg_subtle)
                                    .flex_shrink(0.0)
                            },
                        )),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .text_size(11.5)
                        .text_color(move || c.get().fg_subtle)
                        .child(
                            text_bound(move || row.with_item(|w| w.path.clone()))
                                .font_family(move || c.mono())
                                .truncate(true)
                                .nowrap(true)
                                .min_width(0.0),
                        )
                        .child(show(
                            move || row.with_item(|w| w.agent.is_some()),
                            move || {
                                let running = move || row.with_item(|w| w.agent.as_ref().is_some_and(|a| a.running));
                                div()
                                    .aria_hidden(true)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(4.0)
                                    .flex_shrink(0.0)
                                    .child(
                                        show(running, move || {
                                            icon(Icon::LoaderCircle)
                                                .size(11.0)
                                                .text_color(move || c.get().status.blue.fg)
                                        })
                                        .or_else(|| icon(Icon::Bot).size(11.0)),
                                    )
                                    .child(text_bound(move || {
                                        row.with_item(|w| w.agent.as_ref().map(|a| a.name.clone()).unwrap_or_default())
                                    }))
                            },
                        )),
                ),
        )
        .child(
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::End)
                .gap(2.0)
                .flex_shrink(0.0)
                .text_size(11.5)
                .child(
                    text_bound(move || {
                        row.with_item(|w| {
                            if w.dirty == 0 {
                                "Clean".to_owned()
                            } else {
                                format!("{} changed", w.dirty)
                            }
                        })
                    })
                    .text_color(move || {
                        if row.with_item(|w| w.dirty > 0) {
                            c.get().status.amber.fg
                        } else {
                            c.get().fg_muted
                        }
                    }),
                )
                .child(
                    show(
                        move || row.with_item(|w| w.ahead == 0 && w.behind == 0),
                        move || text("Up to date").text_color(move || c.get().fg_muted),
                    )
                    .or_else(move || drift(c, move || row.with_item(|w| (w.ahead, w.behind)))),
                ),
        )
        .into_element()
}

/// The highlighted worktree's apply preview, its conflicts and Apply to main.
fn preview(s: Switcher, on_apply: Option<Callback<String>>) -> Div {
    let c = s.c;
    let data = s.data;
    let lit = move || s.lit();
    let base = move || data.with(|p| p.base_branch.clone());
    let has_apply = on_apply.is_some();
    div()
        .named("worktree-switcher-preview")
        .role(Role::Region)
        .aria_label(move || lit().map(|w| format!("Apply preview for {}", w.branch)))
        .display(move || if lit().is_some() { Display::Flex } else { Display::None })
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(12.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .text_size(12.5)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    text_bound(move || lit().map(|w| w.branch).unwrap_or_default())
                        .font_family(move || c.mono())
                        .flex_grow(1.0)
                        .truncate(true)
                        .nowrap(true)
                        .min_width(0.0),
                )
                .child(drift(c, move || lit().map_or((0, 0), |w| (w.ahead, w.behind))))
                .child(
                    text_bound(move || {
                        let (a, b) = lit().map_or((0, 0), |w| (w.ahead, w.behind));
                        let dots = |n: u32, d: &str| d.repeat(usize::try_from(n.min(8)).unwrap_or(0));
                        format!("{}|{}", dots(b, "\u{25CB}"), dots(a, "\u{25CF}"))
                    })
                    .named("worktree-switcher-dots")
                    .aria_hidden(true)
                    .text_size(10.0)
                    .text_color(move || c.get().fg_muted),
                ),
        )
        .child(
            text_bound(move || {
                let Some(w) = lit() else {
                    return String::new();
                };
                if w.is_main {
                    return format!("The {} checkout itself", base());
                }
                if w.ahead == 0 {
                    return format!("Nothing to bring into {}", base());
                }
                let commits = format!(
                    "{} {} into {}",
                    w.ahead,
                    if w.ahead == 1 { "commit" } else { "commits" },
                    base()
                );
                match w.stats {
                    Some(st) => format!(
                        "{commits}, {} {}",
                        st.files,
                        if st.files == 1 { "file" } else { "files" }
                    ),
                    None => commits,
                }
            })
            .named("worktree-switcher-summary")
            .text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || lit().is_some_and(|w| w.stats.is_some() && w.ahead > 0 && !w.is_main),
            move || {
                counts(c, move || {
                    lit()
                        .and_then(|w| w.stats)
                        .map_or((0, 0), |st| (st.additions, st.deletions))
                })
            },
        ))
        .child(show(
            move || lit().is_some_and(|w| !w.conflicts.is_empty()),
            move || {
                div()
                    .named("worktree-switcher-conflicts")
                    .role(Role::Alert)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .text_color(move || c.get().status.amber.fg)
                    .child(text_bound(move || {
                        let n = lit().map_or(0, |w| w.conflicts.len());
                        format!(
                            "{n} {} with {}. Rebase the worktree on {} and resolve them before applying.",
                            if n == 1 { "file conflicts" } else { "files conflict" },
                            base(),
                            base()
                        )
                    }))
                    .child(
                        text_bound(move || lit().map(|w| w.conflicts.join(", ")).unwrap_or_default())
                            .font_family(move || c.mono())
                            .text_size(12.0),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| p.apply_error.is_some()),
            move || {
                div()
                    .named("worktree-switcher-error")
                    .role(Role::Alert)
                    .display(Display::Flex)
                    .gap(6.0)
                    .text_color(move || c.get().status.red.fg)
                    .child(icon(Icon::CircleAlert).size(13.0).flex_shrink(0.0).margin_top(3.0))
                    .child(text_bound(move || {
                        data.with(|p| p.apply_error.clone().unwrap_or_default())
                    }))
            },
        ))
        .child(show(
            move || data.with(|p| p.applied.is_some()),
            move || {
                text_bound(move || {
                    data.with(|p| {
                        format!(
                            "Merged into {} as {}",
                            p.base_branch,
                            p.applied.as_deref().map(short_sha).unwrap_or_default()
                        )
                    })
                })
                .named("worktree-switcher-applied")
                .role(Role::Status)
                .text_color(move || c.get().status.green.fg)
            },
        ))
        .child(show(
            move || has_apply && lit().is_some_and(|w| !w.is_main && w.ahead > 0),
            move || {
                let apply = on_apply.clone();
                let blocked = move || {
                    lit().is_none_or(|w| !w.conflicts.is_empty()) || data.with(|p| p.applying.is_some() || p.disabled)
                };
                let applying = move || data.with(|p| p.applying.is_some());
                // One Apply per highlighted worktree until the host answers (applying, applied, an error).
                let sent = once_per(move || {
                    (
                        lit().map(|w| w.id),
                        data.with(|p| (p.applying.clone(), p.applied.clone(), p.apply_error.clone())),
                    )
                });
                let blocked = move || blocked() || sent.sent();
                solid("worktree-switcher-apply")
                    .aria_label(move || {
                        Some(if applying() {
                            format!("Applying to {}", base())
                        } else {
                            format!("Apply to {}", base())
                        })
                    })
                    .aria_description(move || {
                        if lit().is_some_and(|w| !w.conflicts.is_empty()) {
                            "Resolve the conflicts first".to_owned()
                        } else {
                            String::new()
                        }
                    })
                    .unavailable(blocked)
                    .align_self(Align::Start)
                    .on_click(move |_| {
                        if gui::untrack(blocked) {
                            return;
                        }
                        if let (Some(f), Some(w)) = (&apply, gui::untrack(lit))
                            && sent.take()
                        {
                            let _ = f.call(w.id);
                        }
                    })
                    .child(icon(glyphs::git_merge()).size(13.0))
                    .child(
                        show(applying, move || {
                            text_bound(move || format!("Applying to {}", base())).shimmer(motion::shimmer())
                        })
                        .or_else(move || text_bound(move || format!("Apply to {}", base()))),
                    )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worktree_says_its_state_in_words() {
        let w = Worktree::new("a", "agent/x", "../wt").dirty(2).ahead(4).behind(1);
        assert_eq!(w.state_words(), "2 uncommitted, 4 ahead, 1 behind");
        assert_eq!(Worktree::new("m", "main", "~/r").state_words(), "clean, up to date");
        assert!(w.matches("agent"));
        assert!(!w.matches("feat"));
    }
}
