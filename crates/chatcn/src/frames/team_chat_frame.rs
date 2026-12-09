//! Team channel mockup with a windowed, grouped transcript.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, ListState, Role, Signal, text, text_bound};
/// Current channel metadata.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TeamFrameChannel {
    /// Channel id.
    pub id: String,
    /// Channel title.
    pub name: String,
    /// Topic.
    pub topic: String,
    /// Membership count.
    pub members: usize,
    /// Private channel.
    pub private: bool,
    /// Unread count.
    pub unread: usize,
}
/// Delivery status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TeamFrameStatus {
    /// Complete.
    #[default]
    Done,
    /// Still arriving.
    Streaming,
    /// Failed to send.
    Error,
}
/// Visible reaction and count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TeamFrameReaction {
    /// Reaction glyph or label.
    pub label: String,
    /// Number of reactions.
    pub count: usize,
}
/// A channel message or agent reply.
#[derive(Clone, Default, PartialEq)]
pub struct TeamFrameMessage {
    /// Stable message id.
    pub id: String,
    /// Stable author id.
    pub author_id: String,
    /// Author display name.
    pub author: String,
    /// Avatar initials.
    pub initials: String,
    /// Whether the author is an agent.
    pub agent: bool,
    /// Display timestamp.
    pub time: String,
    /// Text body.
    pub body: String,
    /// Reactions.
    pub reactions: Vec<TeamFrameReaction>,
    /// Reply count.
    pub replies: usize,
    /// Status.
    pub status: TeamFrameStatus,
    /// Failure explanation.
    pub error: Option<String>,
    /// Retry action.
    pub on_retry: Option<Callback<()>>,
}
/// Configuration for TeamChatFrame.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TeamChatFrameProps {
    /// The channel.
    pub channel: TeamFrameChannel,
    /// The messages.
    pub messages: Vec<TeamFrameMessage>,
    /// The channels.
    pub channels: Vec<TeamFrameChannel>,
    /// The active channel.
    pub active_channel: Option<String>,
    /// The on channel change.
    pub on_channel_change: Option<Callback<String>>,
    /// The workspace.
    pub workspace: String,
    /// The replying.
    pub replying: Option<String>,
    /// The composer.
    pub composer: Option<String>,
    /// The on send.
    pub on_send: Option<Callback<String>>,
    /// The width.
    pub width: Length,
    /// The height.
    pub height: Length,
}
impl Default for TeamChatFrameProps {
    fn default() -> Self {
        Self {
            channel: Default::default(),
            messages: Default::default(),
            channels: Default::default(),
            active_channel: Default::default(),
            on_channel_change: Default::default(),
            workspace: "Workspace".into(),
            replying: Default::default(),
            composer: Some("Message this channel…".into()),
            on_send: Default::default(),
            width: Length::Fraction(1.0),
            height: Length::Px(520.0),
        }
    }
}
impl TeamChatFrameProps {
    setters!(channel: TeamFrameChannel, messages: Vec<TeamFrameMessage>, channels: Vec<TeamFrameChannel>, active_channel: Option<String>, on_channel_change: Option<Callback<String>>, workspace: String, replying: Option<String>, composer: Option<String>, on_send: Option<Callback<String>>, width: Length, height: Length);
}

/// Present a team channel and keep following only near the end of its transcript.
pub fn team_chat_frame<M>(props: impl IntoValue<TeamChatFrameProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let items = Computed::new(move || data.with(|p| p.messages.clone()));
        let channels = Computed::new(move || data.with(|p| p.channels.clone()));
        let list = ListState::new(58.0);
        list.follow_tail(true);
        let heads = Computed::new(move || {
            items.with(|v| {
                let mut last = None;
                v.iter()
                    .filter_map(|m| {
                        let grouped = last == Some(m.author_id.as_str()) && !m.author_id.is_empty();
                        last = Some(m.author_id.as_str());
                        (!grouped).then(|| m.id.clone())
                    })
                    .collect::<std::collections::HashSet<_>>()
            })
        });
        row(0.0)
            .named("team-chat-frame")
            .align_items(Align::Stretch)
            .width(move || data.with(|p| p.width))
            .height(move || data.with(|p| p.height))
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.lg)
            .overflow(Overflow::Hidden)
            .child(show(
                move || channels.with(|p| !p.is_empty()),
                move || {
                    col(6.0)
                        .padding(8.0)
                        .width(152.0)
                        .background(move || c.get().inset)
                        .child(text_bound(move || data.with(|p| p.workspace.clone())).font_weight(600))
                        .child(
                            windowed(
                                ListState::new(34.0),
                                channels,
                                |c| &c.id,
                                move |channel| {
                                    row(0.0).height(32.0).child(button(
                                        "team-chat-channel",
                                        move || {
                                            channel.with(|ch| {
                                                let current = data.with(|p| {
                                                    p.active_channel.as_deref() == Some(&ch.id)
                                                        || p.active_channel.is_none() && p.channel.id == ch.id
                                                });
                                                format!(
                                                    "{}{}{}",
                                                    if current { "✓ " } else { "# " },
                                                    ch.name,
                                                    if ch.unread == 0 {
                                                        String::new()
                                                    } else {
                                                        format!(" · {} unread", ch.unread)
                                                    }
                                                )
                                            })
                                        },
                                        || false,
                                        move || {
                                            if let Some(cb) = latest.now(|p| p.on_channel_change.clone()) {
                                                cb.call(channel.with(|ch| ch.id.clone()));
                                            }
                                        },
                                    ))
                                },
                            )
                            .flex_grow(1.0)
                            .min_height(0.0),
                        )
                },
            ))
            .child(
                col(8.0)
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .padding(10.0)
                    .child(
                        row(8.0)
                            .child(
                                text_bound(move || {
                                    data.with(|p| {
                                        format!("{} {}", if p.channel.private { "◈" } else { "#" }, p.channel.name)
                                    })
                                })
                                .font_weight(650),
                            )
                            .child(muted(move || {
                                data.with(|p| format!("{} members · {}", p.channel.members, p.channel.topic))
                            })),
                    )
                    .child(show(
                        move || items.with(Vec::is_empty),
                        || muted(|| "No messages yet".into()),
                    ))
                    .child(
                        col(0.0)
                            .role(Role::Log)
                            .aria_live(gui::Live::Polite)
                            .aria_label("Channel messages")
                            .min_height(0.0)
                            .flex_grow(1.0)
                            .child(
                                windowed(
                                    list,
                                    items,
                                    |m| &m.id,
                                    move |m| {
                                        let head = move || m.with(|m| heads.with(|h| h.contains(&m.id)));
                                        let hover = Signal::new(false);
                                        let retry = crate::evals::scores_parts::OnePress::new(|| ());
                                        col(4.0)
                                            .role(Role::Article)
                                            .named("team-chat-message")
                                            .padding_left(36.0)
                                            .padding_y(4.0)
                                            .on_hover(move |on| hover.set(on))
                                            .aria_label(move || Some(m.with(|m| format!("{} · {}", m.author, m.time))))
                                            .child(show(head, move || {
                                                row(6.0)
                                                    .margin_left(-36.0)
                                                    .child(
                                                        row(0.0)
                                                            .size(30.0)
                                                            .radius(
                                                                move || if m.with(|m| m.agent) { 7.0 } else { 15.0 },
                                                            )
                                                            .background(move || c.get().fill_active)
                                                            .justify_content(Justify::Center)
                                                            .child(muted(move || m.with(|m| m.initials.clone()))),
                                                    )
                                                    .child(
                                                        text_bound(move || {
                                                            m.with(|m| {
                                                                if m.agent {
                                                                    format!("{} · App", m.author)
                                                                } else {
                                                                    m.author.clone()
                                                                }
                                                            })
                                                        })
                                                        .font_weight(600),
                                                    )
                                                    .child(muted(move || m.with(|m| m.time.clone())))
                                            }))
                                            .child(show(
                                                move || !head() && hover.get(),
                                                move || muted(move || m.with(|m| m.time.clone())),
                                            ))
                                            .child(text_bound(move || {
                                                m.with(|m| {
                                                    format!(
                                                        "{}{}",
                                                        m.body,
                                                        if m.status == TeamFrameStatus::Streaming {
                                                            " ▏"
                                                        } else {
                                                            ""
                                                        }
                                                    )
                                                })
                                            }))
                                            .child(gui::component::dynamic_view(
                                                move || m.with(|m| m.reactions.clone()),
                                                move |reactions| {
                                                    row(5.0).children(reactions.iter().map(|r| {
                                                        panel(0.0)
                                                            .padding(4.0)
                                                            .child(text(format!("{} {}", r.label, r.count)))
                                                    }))
                                                },
                                            ))
                                            .child(show(
                                                move || m.with(|m| m.replies > 0),
                                                move || muted(move || m.with(|m| format!("{} replies", m.replies))),
                                            ))
                                            .child(show(
                                                move || m.with(|m| m.status == TeamFrameStatus::Error),
                                                move || {
                                                    row(6.0)
                                                        .role(Role::Alert)
                                                        .child(muted(move || {
                                                            m.with(|m| {
                                                                m.error
                                                                    .clone()
                                                                    .unwrap_or_else(|| "Message failed".into())
                                                            })
                                                        }))
                                                        .child(button(
                                                            "team-chat-retry",
                                                            || "Retry".into(),
                                                            move || m.with(|m| m.on_retry.is_none()),
                                                            move || {
                                                                let id = m.with_untracked(|m| m.id.clone());
                                                                if let Some(cb) = latest.now(|p| {
                                                                    p.messages
                                                                        .iter()
                                                                        .rev()
                                                                        .find(|m| {
                                                                            m.id == id
                                                                                && m.status == TeamFrameStatus::Error
                                                                        })
                                                                        .and_then(|m| m.on_retry.clone())
                                                                }) {
                                                                    retry.run(|| {
                                                                        cb.call(());
                                                                    });
                                                                }
                                                            },
                                                        ))
                                                },
                                            ))
                                    },
                                )
                                .min_height(0.0)
                                .flex_grow(1.0),
                            ),
                    )
                    .child(crate::agents::parts::announcer("team-chat-replying", move || {
                        data.with(|p| p.replying.as_ref().map(|name| format!("{name} is replying")))
                    }))
                    .child(show(
                        move || data.with(|p| p.replying.is_some()),
                        move || {
                            muted(move || {
                                data.with(|p| {
                                    p.replying
                                        .as_ref()
                                        .map_or_else(String::new, |n| format!("{n} is replying"))
                                })
                            })
                        },
                    ))
                    .child(composer(
                        "team-chat-input",
                        move || {
                            data.with(|p| {
                                if p.composer.is_none() {
                                    FrameComposer::None
                                } else if p.on_send.is_some() {
                                    FrameComposer::Live
                                } else {
                                    FrameComposer::Static
                                }
                            })
                        },
                        move || data.with(|p| p.composer.clone().unwrap_or_default()),
                        move || latest.now(|p| p.on_send.clone()),
                        false,
                    )),
            )
    })
    .into_element()
}
