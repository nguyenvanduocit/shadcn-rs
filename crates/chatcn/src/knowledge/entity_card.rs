//! One entity at a glance: mentions over time, the documents that cite it most and what it connects to.
//!
//! The mention strip is a slider: pointing at a bar or arrowing through them reads that period in the header (a
//! polite live region), with no tooltip over the chart; Home and End go to the ends, and the arrows mirror in a
//! right to left layout. The peak is drawn in ink and named under the axis. Linked documents rank by how often
//! they mention the entity, with a small bar; related entities read as a phrase (runs from Alcântara depot). Only
//! colour moves: the pointed bar turns accent and the rest step back over 150 ms.

use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, KeyEvent, Live, Role, Signal, ValueRange, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::data::group_number;
use crate::data::parts::{Walk, fl, px32, slot};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A period of the mention series.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EntityPeriod {
    /// Its label (`Jun`).
    pub label: String,
    /// Mentions in it.
    pub count: u64,
}

impl EntityPeriod {
    /// A period and its count.
    #[must_use]
    pub fn new(label: impl Into<String>, count: u64) -> Self {
        Self {
            label: label.into(),
            count,
        }
    }
}

/// The entity.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EntityCardData {
    /// Its name.
    pub name: String,
    /// Its type (`Product`, `Place`, `Person`).
    pub kind: String,
    /// What it is.
    pub summary: Option<String>,
    /// Other names it goes by.
    pub aliases: Vec<String>,
    /// Mentions per period, oldest first.
    pub mentions: Vec<EntityPeriod>,
}

impl EntityCardData {
    /// An entity of a type.
    #[must_use]
    pub fn new(name: impl Into<String>, kind: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: kind.into(),
            ..Self::default()
        }
    }
    setters!(summary: Option<String>, aliases: Vec<String>, mentions: Vec<EntityPeriod>);
}

/// A document that mentions the entity.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EntityDocument {
    /// Unique id.
    pub id: String,
    /// Title.
    pub title: String,
    /// Where it lives.
    pub source: Option<String>,
    /// How often it mentions the entity.
    pub mentions: u64,
    /// When it last changed, on the clock `now` is read from.
    pub last_at: Option<Duration>,
}

impl EntityDocument {
    /// A document and its mention count.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, mentions: u64) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            source: None,
            mentions,
            last_at: None,
        }
    }
    setters!(source: Option<String>, last_at: Option<Duration>);
}

/// An entity it connects to.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EntityRelated {
    /// Unique id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its type, for the icon.
    pub kind: Option<String>,
    /// How it relates, read before its name (`runs from`).
    pub relation: String,
}

impl EntityRelated {
    /// A related entity and the relation.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, relation: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: None,
            relation: relation.into(),
        }
    }
    setters!(kind: Option<String>);
}

/// The request's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EntityCardStatus {
    /// Loaded.
    #[default]
    Ready,
    /// Loading.
    Loading,
    /// Failed.
    Error,
}

/// Every string.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EntityCardLabels {
    /// After a mention count.
    pub mentions: String,
    /// After a count of one.
    pub mention: String,
    /// Before the peak period.
    pub peak: String,
    /// The strip's name, before the summary.
    pub strip: String,
    /// No mentions yet.
    pub no_mentions: String,
    /// The documents heading.
    pub documents: String,
    /// The related heading.
    pub related: String,
    /// The show more button, before the count.
    pub show_more: String,
    /// The show fewer button.
    pub show_fewer: String,
    /// After the alias count.
    pub aliases: String,
    /// The retry button.
    pub retry: String,
    /// While loading.
    pub loading: String,
}

impl Default for EntityCardLabels {
    fn default() -> Self {
        Self {
            mentions: "mentions".into(),
            mention: "mention".into(),
            peak: "Peak".into(),
            strip: "Mentions by period".into(),
            no_mentions: "No mentions yet".into(),
            documents: "Linked documents".into(),
            related: "Related".into(),
            show_more: "Show".into(),
            show_fewer: "Show fewer".into(),
            aliases: "aliases".into(),
            retry: "Retry".into(),
            loading: "Loading the entity".into(),
        }
    }
}

impl EntityCardLabels {
    fn count(&self, n: u64) -> String {
        format!(
            "{} {}",
            group_number(fl_u64(n), 0),
            if n == 1 { &self.mention } else { &self.mentions }
        )
    }
}

fn fl_u64(n: u64) -> f64 {
    u32::try_from(n).map_or_else(|_| f64::from(u32::MAX), f64::from)
}

/// The entity, its documents and its neighbours.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EntityCardProps {
    /// The entity.
    pub entity: EntityCardData,
    /// Documents that mention it.
    pub documents: Vec<EntityDocument>,
    /// Entities it connects to.
    pub related: Vec<EntityRelated>,
    /// Documents shown before Show more.
    pub document_limit: usize,
    /// The request's state.
    pub status: EntityCardStatus,
    /// What failed.
    pub error: Option<String>,
    /// Now, on the clock [`EntityDocument::last_at`] is read from; no relative times without it.
    pub now: Option<Duration>,
    /// Every string.
    pub labels: EntityCardLabels,
}

impl Default for EntityCardProps {
    fn default() -> Self {
        Self {
            entity: EntityCardData::default(),
            documents: Vec::new(),
            related: Vec::new(),
            document_limit: 4,
            status: EntityCardStatus::Ready,
            error: None,
            now: None,
            labels: EntityCardLabels::default(),
        }
    }
}

impl EntityCardProps {
    setters!(
        entity: EntityCardData, documents: Vec<EntityDocument>, related: Vec<EntityRelated>, document_limit: usize,
        status: EntityCardStatus, error: Option<String>, now: Option<Duration>, labels: EntityCardLabels,
    );

    fn total(&self) -> u64 {
        self.entity
            .mentions
            .iter()
            .map(|p| p.count)
            .fold(0, u64::saturating_add)
    }
    /// The first period with the most mentions, when any has one.
    fn peak(&self) -> Option<usize> {
        let max = self.entity.mentions.iter().map(|p| p.count).max().filter(|m| *m > 0)?;
        self.entity.mentions.iter().position(|p| p.count == max)
    }
    fn ranked(&self) -> Vec<EntityDocument> {
        let mut d = self.documents.clone();
        d.sort_by_key(|a| std::cmp::Reverse(a.mentions));
        d
    }
    fn headline(&self) -> String {
        let docs = self.documents.len();
        format!(
            "{} in {docs} {}",
            self.labels.count(self.total()),
            if docs == 1 { "document" } else { "documents" }
        )
    }
    fn period(&self, i: usize) -> Option<String> {
        self.entity
            .mentions
            .get(i)
            .map(|p| format!("{}: {}", p.label, self.labels.count(p.count)))
    }
}

/// An entity card; see [`entity_card`].
#[must_use]
pub struct EntityCard {
    props: Value<EntityCardProps>,
    on_open_document: Option<Callback<String>>,
    on_select_entity: Option<Callback<String>>,
    on_retry: Option<Callback<()>>,
}

/// One entity at a glance.
pub fn entity_card<M>(props: impl IntoValue<EntityCardProps, M>) -> EntityCard {
    EntityCard {
        props: props.into_value(),
        on_open_document: None,
        on_select_entity: None,
        on_retry: None,
    }
}

impl EntityCard {
    /// Document rows become buttons that open the document.
    pub fn on_open_document(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_document = Some(Callback::new(f));
        self
    }
    /// Related entities become buttons that select the entity.
    pub fn on_select_entity(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_select_entity = Some(Callback::new(f));
        self
    }
    /// Retry a failed load.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

fn heading(c: ChatcnHandle, data: Computed<EntityCardProps>, f: fn(&EntityCardLabels) -> String) -> gui::Text {
    text_bound(move || data.with(|p| f(&p.labels)))
        .role(Role::Heading)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || c.get().fg_subtle)
}

impl IntoElement for EntityCard {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let c = use_chatcn();
            let status = Computed::new(move || data.with(|p| p.status));
            let retry = self.on_retry;
            let can_retry = retry.is_some();
            let (open_doc, select) = (self.on_open_document, self.on_select_entity);
            div()
                .named("entity-card")
                .role(Role::Article)
                .aria_label(move || Some(data.with(|p| p.entity.name.clone())))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(16.0)
                .padding(20.0)
                .width(pct(100.0))
                .max_width(448.0)
                .background(move || c.get().card)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.xl)
                .child(show(
                    move || status.get() == EntityCardStatus::Loading,
                    move || {
                        div()
                            .named("entity-card-loading")
                            .role(Role::Status)
                            .aria_label(move || Some(data.with(|p| p.labels.loading.clone())))
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(10.0)
                            .child(shadcn::skeleton().height(20.0).width(pct(60.0)))
                            .child(shadcn::skeleton().height(14.0).width(pct(90.0)))
                            .child(shadcn::skeleton().height(64.0).width(pct(100.0)))
                    },
                ))
                .child(show(
                    move || status.get() == EntityCardStatus::Error,
                    move || {
                        let retry = retry.clone();
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .icon_size(14.0)
                            .child(
                                icon(Icon::CircleAlert)
                                    .aria_hidden(true)
                                    .text_color(move || c.get().status.red.fg),
                            )
                            .child(
                                text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                                    .named("entity-card-error")
                                    .role(Role::Status)
                                    .flex_grow(1.0)
                                    .text_size(13.0),
                            )
                            .child(show(
                                move || can_retry,
                                move || {
                                    let retry = retry.clone();
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .named("entity-card-retry")
                                        .child(text_bound(move || data.with(|p| p.labels.retry.clone())))
                                        .on_click(move |_| {
                                            if let Some(retry) = &retry {
                                                let _called = retry.call(());
                                            }
                                        })
                                },
                            ))
                    },
                ))
                .child(show(
                    move || status.get() == EntityCardStatus::Ready,
                    move || {
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(16.0)
                            .child(head(c, data))
                            .child(strip(c, data))
                            .child(documents(c, data, open_doc.clone()))
                            .child(related(c, data, select.clone()))
                    },
                ))
                .into_element()
        })
        .into_element()
    }
}

fn kind_icon(kind: &str) -> Icon {
    match kind.to_lowercase().as_str() {
        "place" | "location" | "depot" => Icon::Map,
        "person" | "people" => Icon::User,
        "organization" | "org" | "team" | "company" => Icon::House,
        "document" | "file" => Icon::FileText,
        "topic" | "tag" => Icon::Tag,
        _ => Icon::Layers,
    }
}

fn head(c: ChatcnHandle, data: Computed<EntityCardProps>) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .icon_size(13.0)
                .text_color(move || c.get().fg_muted)
                .child(gui::component::dynamic_view(
                    move || data.with(|p| kind_icon(&p.entity.kind)),
                    |i: &Icon| icon(*i).aria_hidden(true).into_element(),
                ))
                .child(
                    text_bound(move || data.with(|p| p.entity.kind.clone()))
                        .text_size(12.0)
                        .font_weight(500),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| match p.entity.aliases.len() {
                            0 => String::new(),
                            n => format!("/ {n} {}", p.labels.aliases),
                        })
                    })
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(
            text_bound(move || data.with(|p| p.entity.name.clone()))
                .named("entity-card-name")
                .role(Role::Heading)
                .text_size(18.0)
                .font_weight(600),
        )
        .child(
            text_bound(move || data.with(|p| p.entity.summary.clone().unwrap_or_default()))
                .text_size(14.0)
                .line_height(20.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            text_bound(move || data.with(|p| p.entity.aliases.join(" · ")))
                .named("entity-card-aliases")
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle),
        )
}

fn strip(c: ChatcnHandle, data: Computed<EntityCardProps>) -> Div {
    let walk = Walk::new();
    let width = Signal::new(0.0_f32);
    let i = Interaction::new();
    let n = move || data.with(|p| p.entity.mentions.len());
    // A period kept by its label, so new data with the same periods keeps it (at its new place), and one that is
    // gone clears it. The walker moves by index; its label is remembered each time it moves.
    let kept_label: Signal<Option<String>> = Signal::new(None);
    let _remember = gui::watch(
        move || walk.active.get(),
        move |a, _| {
            let label = a.and_then(|i| data.with_untracked(|p| p.entity.mentions.get(i).map(|m| m.label.clone())));
            if kept_label.get_untracked() != label {
                kept_label.set(label);
            }
        },
    );
    let _follow = gui::watch(
        move || data.with(|p| p.entity.mentions.iter().map(|m| m.label.clone()).collect::<Vec<_>>()),
        move |labels, _| {
            let at = kept_label
                .get_untracked()
                .and_then(|l| labels.iter().position(|x| *x == l));
            if walk.active.get_untracked() != at {
                walk.active.set(at);
            }
        },
    );
    let direction = ::primitives::direction::use_direction(None);
    let rtl = move || direction.get() == Direction::Rtl;
    let keys = move |ev: &KeyEvent| {
        use gui::{Key, NamedKey};
        let len = n();
        let from = data.with_untracked(EntityCardProps::peak).unwrap_or_default();
        // Mirrored in right to left: ArrowLeft steps forward.
        if rtl() {
            let flip = match ev.key {
                Key::Named(NamedKey::ArrowLeft) => Some(1_isize),
                Key::Named(NamedKey::ArrowRight) => Some(-1),
                _ => None,
            };
            if let Some(d) = flip {
                let cur = walk.active.get_untracked().unwrap_or(from);
                walk.active
                    .set(Some(cur.saturating_add_signed(d).min(len.saturating_sub(1))));
                return true;
            }
        }
        walk.key(ev, len, from)
    };
    let max = Computed::new(move || data.with(|p| p.entity.mentions.iter().map(|x| x.count).max().unwrap_or(0)));
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            text_bound(move || {
                let a = walk.active.get();
                data.with(|p| a.and_then(|a| p.period(a)).unwrap_or_else(|| p.headline()))
            })
            .named("entity-card-readout")
            .role(Role::Status)
            .aria_live(Live::Polite)
            .text_size(13.0)
            .tabular_nums(true)
            .text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || data.with(|p| p.total() == 0),
            move || {
                div()
                    .named("entity-card-no-mentions")
                    .height(64.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.md)
                    .child(
                        text_bound(move || data.with(|p| p.labels.no_mentions.clone()))
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| p.total() > 0),
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(6.0)
                    .child(
                        div()
                            .named("entity-card-strip")
                            .interaction(i)
                            .role(Role::Slider)
                            .focusable()
                            .aria_label(move || {
                                data.with(|p| {
                                    let peak = p
                                        .peak()
                                        .and_then(|k| p.entity.mentions.get(k))
                                        .map(|x| format!(", {} {}", p.labels.peak.to_lowercase(), x.label))
                                        .unwrap_or_default();
                                    Some(format!("{}: {}{peak}", p.labels.strip, p.headline()))
                                })
                            })
                            .aria_value_range(move || {
                                let a = walk.active.get();
                                data.with(|p| {
                                    let at = a.or_else(|| p.peak()).unwrap_or_default();
                                    ValueRange::default()
                                        .now(Some(fl(at.saturating_add(1))))
                                        .min(1.0)
                                        .max(fl(p.entity.mentions.len().max(1)))
                                        .text(p.period(at))
                                })
                            })
                            .display(Display::Flex)
                            .align_items(Align::End)
                            .gap(3.0)
                            .height(64.0)
                            .radius(move || c.get().radius.xs)
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_measured(move |gui::Placed { bounds: b, .. }| {
                                if (width.get_untracked() - b.width).abs() > 0.5 {
                                    width.set(b.width);
                                }
                            })
                            .on_pointer_move(move |e| {
                                let x = e.x - e.bounds.x;
                                let k = slot(x, width.get_untracked(), n());
                                let k = if rtl() {
                                    k.map(|k| n().saturating_sub(1).saturating_sub(k))
                                } else {
                                    k
                                };
                                if walk.active.get_untracked() != k {
                                    walk.active.set(k);
                                }
                            })
                            .on_hover(move |inside| {
                                if !inside {
                                    walk.active.set(None);
                                }
                            })
                            .on_key_down(move |ev| keys(ev))
                            .child(each(
                                move || data.with(|p| (0..p.entity.mentions.len()).collect::<Vec<usize>>()),
                                |k| *k,
                                move |row| {
                                    let k = row.key();
                                    let h = move || {
                                        let m = max.get();
                                        let v = data.with(|p| p.entity.mentions.get(k).map_or(0, |x| x.count));
                                        if m == 0 {
                                            0.0
                                        } else {
                                            (px32(fl_u64(v) / fl_u64(m)) * 64.0).max(3.0)
                                        }
                                    };
                                    div()
                                        .named("entity-card-bar")
                                        .aria_hidden(true)
                                        .flex_grow(1.0)
                                        .flex_basis(0.0)
                                        .height(h)
                                        .radius(2.0)
                                        .background(move || {
                                            let t = c.get();
                                            let a = walk.active.get();
                                            let peak = data.with(EntityCardProps::peak) == Some(k);
                                            Some(match a {
                                                Some(a) if a == k => t.accent,
                                                Some(_) => t.fill_active,
                                                None if peak => t.fg,
                                                None => t.fg_faint,
                                            })
                                        })
                                        .transition(Properties::COLORS)
                                        .duration_ms(crate::motion::FAST * 1000.0)
                                },
                            )),
                    )
                    .child(div().display(Display::Flex).gap(3.0).aria_hidden(true).child(each(
                        move || data.with(|p| (0..p.entity.mentions.len()).collect::<Vec<usize>>()),
                        |k| *k,
                        move |row| {
                            let k = row.key();
                            div()
                                .flex_grow(1.0)
                                .flex_basis(0.0)
                                .min_width(0.0)
                                .display(Display::Flex)
                                .justify_content(Justify::Center)
                                .child(
                                    text_bound(move || {
                                        data.with(|p| {
                                            let last = p.entity.mentions.len().saturating_sub(1);
                                            let label =
                                                p.entity.mentions.get(k).map(|x| x.label.clone()).unwrap_or_default();
                                            if p.peak() == Some(k) {
                                                format!("{} {label}", p.labels.peak)
                                            } else if k == 0 || k == last {
                                                label
                                            } else {
                                                String::new()
                                            }
                                        })
                                    })
                                    .nowrap(true)
                                    .text_size(11.0)
                                    .text_color(move || c.get().fg_subtle),
                                )
                        },
                    )))
            },
        ))
}

fn documents(c: ChatcnHandle, data: Computed<EntityCardProps>, open: Option<Callback<String>>) -> Div {
    let more = Signal::new(false);
    let has_open = open.is_some();
    let hidden = Computed::new(move || data.with(|p| p.documents.len().saturating_sub(p.document_limit)));
    let max = Computed::new(move || data.with(|p| p.documents.iter().map(|d| d.mentions).max().unwrap_or(0)));
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(heading(c, data, |l| l.documents.clone()))
        .child(each(
            move || {
                let all = more.get();
                data.with(|p| {
                    let r = p.ranked();
                    if all {
                        r
                    } else {
                        r.into_iter().take(p.document_limit).collect()
                    }
                })
            },
            |d| d.id.clone(),
            move |row| {
                let open = open.clone();
                let i = Interaction::new();
                let d = div()
                    .named("entity-card-document")
                    .interaction(i)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(10.0)
                    .padding_y(6.0)
                    .icon_size(14.0)
                    .radius(move || c.get().radius.sm)
                    .child(
                        icon(Icon::FileText)
                            .aria_hidden(true)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .child(text_bound(move || row.with_item(|d| d.title.clone())).text_size(13.0))
                            .child(
                                text_bound(move || {
                                    let now = data.with(|p| p.now);
                                    row.with_item(|d| {
                                        let when = match (now, d.last_at) {
                                            (Some(n), Some(a)) => Some(crate::agents::format_ago(n.saturating_sub(a))),
                                            _ => None,
                                        };
                                        [d.source.clone(), when]
                                            .into_iter()
                                            .flatten()
                                            .collect::<Vec<_>>()
                                            .join(" · ")
                                    })
                                })
                                .text_size(11.0)
                                .text_color(move || c.get().fg_subtle),
                            ),
                    )
                    .child(
                        div()
                            .aria_hidden(true)
                            .width(40.0)
                            .height(3.0)
                            .flex_shrink(0.0)
                            .radius(1.5)
                            .background(move || Some(c.get().fill_active))
                            .child(
                                div()
                                    .height(3.0)
                                    .radius(1.5)
                                    .width(move || {
                                        let m = max.get();
                                        let v = row.with_item(|d| d.mentions);
                                        px(if m == 0 {
                                            0.0
                                        } else {
                                            px32(fl_u64(v) / fl_u64(m)) * 40.0
                                        })
                                    })
                                    .background(move || Some(c.get().fg_muted)),
                            ),
                    )
                    .child(
                        text_bound(move || row.with_item(|d| group_number(fl_u64(d.mentions), 0)))
                            .named("entity-card-document-count")
                            .aria_label(move || data.with(|p| Some(row.with_item(|d| p.labels.count(d.mentions)))))
                            .width(28.0)
                            .text_align(TextAlign::Right)
                            .text_size(12.0)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_muted),
                    );
                if !has_open {
                    return d;
                }
                d.role(Role::Button)
                    .focusable()
                    .aria_label(move || Some(row.with_item(|d| d.title.clone())))
                    .aria_description(move || data.with(|p| row.with_item(|d| p.labels.count(d.mentions))))
                    .cursor(Cursor::Pointer)
                    .background(move || i.hovered().then(|| c.get().fill_hover))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| {
                        if let Some(open) = &open {
                            let _called = open.call(row.key());
                        }
                    })
            },
        ))
        .child(show(
            move || hidden.get() > 0,
            move || {
                let i = Interaction::new();
                div()
                    .named("entity-card-more")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_expanded(move || Some(more.get()))
                    .align_self(Align::Start)
                    .radius(move || c.get().radius.xs)
                    .cursor(Cursor::Pointer)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| more.set(!more.get_untracked()))
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                if more.get() {
                                    p.labels.show_fewer.clone()
                                } else {
                                    format!("{} {} more", p.labels.show_more, hidden.get())
                                }
                            })
                        })
                        .text_size(12.0)
                        .font_weight(500)
                        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted }),
                    )
            },
        ))
}

fn related(c: ChatcnHandle, data: Computed<EntityCardProps>, select: Option<Callback<String>>) -> impl IntoElement {
    let has_select = select.is_some();
    show(
        move || data.with(|p| !p.related.is_empty()),
        move || {
            let select = select.clone();
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(heading(c, data, |l| l.related.clone()))
                .child(div().display(Display::Flex).flex_wrap(true).gap(6.0).child(each(
                    move || data.with(|p| p.related.clone()),
                    |r| r.id.clone(),
                    move |row| {
                        let select = select.clone();
                        let i = Interaction::new();
                        let chip = div()
                            .named("entity-card-related")
                            .interaction(i)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .height(32.0)
                            .padding_x(10.0)
                            .radius(16.0)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .icon_size(13.0)
                            .child(gui::component::dynamic_view(
                                move || row.with_item(|r| kind_icon(r.kind.as_deref().unwrap_or_default())),
                                move |ic: &Icon| {
                                    icon(*ic)
                                        .aria_hidden(true)
                                        .text_color(move || c.get().fg_subtle)
                                        .into_element()
                                },
                            ))
                            .child(
                                text_bound(move || row.with_item(|r| r.relation.clone()))
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle),
                            )
                            .child(
                                text_bound(move || row.with_item(|r| r.name.clone()))
                                    .text_size(13.0)
                                    .font_weight(500),
                            );
                        if !has_select {
                            return chip
                                .role(Role::Note)
                                .aria_label(move || Some(row.with_item(|r| format!("{} {}", r.relation, r.name))));
                        }
                        chip.role(Role::Button)
                            .focusable()
                            .aria_label(move || Some(row.with_item(|r| format!("{} {}", r.relation, r.name))))
                            .cursor(Cursor::Pointer)
                            .background(move || i.hovered().then(|| c.get().fill_hover))
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| {
                                if let Some(select) = &select {
                                    let _called = select.call(row.key());
                                }
                            })
                    },
                )))
        },
    )
}
