//! Memory inspector: the developer's view of agent memory. Each entry shows where it came from (a conversation, a
//! tool, or added by hand), who wrote it and when, how often it is pulled into context and when last, and its
//! scope; a filter by scope and a search narrow the list.
//!
//! A delete hides the entry at once and waits out an undo window (5 s by default) with a status notice; only when
//! the window closes is `on_delete` called. The delete button shows on hover and on focus, and stays in the tab
//! order so a keyboard reaches it.

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, ComponentElement, Computed, Icon, Role, Scope, Signal, Toggled, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, input};

use crate::agents::glyphs;
use crate::agents::parts::{Latest, use_now};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a memory came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MemorySource {
    /// Written during a conversation.
    #[default]
    Conversation,
    /// Written by a tool.
    Tool,
    /// Added by a person.
    Manual,
}

impl MemorySource {
    /// Its words: "Conversation", "Tool", "Added by hand".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Conversation => "Conversation",
            Self::Tool => "Tool",
            Self::Manual => "Added by hand",
        }
    }

    fn glyph(self) -> Icon {
        match self {
            Self::Conversation => Icon::MessageCircleDashed,
            Self::Tool => crate::icons::wrench(),
            Self::Manual => Icon::Pencil,
        }
    }
}

/// Who a memory reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MemoryScope {
    /// One user.
    #[default]
    User,
    /// One project.
    Project,
    /// Everyone.
    Global,
}

impl MemoryScope {
    /// Every scope.
    pub const ALL: [Self; 3] = [Self::User, Self::Project, Self::Global];

    /// Its word.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::User => "User",
            Self::Project => "Project",
            Self::Global => "Global",
        }
    }
}

/// One memory.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct InspectedMemory {
    /// Its id, sent to `on_delete`.
    pub id: String,
    /// What it says.
    pub content: String,
    /// Where it came from.
    pub source: MemorySource,
    /// The conversation's title, the tool's name, or who added it.
    pub source_detail: Option<String>,
    /// Who wrote it: "Assistant", "Checkout fix", a person.
    pub created_by: String,
    /// When, on `gui::clock`.
    pub created_at: Duration,
    /// When it was last pulled into context.
    pub last_used_at: Option<Duration>,
    /// How often it was pulled into context.
    pub uses: u32,
    /// Who it reaches.
    pub scope: MemoryScope,
}

impl InspectedMemory {
    setters!(
        content: String,
        source: MemorySource,
        source_detail: Option<String>,
        created_by: String,
        created_at: Duration,
        last_used_at: Option<Duration>,
        uses: u32,
        scope: MemoryScope,
    );

    /// A memory `id` saying `content`.
    #[must_use]
    pub fn new(id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            content: content.into(),
            ..Self::default()
        }
    }
}

/// What a memory inspector shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MemoryInspectorProps {
    /// The memories.
    pub memories: Vec<InspectedMemory>,
    /// Called with an id once its undo window closes. Without it the list is read only.
    pub on_delete: Option<Callback<String>>,
    /// The undo window. 5 s by default.
    pub undo: Duration,
    /// Fixes "now" for relative times (screenshots, tests); the clock, ticking each minute, when `None`.
    pub now: Option<Duration>,
}

impl Default for MemoryInspectorProps {
    fn default() -> Self {
        Self {
            memories: Vec::new(),
            on_delete: None,
            undo: Duration::from_secs(5),
            now: None,
        }
    }
}

impl MemoryInspectorProps {
    setters!(memories: Vec<InspectedMemory>, undo: Duration, now: Option<Duration>);

    /// An inspector of `memories`.
    #[must_use]
    pub fn new(memories: Vec<InspectedMemory>) -> Self {
        Self {
            memories,
            ..Self::default()
        }
    }

    /// Set [`on_delete`](Self::on_delete): `f(id)`.
    #[must_use]
    pub fn on_delete(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_delete = Some(Callback::new(f));
        self
    }
}

/// How long ago, in the inspector's words: "just now", "20 min ago", "2 h ago", "6 d ago".
#[must_use]
pub fn format_ago(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        "just now".to_owned()
    } else if s < 3_600 {
        format!("{} min ago", s / 60)
    } else if s < 86_400 {
        format!("{} h ago", s / 3_600)
    } else {
        format!("{} d ago", s / 86_400)
    }
}

/// A memory's line under its content, as text parts: source, writer, use.
fn meta(m: &InspectedMemory, now: Duration) -> [String; 3] {
    let source = match &m.source_detail {
        Some(d) => format!("{}: {d}", m.source.label()),
        None => m.source.label().to_owned(),
    };
    let written = format!(
        "Written by {}, {}",
        m.created_by,
        format_ago(now.saturating_sub(m.created_at))
    );
    let used = match (m.uses, m.last_used_at) {
        (0, _) => "Never used".to_owned(),
        (n, Some(at)) => format!(
            "Used {n} {}, last {}",
            if n == 1 { "time" } else { "times" },
            format_ago(now.saturating_sub(at))
        ),
        (n, None) => format!("Used {n} {}", if n == 1 { "time" } else { "times" }),
    };
    [source, written, used]
}

/// A memory waiting out its undo window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pending {
    timer: TimerId,
}

/// A memory inspector showing `props` (a value, or a closure).
#[must_use]
pub fn memory_inspector<M>(props: impl IntoValue<MemoryInspectorProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let ticking = use_now(Duration::from_secs(60), move || data.with(|p| p.now.is_none()));
        let now = move || data.with(|p| p.now).unwrap_or_else(|| ticking.get());
        let scope: Signal<Option<MemoryScope>> = Signal::new(None);
        let query = Signal::new(String::new());
        // Deleted, waiting out the undo window: id and its timer, newest last.
        let pending: Signal<Vec<(String, Pending)>> = Signal::new(Vec::new());
        let shown = move || {
            let q = query.get().trim().to_lowercase();
            let s = scope.get();
            let gone = pending.with(|p| p.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>());
            data.with(|p| {
                p.memories
                    .iter()
                    .filter(|m| !gone.contains(&m.id))
                    .filter(|m| s.is_none_or(|s| m.scope == s))
                    .filter(|m| q.is_empty() || m.content.to_lowercase().contains(&q))
                    .cloned()
                    .collect::<Vec<_>>()
            })
        };
        // The undo timers are the instance's, not the delete button's: the row (and its button) goes at once.
        let timers = Scope::new();
        let in_data = move |id: &str| gui::untrack(|| data.with(|p| p.memories.iter().any(|m| m.id == id)));
        // A memory that left the data (deleted elsewhere) has nothing to undo and nothing to report.
        gui::watch(
            move || data.with(|p| p.memories.iter().map(|m| m.id.clone()).collect::<Vec<_>>()),
            move |_, _| {
                let left: Vec<(String, Pending)> =
                    pending.with_untracked(|p| p.iter().filter(|(k, _)| !in_data(k)).cloned().collect());
                if !left.is_empty() {
                    for (_, p) in &left {
                        clock::cancel(p.timer);
                    }
                    pending.update(|p| p.retain(|(k, _)| in_data(k)));
                }
            },
        );
        let delete = move |id: String| {
            if pending.with_untracked(|p| p.iter().any(|(k, _)| *k == id)) {
                return;
            }
            let undo = data.with_untracked(|p| p.undo);
            let gone = id.clone();
            let timer = timers.run(|| {
                clock::after(undo, move || {
                    if !pending.is_alive() {
                        return;
                    }
                    let was = pending.with_untracked(|p| p.iter().any(|(k, _)| *k == gone));
                    if was {
                        pending.update(|p| p.retain(|(k, _)| *k != gone));
                    }
                    // Report only a memory still in the data: one deleted elsewhere meanwhile is not ours to report.
                    if was
                        && in_data(&gone)
                        && let Some(f) = latest.now(|p| p.on_delete.clone())
                    {
                        let _ = f.call(gone.clone());
                    }
                })
            });
            pending.update(|p| p.push((id, Pending { timer })));
        };
        let undo = move || {
            let last = pending.with_untracked(|p| p.last().cloned());
            if let Some((id, p)) = last {
                clock::cancel(p.timer);
                pending.update(|v| v.retain(|(k, _)| *k != id));
            }
        };
        let total = move || data.with(|p| p.memories.len());
        div()
            .named("memory-inspector")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .text_size(13.0)
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .child(text("Memory").font_weight(600))
                    .child(text_bound(move || total().to_string()).text_color(move || c.get().fg_subtle))
                    .child(div().flex_grow(1.0))
                    .child(scope_filter(c, scope))
                    .child(
                        div().width(192.0).child(
                            input()
                                .named("memory-inspector-search")
                                .model(query)
                                .placeholder("Search memory…".to_owned())
                                .map(|t| t.aria_label("Search memory".to_owned())),
                        ),
                    ),
            )
            .child(show(
                move || total() == 0,
                move || {
                    div()
                        .named("memory-inspector-empty")
                        .display(Display::Flex)
                        .justify_content(Justify::Center)
                        .padding(24.0)
                        .radius(move || c.get().radius.lg)
                        .background(move || c.get().inset)
                        .text_color(move || c.get().fg_muted)
                        .child(text("Nothing remembered yet. Memories the agent writes show up here."))
                },
            ))
            .child(show(
                move || total() > 0 && shown().is_empty(),
                move || {
                    div()
                        .named("memory-inspector-no-match")
                        .display(Display::Flex)
                        .justify_content(Justify::Center)
                        .padding(24.0)
                        .text_color(move || c.get().fg_muted)
                        .child(text("No memories match."))
                },
            ))
            .child(show(
                move || !shown().is_empty(),
                move || {
                    div()
                        .named("memory-inspector-list")
                        .role(Role::List)
                        .aria_label("Memories".to_owned())
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .radius(move || c.get().radius.lg)
                        .overflow(Overflow::Hidden)
                        .child(each(
                            shown,
                            |m| m.id.clone(),
                            move |row| memory_row(c, data, now, delete, row),
                        ))
                },
            ))
            .child(show(
                move || pending.with(|p| !p.is_empty()),
                move || {
                    div()
                        .named("memory-inspector-undo")
                        .role(Role::Status)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(12.0)
                        .padding_x(12.0)
                        .padding_y(8.0)
                        .radius(move || c.get().radius.lg)
                        .background(move || c.get().fill)
                        .child(
                            text_bound(move || match pending.with(Vec::len) {
                                1 => "Memory deleted.".to_owned(),
                                n => format!("{n} memories deleted."),
                            })
                            .flex_grow(1.0),
                        )
                        .child(
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .named("memory-inspector-undo-button")
                                .icon_start(icon(glyphs::undo()))
                                .child("Undo")
                                .on_click(move |_| undo()),
                        )
                },
            ))
    })
}

/// All, User, Project, Global: one pressed.
fn scope_filter(c: ChatcnHandle, scope: Signal<Option<MemoryScope>>) -> gui::Div {
    let choices: [(Option<MemoryScope>, &'static str); 4] = [
        (None, "All"),
        (Some(MemoryScope::User), "User"),
        (Some(MemoryScope::Project), "Project"),
        (Some(MemoryScope::Global), "Global"),
    ];
    div()
        .named("memory-inspector-scopes")
        .role(Role::Group)
        .aria_label("Scope".to_owned())
        .display(Display::Flex)
        .gap(2.0)
        .padding(2.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .children(choices.into_iter().map(move |(s, label)| {
            let on = move || scope.get() == s;
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .named("memory-inspector-scope")
                .child(label)
                .on_click(move |_| scope.set(s))
                .into_div()
                .aria_pressed(move || Some(Toggled::from(on())))
                .background(move || on().then(|| c.get().card))
                .text_color(move || if on() { c.get().fg } else { c.get().fg_muted })
        }))
}

/// One memory: its glyph, its content, its line, and Delete when the list can delete.
fn memory_row(
    c: ChatcnHandle,
    data: Computed<MemoryInspectorProps>,
    now: impl Fn() -> Duration + Copy + 'static,
    delete: impl Fn(String) + Copy + 'static,
    row: gui::component::Row<InspectedMemory, String>,
) -> gui::Div {
    let i = Interaction::new();
    let parts = move || row.with_item(|m| meta(m, now()));
    let shown = move || i.hovered() || i.focus_within();
    div()
        .named("memory-inspector-row")
        .role(Role::ListItem)
        .interaction(i)
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(12.0)
        .padding_x(12.0)
        .padding_y(12.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .aria_hidden(true)
                .size(24.0)
                .flex_shrink(0.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(move || c.get().radius.sm)
                .background(move || c.get().fill)
                .icon_size(12.0)
                .text_color(move || c.get().fg_muted)
                .child(gui::component::dynamic_view(
                    move || row.with_item(|m| m.source),
                    |s: &MemorySource| icon(s.glyph()),
                )),
        )
        .child(
            div()
                .flex_grow(1.0)
                .min_width(0.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .child(text_bound(move || row.with_item(|m| m.content.clone())).named("memory-inspector-content"))
                .child(
                    div()
                        .named("memory-inspector-meta")
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .align_items(Align::Center)
                        .column_gap(8.0)
                        .row_gap(2.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                        .child(text_bound(move || parts()[0].clone()))
                        .child(text("·").aria_hidden(true))
                        .child(text_bound(move || parts()[1].clone()))
                        .child(text("·").aria_hidden(true))
                        .child(text_bound(move || parts()[2].clone()))
                        .child(
                            text_bound(move || row.with_item(|m| m.scope.label().to_owned()))
                                .named("memory-inspector-scope-tag")
                                .padding_x(5.0)
                                .radius(move || c.get().radius.xs)
                                .background(move || c.get().fill)
                                .text_color(move || c.get().fg),
                        ),
                ),
        )
        .child(show(
            move || data.with(|p| p.on_delete.is_some()),
            move || {
                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                    .named("memory-inspector-delete")
                    .on_click(move |_| delete(row.key()))
                    .into_div()
                    .aria_label(move || Some(format!("Delete memory: {}", row.with_item(|m| m.content.clone()))))
                    .opacity(move || if shown() { 1.0 } else { 0.0 })
                    .text_color(move || c.get().fg_subtle)
                    .child(icon(Icon::Trash2))
            },
        ))
}
