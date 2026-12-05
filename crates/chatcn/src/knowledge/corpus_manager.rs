//! Knowledge collections with who can search them, their size and document count, and how fresh each index is.
//!
//! Freshness is a bar that drains over the stale window (7 days unless a collection sets its own) and turns amber
//! with the word Stale once it runs out. Reindex runs in place with its percentage; it is reported once per
//! collection until that collection's state changes. Group monograms show who can search a collection; the
//! disclosure opens the access list: each group with its level, Remove, and a select to add another group. A
//! collection with no groups is private, marked with a lock. Access is the app's: every edit is reported with
//! `on_access_change` and shown once the app passes it back.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Calc, Callback, Computed, Element, Icon, Key, Live, NamedKey, Role, Signal, ValueRange, div, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button, native_select, native_select_option, skeleton};

use super::ingest_parts::{Tone, col, count, glyph, narrow, panel, quiet, row, status_word, wide};
use crate::agents::parts::use_now;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The access-change handler, read from the live props at call time.
type AccessNow = Rc<dyn Fn() -> Option<Callback<(String, Vec<CorpusGrant>)>>>;

glyph! {
    /// A closed padlock: private.
    lock, LOCK => "lock", r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#;
}

/// Where a collection's index is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CorpusIndexState {
    /// Indexed; freshness follows `indexed_at`.
    #[default]
    Ready,
    /// Reindexing; `progress` is 0 to 100.
    Indexing,
    /// The last index failed; `error` says why and how to fix it.
    Failed,
}

/// What a group may do with a collection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CorpusAccessLevel {
    /// Search it.
    #[default]
    View,
    /// Add and remove documents.
    Edit,
    /// Everything, access included.
    Owner,
}

impl CorpusAccessLevel {
    const ALL: [Self; 3] = [Self::View, Self::Edit, Self::Owner];

    /// The level in words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::View => "Can view",
            Self::Edit => "Can edit",
            Self::Owner => "Owner",
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::View => "view",
            Self::Edit => "edit",
            Self::Owner => "owner",
        }
    }

    fn from_key(k: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.key() == k)
    }
}

/// One group's access to a collection.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct CorpusGrant {
    /// The group's id.
    pub group: String,
    /// What it may do.
    pub level: CorpusAccessLevel,
}

impl CorpusGrant {
    /// `group` at `level`.
    #[must_use]
    pub fn new(group: impl Into<String>, level: CorpusAccessLevel) -> Self {
        Self {
            group: group.into(),
            level,
        }
    }
}

/// A group that can be granted access.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CorpusGroup {
    /// Stable id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// How many people it holds.
    pub members: Option<u64>,
}

impl CorpusGroup {
    /// A group with its id and name.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            members: None,
        }
    }
    setters!(members: Option<u64>);
}

/// One knowledge collection.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CorpusCollection {
    /// Stable id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it holds, in a few words.
    pub description: Option<String>,
    /// Documents in it.
    pub documents: u64,
    /// Its size in bytes.
    pub size: u64,
    /// When it was last indexed, on the clock `now` reads.
    pub indexed_at: Option<Duration>,
    /// Days until its index is stale; 7 when `None`.
    pub stale_after_days: Option<u32>,
    /// Where its index is.
    pub state: CorpusIndexState,
    /// Reindex progress in whole percent, 0 to 100.
    pub progress: Option<u8>,
    /// Why the index failed and how to fix it.
    pub error: Option<String>,
    /// Who can search it; private when empty.
    pub access: Vec<CorpusGrant>,
}

impl CorpusCollection {
    /// A ready collection with its id and name, empty and private.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: None,
            documents: 0,
            size: 0,
            indexed_at: None,
            stale_after_days: None,
            state: CorpusIndexState::Ready,
            progress: None,
            error: None,
            access: Vec::new(),
        }
    }
    setters!(
        description: Option<String>, documents: u64, size: u64, indexed_at: Option<Duration>,
        stale_after_days: Option<u32>, state: CorpusIndexState, progress: Option<u8>, error: Option<String>,
        access: Vec<CorpusGrant>,
    );

    /// How much of the stale window is left (1 just indexed, 0 stale), or `None` with no index time.
    #[must_use]
    pub fn freshness(&self, now: Duration) -> Option<f32> {
        let at = self.indexed_at?;
        let window = u64::from(self.stale_after_days.unwrap_or(7).max(1)).saturating_mul(86_400);
        let age = now.saturating_sub(at).as_secs();
        Some(narrow((1.0 - wide(age) / wide(window)).clamp(0.0, 1.0)))
    }
}

/// Every string the manager shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CorpusManagerLabels {
    /// The heading.
    pub title: String,
    /// The reindex button.
    pub reindex: String,
    /// Freshness word once the window runs out.
    pub stale: String,
    /// A failed index.
    pub failed: String,
    /// Before a reindex percentage.
    pub indexing: String,
    /// Before a relative time (`Indexed 2 h ago`).
    pub indexed: String,
    /// No index time.
    pub never: String,
    /// The disclosure on a private collection.
    pub private: String,
    /// The add select's first line.
    pub add_group: String,
    /// The list with no collections.
    pub empty: String,
}

impl Default for CorpusManagerLabels {
    fn default() -> Self {
        Self {
            title: "Collections".into(),
            reindex: "Reindex".into(),
            stale: "Stale".into(),
            failed: "Index failed".into(),
            indexing: "Reindexing".into(),
            indexed: "Indexed".into(),
            never: "Not indexed yet".into(),
            private: "Access".into(),
            add_group: "Add a group…".into(),
            empty: "No collections yet".into(),
        }
    }
}

/// The collections and what the app can do with them.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CorpusManagerProps {
    /// The collections, in order.
    pub collections: Vec<CorpusCollection>,
    /// The groups that can be granted access.
    pub groups: Vec<CorpusGroup>,
    /// Skeleton rows while the collections load.
    pub loading: bool,
    /// Fixes "now" for relative times (screenshots, tests); the clock, ticking each minute, when `None`.
    pub now: Option<Duration>,
    /// Every string.
    pub labels: CorpusManagerLabels,
    /// Reindex a collection (its id); adds Reindex to each row.
    pub on_reindex: Option<Callback<String>>,
    /// A collection's new access list; without it access is read only.
    pub on_access_change: Option<Callback<(String, Vec<CorpusGrant>)>>,
}

impl CorpusManagerProps {
    setters!(
        collections: Vec<CorpusCollection>, groups: Vec<CorpusGroup>, loading: bool, now: Option<Duration>,
        labels: CorpusManagerLabels,
    );

    /// Reindex a collection; adds Reindex to each row.
    #[must_use]
    pub fn on_reindex(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_reindex = Some(Callback::new(f));
        self
    }

    /// Hear a collection's new access list; makes access editable.
    #[must_use]
    pub fn on_access_change(mut self, f: impl Fn(String, Vec<CorpusGrant>) + 'static) -> Self {
        self.on_access_change = Some(Callback::new(move |(id, access)| f(id, access)));
        self
    }
}

/// The corpus manager.
#[must_use]
pub struct CorpusManager {
    props: Value<CorpusManagerProps>,
    editing: Bind<Option<String>>,
}

/// Manage knowledge collections, their freshness and access.
pub fn corpus_manager<M>(props: impl IntoValue<CorpusManagerProps, M>) -> CorpusManager {
    CorpusManager {
        props: props.into_value(),
        editing: Bind::default_value(None),
    }
}

impl CorpusManager {
    /// The open access editor is the caller's, both ways.
    pub fn editing(mut self, model: impl Into<gui::Model<Option<String>>>) -> Self {
        self.editing = self.editing.with_model(model);
        self
    }
    /// The access editor starts open on `id`, kept by the element.
    pub fn default_editing(mut self, id: Option<String>) -> Self {
        self.editing = self.editing.with_default(id);
        self
    }
    /// Hears the open access editor change.
    pub fn on_editing_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.editing = self.editing.on_change(Callback::new(f));
        self
    }
}

/// Up to two initials of `name`.
fn monogram(name: &str) -> String {
    let mut out: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect();
    if out.chars().count() < 2 {
        out = name.chars().take(2).flat_map(char::to_uppercase).collect();
    }
    out
}

fn chip(c: ChatcnHandle, words: impl Fn() -> String + 'static, size: f32) -> gui::Div {
    div()
        .aria_hidden(true)
        .size(size)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(999.0)
        .background(move || c.get().fill_active)
        .border(2.0)
        .border_color(move || c.get().surface)
        .text_size(11.0)
        .font_weight(600)
        .text_color(move || c.get().fg_muted)
        .child(text_bound(words))
}

impl IntoElement for CorpusManager {
    fn into_element(self) -> Element {
        let Self { props, editing } = self;
        once::component(move || {
            let c = use_chatcn();
            let live = props.clone();
            let data = Computed::new(move || crate::read(&live));
            let editing = once::use_model(editing);
            let clock = use_now(Duration::from_secs(60), move || data.with(|p| p.now.is_none()));
            let now = move || data.with(|p| p.now).unwrap_or_else(|| clock.get());
            let label = move |f: fn(&CorpusManagerLabels) -> String| data.with(|p| f(&p.labels));
            // Handlers come from the props at call time, never from `data`.
            let handlers = props;
            let reindex_now: Rc<dyn Fn() -> Option<Callback<String>>> = {
                let h = handlers.clone();
                Rc::new(move || gui::untrack(|| crate::read(&h).on_reindex))
            };
            let access_now: AccessNow = Rc::new(move || gui::untrack(|| crate::read(&handlers).on_access_change));
            let can_edit = move || data.with(|p| p.on_access_change.is_some());
            // Reindex is reported once per collection until its state changes or it leaves.
            let asked: Signal<HashMap<String, CorpusIndexState>> = Signal::new(HashMap::new());
            let _prune = gui::watch(
                move || {
                    data.with(|p| {
                        p.collections
                            .iter()
                            .map(|x| (x.id.clone(), x.state))
                            .collect::<Vec<_>>()
                    })
                },
                move |now, _| {
                    let keep: HashMap<&str, CorpusIndexState> = now.iter().map(|(id, s)| (id.as_str(), *s)).collect();
                    if asked.with_untracked(|a| a.iter().any(|(id, s)| keep.get(id.as_str()) != Some(s))) {
                        asked.update(|a| a.retain(|id, s| keep.get(id.as_str()) == Some(s)));
                    }
                    // An editor open on a collection that left closes.
                    if let Some(Some(open)) = editing.get_untracked()
                        && !keep.contains_key(open.as_str())
                    {
                        editing.set(None);
                    }
                },
            );
            let group_of = move |id: &str| data.with(|p| p.groups.iter().find(|g| g.id == id).cloned());
            let summary = move || {
                data.with(|p| {
                    let docs: u64 = p.collections.iter().map(|x| x.documents).fold(0, u64::saturating_add);
                    let size: u64 = p.collections.iter().map(|x| x.size).fold(0, u64::saturating_add);
                    let n = p.collections.len();
                    format!(
                        "{n} {}, {} documents, {}",
                        if n == 1 { "collection" } else { "collections" },
                        count(docs),
                        crate::code::format_bytes(size)
                    )
                })
            };
            panel(c, "corpus-manager")
                .role(Role::Region)
                .aria_label(move || Some(label(|l| l.title.clone())))
                .radius(move || c.get().radius.xl)
                .child(
                    row(12.0)
                        .justify_content(Justify::Between)
                        .padding_x(16.0)
                        .padding_y(12.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .child(
                            text_bound(move || label(|l| l.title.clone()))
                                .font_weight(600)
                                .role(Role::Heading),
                        )
                        .child(show(
                            move || data.with(|p| !p.loading),
                            move || quiet(c, summary).named("corpus-manager-summary"),
                        )),
                )
                .child(show(
                    move || data.with(|p| p.loading),
                    move || {
                        col(0.0).named("corpus-manager-loading").children((0..3).map(move |_| {
                            row(16.0)
                                .padding(16.0)
                                .border_bottom(1.0)
                                .border_color(move || c.get().border)
                                .child(
                                    col(6.0)
                                        .flex_grow(1.0)
                                        .child(skeleton().width(180.0).height(14.0))
                                        .child(skeleton().width(260.0).height(12.0)),
                                )
                                .child(skeleton().width(160.0).height(12.0))
                        }))
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.loading && p.collections.is_empty()),
                    move || {
                        quiet(c, move || label(|l| l.empty.clone()))
                            .named("corpus-manager-empty")
                            .padding(16.0)
                    },
                ))
                .child(each(
                    move || data.with(|p| if p.loading { Vec::new() } else { p.collections.clone() }),
                    |x| x.id.clone(),
                    move |item| {
                        let reindex_now = reindex_now.clone();
                        let access_now = access_now.clone();
                        let id = move || item.with_item(|x| x.id.clone());
                        let open = move || editing.get().flatten().is_some_and(|e| item.with_item(|x| x.id == e));
                        let state = move || item.with_item(|x| x.state);
                        let fresh = move || item.with_item(|x| x.freshness(now()));
                        let stale = move || state() == CorpusIndexState::Ready && fresh() == Some(0.0);
                        let pending = move || item.with_item(|x| asked.with(|a| a.get(&x.id) == Some(&x.state)));
                        let toggle = move || {
                            let me = gui::untrack(id);
                            let was = editing.get_untracked().flatten();
                            editing.set(if was.as_deref() == Some(me.as_str()) {
                                None
                            } else {
                                Some(me)
                            });
                        };
                        let head = row(16.0)
                            .padding_x(16.0)
                            .padding_y(14.0)
                            .child(
                                col(2.0)
                                    .flex_grow(1.0)
                                    .child(
                                        row(6.0)
                                            .child(
                                                text_bound(move || item.with_item(|x| x.name.clone()))
                                                    .named("corpus-manager-name")
                                                    .font_weight(500)
                                                    .truncate(true),
                                            )
                                            .child(show(
                                                move || item.with_item(|x| x.access.is_empty()),
                                                move || {
                                                    div()
                                                        .named("corpus-manager-private")
                                                        .text_color(move || c.get().fg_muted)
                                                        .child(glyph(lock(), 13.0))
                                                },
                                            )),
                                    )
                                    .child(quiet(c, move || {
                                        item.with_item(|x| {
                                            let mut s = format!(
                                                "{} docs · {}",
                                                count(x.documents),
                                                crate::code::format_bytes(x.size)
                                            );
                                            if let Some(d) = &x.description {
                                                s.push_str(" · ");
                                                s.push_str(d);
                                            }
                                            s
                                        })
                                    })),
                            )
                            .child(
                                div()
                                    .named("corpus-manager-access")
                                    .role(Role::Button)
                                    .focusable()
                                    .cursor(Cursor::Pointer)
                                    .aria_expanded(move || Some(open()))
                                    .aria_label(move || {
                                        Some(item.with_item(|x| {
                                            let n = x.access.len();
                                            if n == 0 {
                                                format!("Manage access to {}, private", x.name)
                                            } else {
                                                format!(
                                                    "Manage access to {}, {n} {}",
                                                    x.name,
                                                    if n == 1 { "group" } else { "groups" }
                                                )
                                            }
                                        }))
                                    })
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .width(160.0)
                                    .flex_shrink(0.0)
                                    .padding_x(6.0)
                                    .height(32.0)
                                    .radius(move || c.get().radius.md)
                                    .on_click(move |_| toggle())
                                    .on_key_down(move |e| match e.key {
                                        Key::Named(NamedKey::Enter | NamedKey::Space) => {
                                            toggle();
                                            true
                                        }
                                        _ => false,
                                    })
                                    .child(row(0.0).children((0..3).map(move |k| {
                                        show(
                                            move || item.with_item(|x| k < x.access.len()),
                                            move || {
                                                chip(
                                                    c,
                                                    move || {
                                                        let g = item
                                                            .with_item(|x| x.access.get(k).map(|a| a.group.clone()));
                                                        g.map(|g| {
                                                            group_of(&g)
                                                                .map_or_else(|| monogram(&g), |g| monogram(&g.name))
                                                        })
                                                        .unwrap_or_default()
                                                    },
                                                    28.0,
                                                )
                                                .margin_left(if k == 0 { 0.0 } else { -6.0 })
                                            },
                                        )
                                    })))
                                    .child(quiet(c, move || {
                                        item.with_item(|x| match x.access.len() {
                                            0 => data.with(|p| p.labels.private.clone()),
                                            1 => "1 group".into(),
                                            n => format!("{n} groups"),
                                        })
                                    })),
                            )
                            .child(
                                col(6.0)
                                    .width(160.0)
                                    .flex_shrink(0.0)
                                    .child(
                                        row(8.0)
                                            .justify_content(Justify::Between)
                                            .child(show(
                                                move || state() != CorpusIndexState::Failed,
                                                move || {
                                                    quiet(c, move || {
                                                        item.with_item(|x| match (x.state, x.indexed_at) {
                                                            (CorpusIndexState::Indexing, _) => format!(
                                                                "{} {}%",
                                                                data.with(|p| p.labels.indexing.clone()),
                                                                x.progress.unwrap_or(0).min(100)
                                                            ),
                                                            (_, Some(at)) => format!(
                                                                "{} {}",
                                                                data.with(|p| p.labels.indexed.clone()),
                                                                super::ingest_parts::ago(now(), at)
                                                            ),
                                                            _ => data.with(|p| p.labels.never.clone()),
                                                        })
                                                    })
                                                    .named("corpus-manager-fresh")
                                                },
                                            ))
                                            .child(show(
                                                move || state() == CorpusIndexState::Failed,
                                                move || {
                                                    status_word(
                                                        c,
                                                        "corpus-manager-failed",
                                                        || (Icon::CircleX, Tone::Bad),
                                                        move || label(|l| l.failed.clone()),
                                                    )
                                                },
                                            ))
                                            .child(show(stale, move || {
                                                text_bound(move || label(|l| l.stale.clone()))
                                                    .named("corpus-manager-stale")
                                                    .text_size(12.0)
                                                    .font_weight(500)
                                                    .text_color(move || c.get().status.amber.fg)
                                            })),
                                    )
                                    .child(show(
                                        move || state() != CorpusIndexState::Failed,
                                        move || {
                                            let indexing = move || state() == CorpusIndexState::Indexing;
                                            let fraction = move || {
                                                if indexing() {
                                                    item.with_item(|x| {
                                                        f32::from(x.progress.unwrap_or(0).min(100)) / 100.0
                                                    })
                                                } else {
                                                    fresh().unwrap_or(0.0)
                                                }
                                            };
                                            let track = div()
                                                .height(4.0)
                                                .width(pct(100.0))
                                                .radius(999.0)
                                                .overflow(Overflow::Hidden)
                                                .background(move || c.get().fill)
                                                .child({
                                                    let f = div()
                                                        .width(pct(100.0))
                                                        .height(pct(100.0))
                                                        .radius(999.0)
                                                        .background(move || {
                                                            if indexing() {
                                                                c.get().accent
                                                            } else if fresh().unwrap_or(0.0) <= 0.15 {
                                                                c.get().status.amber.fg
                                                            } else {
                                                                c.get().fg_muted
                                                            }
                                                        })
                                                        .translate_x(move || Calc::fraction(fraction() - 1.0));
                                                    if crate::motion::reduced() {
                                                        f
                                                    } else {
                                                        f.transition(Properties::TRANSFORM).duration_ms(300.0)
                                                    }
                                                });
                                            // Reindex progress is a named progressbar; freshness is shown in words.
                                            track
                                                .role(move || {
                                                    if indexing() {
                                                        Role::ProgressIndicator
                                                    } else {
                                                        Role::GenericContainer
                                                    }
                                                })
                                                .aria_hidden(move || !indexing())
                                                .aria_label(move || {
                                                    indexing()
                                                        .then(|| item.with_item(|x| format!("Reindexing {}", x.name)))
                                                })
                                                .aria_value_range(move || {
                                                    ValueRange::default()
                                                        .min(0.0)
                                                        .max(100.0)
                                                        .now(Some(f64::from(fraction() * 100.0).round()))
                                                })
                                                .named("corpus-manager-bar")
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .width(96.0)
                                    .flex_shrink(0.0)
                                    .display(Display::Flex)
                                    .justify_content(Justify::End)
                                    .child(show(
                                        move || {
                                            data.with(|p| p.on_reindex.is_some())
                                                && state() != CorpusIndexState::Indexing
                                        },
                                        move || {
                                            let reindex_now = reindex_now.clone();
                                            let loud = move || stale() || state() == CorpusIndexState::Failed;
                                            gui::component::dynamic_view(loud, move |loud: &bool| {
                                                let reindex_now = reindex_now.clone();
                                                button(
                                                    if *loud {
                                                        ButtonVariant::Outline
                                                    } else {
                                                        ButtonVariant::Ghost
                                                    },
                                                    ButtonSize::Sm,
                                                )
                                                .child(glyph(Icon::RefreshCw, 14.0))
                                                .child(text_bound(move || label(|l| l.reindex.clone())))
                                                .into_div()
                                                .named("corpus-manager-reindex")
                                                .aria_label(move || {
                                                    Some(item.with_item(|x| {
                                                        format!("{} {}", label(|l| l.reindex.clone()), x.name)
                                                    }))
                                                })
                                                .unavailable(pending)
                                                .on_click(move |_| {
                                                    let (me, st) =
                                                        gui::untrack(|| item.with_item(|x| (x.id.clone(), x.state)));
                                                    if asked.with_untracked(|a| a.get(&me) == Some(&st)) {
                                                        return;
                                                    }
                                                    if let Some(f) = reindex_now() {
                                                        asked.update(|a| {
                                                            a.insert(me.clone(), st);
                                                        });
                                                        let _called = f.call(me);
                                                    }
                                                })
                                            })
                                        },
                                    )),
                            );
                        col(0.0)
                            .named("corpus-manager-row")
                            .role(Role::ListItem)
                            .border_bottom(1.0)
                            .border_color(move || c.get().border)
                            .child(head)
                            .child(show(
                                move || item.with_item(|x| x.state == CorpusIndexState::Failed && x.error.is_some()),
                                move || {
                                    quiet(c, move || item.with_item(|x| x.error.clone().unwrap_or_default()))
                                        .named("corpus-manager-error")
                                        .role(Role::Status)
                                        .aria_live(Live::Polite)
                                        .padding_x(16.0)
                                        .padding_bottom(12.0)
                                },
                            ))
                            .child(show(open, move || {
                                let access_now = access_now.clone();
                                editor(c, item, data, can_edit, group_of, access_now)
                            }))
                    },
                ))
        })
        .into_element()
    }
}

/// A collection's access list: each group with its level and Remove, then a select to add a group.
fn editor(
    c: ChatcnHandle,
    item: gui::component::Row<CorpusCollection, String>,
    data: Computed<CorpusManagerProps>,
    can_edit: impl Fn() -> bool + Copy + 'static,
    group_of: impl Fn(&str) -> Option<CorpusGroup> + Copy + 'static,
    access_now: AccessNow,
) -> gui::Div {
    // Every edit starts from the access the app passes now and reports the whole new list.
    let report = Rc::new(move |change: &dyn Fn(&mut Vec<CorpusGrant>)| {
        let (id, mut access) = gui::untrack(|| item.with_item(|x| (x.id.clone(), x.access.clone())));
        change(&mut access);
        if let Some(f) = access_now() {
            let _called = f.call((id, access));
        }
    });
    let add = report.clone();
    col(8.0)
        .named("corpus-manager-editor")
        .role(Role::Group)
        .aria_label(move || Some(item.with_item(|x| format!("Access to {}", x.name))))
        .padding_x(16.0)
        .padding_y(12.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().bg_subtle)
        .child(each(
            move || item.with_item(|x| x.access.clone()),
            |g| g.group.clone(),
            move |grant| {
                let report = report.clone();
                let gid = move || grant.with_item(|g| g.group.clone());
                let name = move || {
                    let g = gid();
                    group_of(&g).map_or(g, |x| x.name)
                };
                row(10.0)
                    .named("corpus-manager-grant")
                    .child(chip(c, move || monogram(&name()), 28.0))
                    .child(
                        col(0.0)
                            .flex_grow(1.0)
                            .child(text_bound(name).truncate(true))
                            .child(quiet(c, move || {
                                group_of(&gid()).and_then(|g| g.members).map_or_else(String::new, |n| {
                                    format!("{} {}", count(n), if n == 1 { "person" } else { "people" })
                                })
                            })),
                    )
                    .child(show(
                        move || !can_edit(),
                        move || {
                            quiet(c, move || grant.with_item(|g| g.level.label().to_owned()))
                                .named("corpus-manager-level-text")
                        },
                    ))
                    .child(show(can_edit, move || {
                        let set = report.clone();
                        let remove = report.clone();
                        row(4.0)
                            .child(
                                native_select(
                                    CorpusAccessLevel::ALL
                                        .into_iter()
                                        .map(|l| native_select_option(l.key(), l.label()))
                                        .collect::<Vec<_>>(),
                                )
                                .value(move || grant.with_item(|g| g.level.key().to_owned()))
                                .on_change(move |k: String| {
                                    let Some(level) = CorpusAccessLevel::from_key(&k) else {
                                        return;
                                    };
                                    let g = gui::untrack(gid);
                                    set(&|access: &mut Vec<CorpusGrant>| {
                                        for a in access.iter_mut().filter(|a| a.group == g) {
                                            a.level = level;
                                        }
                                    });
                                })
                                .class(move |d, chevron| {
                                    (
                                        d.named("corpus-manager-level")
                                            .aria_label(move || Some(format!("{}: Access", name())))
                                            .width(120.0),
                                        chevron,
                                    )
                                }),
                            )
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                    .child(glyph(Icon::X, 14.0))
                                    .into_div()
                                    .named("corpus-manager-remove")
                                    .hit_slop(6.0)
                                    .aria_label(move || Some(format!("Remove {}", name())))
                                    .on_click(move |_| {
                                        let g = gui::untrack(gid);
                                        remove(&|access: &mut Vec<CorpusGrant>| access.retain(|a| a.group != g));
                                    }),
                            )
                    }))
            },
        ))
        .child(show(
            move || {
                can_edit()
                    && data.with(|p| {
                        p.groups
                            .iter()
                            .any(|g| item.with_item(|x| !x.access.iter().any(|a| a.group == g.id)))
                    })
            },
            move || {
                let add = add.clone();
                native_select(move || {
                    let mut entries = vec![native_select_option("", &data.with(|p| p.labels.add_group.clone()))];
                    data.with(|p| {
                        for g in &p.groups {
                            if item.with_item(|x| !x.access.iter().any(|a| a.group == g.id)) {
                                entries.push(native_select_option(&g.id, &g.name));
                            }
                        }
                    });
                    entries
                })
                .value(String::new)
                .on_change(move |g: String| {
                    if g.is_empty() || gui::untrack(|| item.with_item(|x| x.access.iter().any(|a| a.group == g))) {
                        return;
                    }
                    add(&|access: &mut Vec<CorpusGrant>| {
                        access.push(CorpusGrant::new(g.clone(), CorpusAccessLevel::View))
                    });
                })
                .class(move |d, chevron| {
                    (
                        d.named("corpus-manager-add")
                            .aria_label(move || Some(data.with(|p| p.labels.add_group.clone())))
                            .width(240.0),
                        chevron,
                    )
                })
            },
        ))
        .child(show(
            move || item.with_item(|x| x.access.is_empty()) && !can_edit(),
            move || quiet(c, || "Private: no group can search it.".into()),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freshness_drains_over_the_window_and_monograms_take_two_initials() {
        let c = CorpusCollection::new("a", "A").indexed_at(Some(Duration::ZERO));
        assert_eq!(c.freshness(Duration::ZERO), Some(1.0));
        assert!(c.freshness(Duration::from_secs(7 * 86_400)) == Some(0.0));
        let half = c
            .clone()
            .stale_after_days(Some(2))
            .freshness(Duration::from_secs(86_400));
        assert!(half.is_some_and(|f| (f - 0.5).abs() < 1e-4));
        assert_eq!(CorpusCollection::new("b", "B").freshness(Duration::ZERO), None);
        assert_eq!(monogram("Rider research"), "RR");
        assert_eq!(monogram("ops"), "OP");
    }
}
