//! A channel log with agent posts, handoffs and work status.

use super::presence_stack::{CollabMember, action, avatar, column, muted, panel, rise, row, windowed};
use crate::agents::parts::Latest;
use crate::{motion, read};
use gui::component::once::component;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Role, div, text, text_bound};
use shadcn::ShimmerExt;

/// A channel post's delivery state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChannelPostStatus {
    /// The body is still arriving.
    Streaming,
    /// The post is complete.
    #[default]
    Done,
    /// The post failed.
    Error,
}
/// A message by a person or agent.
#[derive(Clone, Default, PartialEq)]
pub struct ChannelPost {
    /// Stable post id.
    pub id: String,
    /// The speaker.
    pub author: CollabMember,
    /// Optional timestamp.
    pub time: Option<String>,
    /// Message text.
    pub body: String,
    /// Delivery state.
    pub status: ChannelPostStatus,
    /// Error explanation.
    pub error: Option<String>,
    /// Retry action.
    pub on_retry: Option<Callback<()>>,
}
/// A transfer of responsibility in the log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelHandoff {
    /// Stable handoff id.
    pub id: String,
    /// Originating agent.
    pub from: CollabMember,
    /// Receiving agent.
    pub to: CollabMember,
    /// Why it was handed off.
    pub reason: Option<String>,
    /// Supplemental context.
    pub context: Option<String>,
    /// Awaiting the receiver.
    pub pending: bool,
}
/// A quiet line in the channel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelEvent {
    /// Stable event id.
    pub id: String,
    /// Event text.
    pub body: String,
}
/// One item in the log.
#[derive(Clone, PartialEq)]
pub enum ChannelItem {
    /// A message.
    Post(ChannelPost),
    /// A transfer between agents.
    Handoff(ChannelHandoff),
    /// An informational event.
    Event(ChannelEvent),
}
impl Default for ChannelItem {
    fn default() -> Self {
        Self::Event(ChannelEvent::default())
    }
}
impl ChannelItem {
    fn id(&self) -> &str {
        match self {
            Self::Post(p) => &p.id,
            Self::Handoff(h) => &h.id,
            Self::Event(e) => &e.id,
        }
    }
}
/// Current agent work.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelWorking {
    /// The agent doing the work.
    pub agent: CollabMember,
    /// Their current task.
    pub activity: String,
}
/// Channel controls and text.
#[derive(Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct AgentInChannelProps {
    /// Ordered channel items.
    pub items: Vec<ChannelItem>,
    /// Agents currently working.
    pub working: Vec<ChannelWorking>,
    /// Show a loading state.
    pub loading: bool,
    /// Labels for the log, agent tag, empty state, error, retry and transfer.
    pub labels: AgentInChannelLabels,
}
/// Translatable channel wording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentInChannelLabels {
    /// Log's accessible name.
    pub log: String,
    /// Agent tag.
    pub agent: String,
    /// Empty state.
    pub empty: String,
    /// Generic error.
    pub failed: String,
    /// Retry action.
    pub retry: String,
    /// Settled handoff verb.
    pub handed_off: String,
    /// Pending handoff verb.
    pub handing_off: String,
}
impl Default for AgentInChannelLabels {
    fn default() -> Self {
        Self {
            log: "Channel".into(),
            agent: "agent".into(),
            empty: "No posts yet".into(),
            failed: "Reply failed".into(),
            retry: "Retry".into(),
            handed_off: "handed off to".into(),
            handing_off: "is handing off to".into(),
        }
    }
}
impl AgentInChannelProps {
    setters!(items: Vec<ChannelItem>, working: Vec<ChannelWorking>, loading: bool, labels: AgentInChannelLabels);
}

/// Inline named mention for a channel post.
pub fn channel_mention(member: &CollabMember) -> Div {
    let c = crate::use_chatcn();
    row(0.0)
        .padding_x(4.0)
        .radius(move || c.get().radius.xs)
        .background(move || c.get().fill)
        .child(text(format!("@{}", member.name)))
}

fn item_row(
    data: Computed<AgentInChannelProps>,
    latest: Latest<AgentInChannelProps>,
    item: Computed<ChannelItem>,
) -> Div {
    let retry = crate::evals::scores_parts::OnePress::new(|| ());
    let author = move || {
        item.with(|v| {
            if let ChannelItem::Post(p) = v {
                p.author.clone()
            } else {
                CollabMember::default()
            }
        })
    };
    let group_head = move || {
        data.with(|cfg| item.with(|item| {
        let ChannelItem::Post(p) = item else { return false; };
        let Some(i) = cfg.items.iter().position(|v| v.id() == p.id) else { return true; };
        !matches!(i.checked_sub(1).and_then(|i| cfg.items.get(i)), Some(ChannelItem::Post(last)) if last.author.id == p.author.id)
    }))
    };
    column(4.0).padding_y(5.0).animation(rise(0.2, 4.0)).child(dynamic_view(
        move || {
            item.with(|v| match v {
                ChannelItem::Post(_) => 0_u8,
                ChannelItem::Handoff(_) => 1,
                ChannelItem::Event(_) => 2,
            })
        },
        move |kind| match *kind {
            0 => column(4.0)
                .named("agent-in-channel-post")
                .child(show(group_head, move || {
                    row(8.0)
                        .child(avatar(author, 28.0))
                        .child(text_bound(move || author().name).font_weight(600))
                        .child(muted(move || {
                            if author().agent {
                                data.with(|p| p.labels.agent.clone())
                            } else {
                                String::new()
                            }
                        }))
                        .child(muted(move || {
                            item.with(|v| {
                                if let ChannelItem::Post(p) = v {
                                    p.time.clone().unwrap_or_default()
                                } else {
                                    String::new()
                                }
                            })
                        }))
                }))
                .child(
                    text_bound(move || {
                        item.with(|v| {
                            if let ChannelItem::Post(p) = v {
                                format!(
                                    "{}{}",
                                    p.body,
                                    if p.status == ChannelPostStatus::Streaming {
                                        " ▏"
                                    } else {
                                        ""
                                    }
                                )
                            } else {
                                String::new()
                            }
                        })
                    })
                    .padding_left(36.0),
                )
                .child(show(
                    move || item.with(|v| matches!(v, ChannelItem::Post(p) if p.status == ChannelPostStatus::Error)),
                    move || {
                        row(8.0)
                            .role(Role::Alert)
                            .child(muted(move || {
                                item.with(|v| {
                                    if let ChannelItem::Post(p) = v {
                                        p.error
                                            .clone()
                                            .unwrap_or_else(|| data.with(|p| p.labels.failed.clone()))
                                    } else {
                                        String::new()
                                    }
                                })
                            }))
                            .child(show(
                                move || item.with(|v| matches!(v, ChannelItem::Post(p) if p.on_retry.is_some())),
                                move || {
                                    action(
                                        "agent-in-channel-retry",
                                        move || data.with(|p| p.labels.retry.clone()),
                                        || false,
                                        move || {
                                            let id = item.with_untracked(|v| v.id().to_owned());
                                            let handler = latest.now(|p| {
                                                p.items.iter().rev().find(|v| v.id() == id).and_then(|v| match v {
                                                    ChannelItem::Post(p) if p.status == ChannelPostStatus::Error => {
                                                        p.on_retry.clone()
                                                    }
                                                    _ => None,
                                                })
                                            });
                                            if let Some(cb) = handler {
                                                retry.run(|| {
                                                    cb.call(());
                                                });
                                            }
                                        },
                                    )
                                },
                            ))
                    },
                )),
            1 => row(8.0)
                .named("agent-in-channel-handoff")
                .child(dynamic_view(
                    move || item.with(|v| matches!(v, ChannelItem::Handoff(h) if h.pending)),
                    move |pending| {
                        text(if *pending { "┊┄↳" } else { "╰─↳" })
                            .aria_hidden(true)
                            .when(*pending && !motion::reduced(), |mark| mark.shimmer(motion::shimmer()))
                    },
                ))
                .child(muted(move || {
                    item.with(|v| {
                        if let ChannelItem::Handoff(h) = v {
                            let verb = data.with(|p| {
                                if h.pending {
                                    p.labels.handing_off.clone()
                                } else {
                                    p.labels.handed_off.clone()
                                }
                            });
                            format!(
                                "{} {verb} {}{}{}",
                                h.from.name,
                                h.to.name,
                                h.reason.as_ref().map_or(String::new(), |s| format!(" · {s}")),
                                h.context.as_ref().map_or(String::new(), |s| format!(" · {s}"))
                            )
                        } else {
                            String::new()
                        }
                    })
                })),
            _ => div().padding_left(36.0).child(muted(move || {
                item.with(|v| {
                    if let ChannelItem::Event(e) = v {
                        e.body.clone()
                    } else {
                        String::new()
                    }
                })
            })),
        },
    ))
}

/// A channel log that can update existing messages under a stable id.
pub fn agent_in_channel<M>(props: impl IntoValue<AgentInChannelProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let items = Computed::new(move || data.with(|p| if p.loading { Vec::new() } else { p.items.clone() }));
        panel()
            .role(Role::Log)
            .named("agent-in-channel")
            .aria_live(gui::Live::Polite)
            .aria_label(move || Some(data.with(|p| p.labels.log.clone())))
            .child(show(move || data.with(|p| p.loading), || shadcn::spinner().size(16.0)))
            .child(show(
                move || data.with(|p| !p.loading && p.items.is_empty()),
                move || muted(move || data.with(|p| p.labels.empty.clone())),
            ))
            .child(windowed(items, ChannelItem::id, 60.0, 420.0, move |item| {
                item_row(data, latest, item)
            }))
            .child(each(
                move || data.with(|p| p.working.clone()),
                |w| w.agent.id.clone(),
                move |w| {
                    row(8.0)
                        .child(avatar(move || w.with_item(|w| w.agent.clone()), 16.0))
                        .child(
                            muted(move || w.with_item(|w| format!("{} · {}", w.agent.name, w.activity)))
                                .when(!motion::reduced(), |line| line.shimmer(motion::shimmer())),
                        )
                },
            ))
    })
    .into_element()
}
