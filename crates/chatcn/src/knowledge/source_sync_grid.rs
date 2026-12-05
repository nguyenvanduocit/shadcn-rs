//! Connected knowledge sources as cards, sync status first: the items indexed, when each last synced, a sync in
//! flight in items, a failure in words with how to fix it, and Sync now when the app can resync.
//!
//! The syncs are the caller's: it passes one [`SyncSource`] per source with its state. Sync now is reported once per
//! source until that source's state changes (or it leaves the data), so a double press never queues two syncs.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, Icon, Live, Role, Signal, Track, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::ingest_parts::{Tone, bar, col, count, glyph, quiet, row, status_word, wide};
use crate::agents::parts::use_now;
use crate::theme::use_chatcn;

glyph! {
    /// Two bars: paused.
    pause, PAUSE => "pause", r#"<rect x="14" y="3" width="5" height="18" rx="1"/><rect x="5" y="3" width="5" height="18" rx="1"/>"#;
}

/// Where a source's sync is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SyncState {
    /// Up to date as of its last sync.
    #[default]
    Synced,
    /// A sync is running; `progress` counts the items done.
    Syncing,
    /// The last sync failed; `error` says why and how to fix it.
    Error,
    /// Syncing is paused.
    Paused,
    /// Connected, never synced yet.
    Never,
}

impl SyncState {
    /// The state in words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Synced => "Synced",
            Self::Syncing => "Syncing",
            Self::Error => "Sync failed",
            Self::Paused => "Paused",
            Self::Never => "Not synced yet",
        }
    }

    fn look(self) -> (Icon, Tone) {
        match self {
            Self::Synced => (Icon::Check, Tone::Good),
            Self::Syncing => (Icon::LoaderCircle, Tone::Plain),
            Self::Error => (Icon::CircleX, Tone::Bad),
            Self::Paused => (pause(), Tone::Plain),
            Self::Never => (Icon::CircleDashed, Tone::Plain),
        }
    }
}

/// One connected source.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SyncSource {
    /// Stable id.
    pub id: String,
    /// Its name (`Team drive`).
    pub name: String,
    /// What kind of source it is, in words (`Shared drive`).
    pub kind: String,
    /// Its icon or logo; a page when `None`.
    pub icon: Option<Icon>,
    /// Where its sync is.
    pub state: SyncState,
    /// Items indexed (the total while syncing).
    pub items: u64,
    /// Items done while syncing.
    pub progress: Option<u64>,
    /// When it last synced, on the clock `now` reads.
    pub last_sync_at: Option<Duration>,
    /// Why the sync failed and how to fix it.
    pub error: Option<String>,
}

impl SyncSource {
    /// A source with its id, name and kind, synced, with no items.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, kind: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: kind.into(),
            icon: None,
            state: SyncState::Synced,
            items: 0,
            progress: None,
            last_sync_at: None,
            error: None,
        }
    }
    setters!(
        icon: Option<Icon>, state: SyncState, items: u64, progress: Option<u64>, last_sync_at: Option<Duration>,
        error: Option<String>,
    );
}

/// The sources and what the app can do with them.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SourceSyncGridProps {
    /// The sources, in order.
    pub sources: Vec<SyncSource>,
    /// Fixes "now" for relative times (screenshots, tests); the clock, ticking each minute, when `None`.
    pub now: Option<Duration>,
    /// Cards per row.
    pub columns: usize,
    /// The grid's name.
    pub label: String,
    /// The line under a source that never synced.
    pub never_label: String,
    /// Sync a source now (its id); adds Sync now to every card not syncing.
    pub on_resync: Option<Callback<String>>,
}

impl Default for SourceSyncGridProps {
    fn default() -> Self {
        Self {
            sources: Vec::new(),
            now: None,
            columns: 3,
            label: "Sources".into(),
            never_label: "Connected, first sync queued".into(),
            on_resync: None,
        }
    }
}

impl SourceSyncGridProps {
    setters!(sources: Vec<SyncSource>, now: Option<Duration>, columns: usize, label: String, never_label: String);

    /// Sync a source now; adds Sync now to every card not syncing.
    #[must_use]
    pub fn on_resync(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_resync = Some(Callback::new(f));
        self
    }
}

/// The source sync grid.
#[must_use]
pub struct SourceSyncGrid {
    props: Value<SourceSyncGridProps>,
}

/// Show connected sources by sync status.
pub fn source_sync_grid<M>(props: impl IntoValue<SourceSyncGridProps, M>) -> SourceSyncGrid {
    SourceSyncGrid {
        props: props.into_value(),
    }
}

impl IntoElement for SourceSyncGrid {
    fn into_element(self) -> Element {
        let source = self.props;
        once::component(move || {
            let c = use_chatcn();
            let live = source.clone();
            let data = Computed::new(move || crate::read(&live));
            let clock = use_now(Duration::from_secs(60), move || data.with(|p| p.now.is_none()));
            let now = move || data.with(|p| p.now).unwrap_or_else(|| clock.get());
            // A press is reported once per source until its state changes or it leaves.
            let asked: Signal<HashMap<String, SyncState>> = Signal::new(HashMap::new());
            let _prune = gui::watch(
                move || data.with(|p| p.sources.iter().map(|s| (s.id.clone(), s.state)).collect::<Vec<_>>()),
                move |now, _| {
                    let keep: HashMap<&str, SyncState> = now.iter().map(|(id, s)| (id.as_str(), *s)).collect();
                    if asked.with_untracked(|a| a.iter().any(|(id, s)| keep.get(id.as_str()) != Some(s))) {
                        asked.update(|a| a.retain(|id, s| keep.get(id.as_str()) == Some(s)));
                    }
                },
            );
            let can_resync = move || data.with(|p| p.on_resync.is_some());
            // The handler the props hold at press time, never one captured at mount or kept in a `Computed`.
            let handler = source;
            let resync: Rc<dyn Fn() -> Option<Callback<String>>> =
                Rc::new(move || gui::untrack(|| crate::read(&handler).on_resync));
            div()
                .named("source-sync-grid")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| p.label.clone())))
                .display(Display::Grid)
                .grid_columns(move || gui::style::Tracks::repeat(data.with(|p| p.columns).clamp(1, 12), Track::Fr(1.0)))
                .gap(12.0)
                .width(pct(100.0))
                .child(each(
                    move || data.with(|p| p.sources.clone()),
                    |s| s.id.clone(),
                    move |card| {
                        let resync = resync.clone();
                        let state = move || card.with_item(|s| s.state);
                        let pending = move || card.with_item(|s| asked.with(|a| a.get(&s.id) == Some(&s.state)));
                        col(12.0)
                            .named("source-sync-card")
                            .role(Role::Article)
                            .aria_label(move || Some(card.with_item(|s| s.name.clone())))
                            .padding(14.0)
                            .radius(move || c.get().radius.lg)
                            .background(move || c.get().surface)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .text_color(move || c.get().fg)
                            .child(
                                row(10.0)
                                    .align_items(Align::Start)
                                    .child(
                                        div()
                                            .size(32.0)
                                            .flex_shrink(0.0)
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .justify_content(Justify::Center)
                                            .radius(move || c.get().radius.md)
                                            .background(move || c.get().fill)
                                            .text_color(move || c.get().fg_muted)
                                            .child(gui::component::dynamic_view(
                                                move || card.with_item(|s| s.icon.unwrap_or(Icon::FileText)),
                                                |g: &Icon| glyph(*g, 16.0),
                                            )),
                                    )
                                    .child(
                                        col(0.0)
                                            .flex_grow(1.0)
                                            .child(
                                                text_bound(move || card.with_item(|s| s.name.clone()))
                                                    .named("source-sync-name")
                                                    .text_size(14.0)
                                                    .font_weight(500)
                                                    .truncate(true),
                                            )
                                            .child(quiet(c, move || card.with_item(|s| s.kind.clone())).truncate(true)),
                                    )
                                    .child(show(
                                        move || can_resync() && state() != SyncState::Syncing,
                                        move || {
                                            let resync = resync.clone();
                                            button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                                .child(glyph(Icon::RefreshCw, 14.0))
                                                .into_div()
                                                .named("source-sync-resync")
                                                .flex_shrink(0.0)
                                                .hit_slop(8.0)
                                                .aria_label(move || {
                                                    Some(card.with_item(|s| format!("Sync {} now", s.name)))
                                                })
                                                .unavailable(pending)
                                                .on_click(move |_| {
                                                    let (id, st) = card.with_item(|s| (s.id.clone(), s.state));
                                                    if asked.with_untracked(|a| a.get(&id) == Some(&st)) {
                                                        return;
                                                    }
                                                    let Some(f) = resync() else {
                                                        return;
                                                    };
                                                    asked.update(|a| {
                                                        a.insert(id.clone(), st);
                                                    });
                                                    let _called = f.call(id);
                                                })
                                        },
                                    )),
                            )
                            .child(
                                row(8.0)
                                    .justify_content(Justify::Between)
                                    .align_items(Align::Baseline)
                                    .child(
                                        row(4.0)
                                            .align_items(Align::Baseline)
                                            .child(
                                                text_bound(move || card.with_item(|s| count(s.items)))
                                                    .named("source-sync-items")
                                                    .text_size(20.0)
                                                    .font_weight(600)
                                                    .tabular_nums(true),
                                            )
                                            .child(quiet(c, || "items".into())),
                                    )
                                    .child(
                                        status_word(
                                            c,
                                            "source-sync-state",
                                            move || state().look(),
                                            move || state().label().to_owned(),
                                        )
                                        .role(Role::Status)
                                        .aria_live(Live::Polite),
                                    ),
                            )
                            .child(show(
                                move || state() == SyncState::Syncing,
                                move || {
                                    let value = move || {
                                        card.with_item(|s| (wide(s.progress.unwrap_or(0).min(s.items)), wide(s.items)))
                                    };
                                    col(6.0)
                                        .child(bar(
                                            c,
                                            "source-sync-progress",
                                            move || card.with_item(|s| format!("Syncing {}", s.name)),
                                            value,
                                            300.0,
                                            || Tone::Plain,
                                        ))
                                        .child(
                                            quiet(c, move || {
                                                card.with_item(|s| {
                                                    format!(
                                                        "{} of {}",
                                                        count(s.progress.unwrap_or(0).min(s.items)),
                                                        count(s.items)
                                                    )
                                                })
                                            })
                                            .tabular_nums(true),
                                        )
                                },
                            ))
                            .child(show(
                                move || state() != SyncState::Syncing,
                                move || {
                                    quiet(c, move || {
                                        card.with_item(|s| match (s.state, &s.error, s.last_sync_at) {
                                            (SyncState::Error, Some(e), _) => e.clone(),
                                            (SyncState::Never, _, _) => data.with(|p| p.never_label.clone()),
                                            (_, _, Some(at)) => {
                                                format!("Last synced {}", super::ingest_parts::ago(now(), at))
                                            }
                                            _ => "Never synced".into(),
                                        })
                                    })
                                    .named("source-sync-detail")
                                },
                            ))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.sources.is_empty()),
                    move || quiet(c, || "No sources connected".into()).named("source-sync-empty"),
                ))
        })
        .into_element()
    }
}
