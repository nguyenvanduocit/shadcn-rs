//! A native-size message thread with grouped bubbles and a live composer.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, ListState, Role, div, text_bound};

/// Configuration for TextThread.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TextThreadProps {
    /// The contact.
    pub contact: String,
    /// The initials.
    pub initials: String,
    /// The verified.
    pub verified: bool,
    /// The messages.
    pub messages: Vec<TextThreadMessage>,
    /// The typing.
    pub typing: bool,
    /// The tint.
    pub tint: ThreadTint,
    /// The composer.
    pub composer: FrameComposer,
    /// The on send.
    pub on_send: Option<Callback<String>>,
    /// The placeholder.
    pub placeholder: String,
    /// The stamp.
    pub stamp: String,
    /// The action.
    pub action: Option<FrameSlot>,
    /// The on back.
    pub on_back: Option<Callback<()>>,
    /// The clearing.
    pub clearing: bool,
    /// The rtl.
    pub rtl: bool,
}
impl Default for TextThreadProps {
    fn default() -> Self {
        Self {
            contact: "Juno".into(),
            initials: "J".into(),
            verified: Default::default(),
            messages: Default::default(),
            typing: Default::default(),
            tint: Default::default(),
            composer: Default::default(),
            on_send: Default::default(),
            placeholder: "Text message…".into(),
            stamp: Default::default(),
            action: Default::default(),
            on_back: Default::default(),
            clearing: Default::default(),
            rtl: Default::default(),
        }
    }
}
impl TextThreadProps {
    setters!(contact: String, initials: String, verified: bool, messages: Vec<TextThreadMessage>, typing: bool, tint: ThreadTint, composer: FrameComposer, on_send: Option<Callback<String>>, placeholder: String, stamp: String, action: Option<FrameSlot>, on_back: Option<Callback<()>>, clearing: bool, rtl: bool);
}

/// Outgoing bubble palette.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum ThreadTint {
    /// Theme primary.
    #[default]
    Neutral,
    /// Blue.
    Blue,
    /// Green.
    Green,
}
/// Optional card with preview media and link destination.
#[derive(Clone, Default, PartialEq)]
pub struct ThreadCard {
    /// Card title.
    pub title: String,
    /// Displayed domain.
    pub domain: String,
    /// Media slot.
    pub media: Option<FrameSlot>,
    /// Link action for the resolved destination.
    pub on_open: Option<Callback<()>>,
}
/// A message in the thread.
#[derive(Clone, Default, PartialEq)]
pub struct TextThreadMessage {
    /// Stable identity.
    pub id: String,
    /// Outgoing when true.
    pub outgoing: bool,
    /// Message text.
    pub text: String,
    /// Optional link card.
    pub card: Option<ThreadCard>,
    /// Reaction attached to the message.
    pub reaction: Option<String>,
    /// Delivery receipt.
    pub receipt: Option<String>,
}
/// Render the thread within the nearest frame's safe area.
pub fn text_thread<M>(props: impl IntoValue<TextThreadProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let items = Computed::new(move || data.with(|p| p.messages.clone()));
        let c = use_chatcn();
        let safe = inset();
        let list = ListState::new(54.0);
        list.follow_tail(true);
        let last_out = Computed::new(move || items.with(|v| v.iter().rev().find(|m| m.outgoing).map(|m| m.id.clone())));
        let density = Computed::new(move || {
            items.with(|v| {
                v.iter()
                    .enumerate()
                    .map(|(i, m)| {
                        let before = i
                            .checked_sub(1)
                            .and_then(|at| v.get(at))
                            .is_some_and(|prev| prev.outgoing == m.outgoing);
                        let after = v
                            .get(i.saturating_add(1))
                            .is_some_and(|next| next.outgoing == m.outgoing);
                        (m.id.clone(), (before, after))
                    })
                    .collect::<std::collections::HashMap<_, _>>()
            })
        });
        col(6.0)
            .named("text-thread")
            .height(pct(100.0))
            .min_height(0.0)
            .padding_top(move || safe().top)
            .padding_bottom(move || safe().bottom)
            .padding_left(move || safe().left + 10.0)
            .padding_right(move || safe().right + 10.0)
            .background(move || c.get().bg)
            .child(
                row(8.0)
                    .height(48.0)
                    .justify_content(Justify::Between)
                    .child(show(
                        move || data.with(|p| p.on_back.is_some()),
                        move || {
                            button(
                                "text-thread-back",
                                || "Back".into(),
                                || false,
                                move || {
                                    if let Some(cb) = latest.now(|p| p.on_back.clone()) {
                                        cb.call(());
                                    }
                                },
                            )
                        },
                    ))
                    .child(
                        panel(0.0)
                            .padding(8.0)
                            .child(text_bound(move || data.with(|p| p.initials.clone()))),
                    )
                    .child(
                        text_bound(move || {
                            data.with(|p| format!("{}{}", p.contact, if p.verified { " ✓" } else { "" }))
                        })
                        .font_weight(600),
                    )
                    .child(slot(move || data.with(|p| p.action.clone()))),
            )
            .child(muted(move || data.with(|p| p.stamp.clone())).align_self(Align::Center))
            .child(
                col(0.0)
                    .min_height(0.0)
                    .flex_grow(1.0)
                    .role(Role::Log)
                    .aria_label(move || Some(data.with(|p| p.contact.clone())))
                    .opacity(move || if data.with(|p| p.clearing) { 0.0 } else { 1.0 })
                    .child(
                        windowed(
                            list,
                            items,
                            |m| &m.id,
                            move |m| {
                                let grouped =
                                    move || m.with(|m| density.with(|map| map.get(&m.id).copied().unwrap_or_default()));
                                let aligns_right = move || m.with(|m| m.outgoing) != data.with(|p| p.rtl);
                                let ink = move || {
                                    if m.with(|m| m.outgoing) {
                                        match data.with(|p| p.tint) {
                                            ThreadTint::Neutral => c.get().primary,
                                            ThreadTint::Blue => c.get().status.blue.fg,
                                            ThreadTint::Green => c.get().status.green.fg,
                                        }
                                    } else {
                                        c.get().fill
                                    }
                                };
                                col(3.0)
                                    .named("text-thread-message")
                                    .role(Role::Article)
                                    .aria_label(move || {
                                        Some(if m.with(|m| m.outgoing) {
                                            "You".into()
                                        } else {
                                            data.with(|p| p.contact.clone())
                                        })
                                    })
                                    .padding_top(move || if grouped().0 { 2.0 } else { 10.0 })
                                    .align_items(move || if aligns_right() { Align::End } else { Align::Start })
                                    .child(
                                        col(4.0)
                                            .position(Position::Relative)
                                            .max_width(pct(80.0))
                                            .padding(8.0)
                                            .radius(move || if grouped().1 { 9.0 } else { 17.0 })
                                            .background(ink)
                                            .text_color(move || {
                                                if m.with(|m| m.outgoing) {
                                                    c.get().primary_fg
                                                } else {
                                                    c.get().fg
                                                }
                                            })
                                            .animation(crate::motion::enter(0.2))
                                            .child(show(
                                                move || !grouped().1,
                                                move || {
                                                    div()
                                                        .named("text-thread-tail")
                                                        .position(Position::Absolute)
                                                        .bottom(2.0)
                                                        .left(move || {
                                                            if aligns_right() { Length::Auto } else { Length::Px(-3.0) }
                                                        })
                                                        .right(move || {
                                                            if aligns_right() { Length::Px(-3.0) } else { Length::Auto }
                                                        })
                                                        .size(9.0)
                                                        .radius(2.0)
                                                        .rotate(35.0)
                                                        .background(ink)
                                                        .pass_through()
                                                        .aria_hidden(true)
                                                },
                                            ))
                                            .child(text_bound(move || m.with(|m| m.text.clone())))
                                            .child(show(
                                                move || m.with(|m| m.card.is_some()),
                                                move || {
                                                    col(4.0)
                                                        .width(240.0)
                                                        .child(div().height(120.0).overflow(Overflow::Hidden).child(
                                                            slot(move || {
                                                                m.with(|m| {
                                                                    m.card.as_ref().and_then(|card| card.media.clone())
                                                                })
                                                            }),
                                                        ))
                                                        .child(
                                                            text_bound(move || {
                                                                m.with(|m| {
                                                                    m.card
                                                                        .as_ref()
                                                                        .map_or_else(String::new, |c| c.title.clone())
                                                                })
                                                            })
                                                            .font_weight(600),
                                                        )
                                                        .child(muted(move || {
                                                            m.with(|m| {
                                                                m.card
                                                                    .as_ref()
                                                                    .map_or_else(String::new, |c| c.domain.clone())
                                                            })
                                                        }))
                                                        .child(show(
                                                            move || {
                                                                m.with(|m| {
                                                                    m.card.as_ref().is_some_and(|c| c.on_open.is_some())
                                                                })
                                                            },
                                                            move || {
                                                                button(
                                                                    "text-thread-card",
                                                                    || "Open link".into(),
                                                                    || false,
                                                                    move || {
                                                                        if let Some(cb) = m.with_untracked(|m| {
                                                                            m.card
                                                                                .as_ref()
                                                                                .and_then(|c| c.on_open.clone())
                                                                        }) {
                                                                            cb.call(());
                                                                        }
                                                                    },
                                                                )
                                                            },
                                                        ))
                                                },
                                            ))
                                            .child(show(
                                                move || m.with(|m| m.reaction.is_some()),
                                                move || {
                                                    row(0.0)
                                                        .padding(3.0)
                                                        .radius(8.0)
                                                        .background(move || c.get().surface)
                                                        .position(Position::Absolute)
                                                        .top(-8.0)
                                                        .right(2.0)
                                                        .child(text_bound(move || {
                                                            m.with(|m| m.reaction.clone().unwrap_or_default())
                                                        }))
                                                },
                                            )),
                                    )
                                    .child(show(
                                        move || {
                                            m.with(|m| {
                                                m.receipt.is_some() && last_out.with(|id| id.as_ref() == Some(&m.id))
                                            })
                                        },
                                        move || muted(move || m.with(|m| m.receipt.clone().unwrap_or_default())),
                                    ))
                            },
                        )
                        .min_height(0.0)
                        .flex_grow(1.0),
                    )
                    .child(crate::conversation::thinking_indicator(
                        crate::conversation::ThinkingIndicatorProps::default()
                            .active(move || data.with(|p| p.typing))
                            .label(move || data.with(|p| format!("{} is typing", p.contact))),
                    )),
            )
            .child(composer(
                "text-thread-input",
                move || data.with(|p| p.composer),
                move || data.with(|p| p.placeholder.clone()),
                move || latest.now(|p| p.on_send.clone()),
                false,
            ))
    })
    .into_element()
}

/// One event in a text-thread story.
#[derive(Clone)]
pub enum ThreadScriptEvent {
    /// Insert a message with its caller-supplied id.
    Message(TextThreadMessage),
    /// Show typing for a duration.
    Typing(std::time::Duration),
    /// Set or clear a reaction on a specific message.
    Reaction(String, Option<String>),
    /// Set or clear a receipt on a specific message.
    Receipt(String, Option<String>),
    /// Hold the current frame.
    Wait(std::time::Duration),
}
/// A still frame of a text-thread story.
#[derive(Clone, Default, PartialEq)]
pub struct ThreadScriptState {
    /// Messages shown so far.
    pub messages: Vec<TextThreadMessage>,
    /// Whether typing is active.
    pub typing: bool,
}
fn thread_change(state: &mut ThreadScriptState, event: &ThreadScriptEvent) {
    match event {
        ThreadScriptEvent::Message(message) => {
            if let Some(existing) = state.messages.iter_mut().find(|m| m.id == message.id) {
                *existing = message.clone();
            } else {
                state.messages.push(message.clone());
            }
            state.typing = false;
        }
        ThreadScriptEvent::Typing(_) => state.typing = true,
        ThreadScriptEvent::Reaction(id, reaction) => {
            if let Some(m) = state.messages.iter_mut().find(|m| &m.id == id) {
                m.reaction = reaction.clone();
            }
        }
        ThreadScriptEvent::Receipt(id, receipt) => {
            if let Some(m) = state.messages.iter_mut().find(|m| &m.id == id) {
                m.receipt = receipt.clone();
            }
        }
        ThreadScriptEvent::Wait(_) => {}
    }
}
/// Compute a still without scheduling timers.
pub fn thread_at(events: &[ThreadScriptEvent], count: usize) -> ThreadScriptState {
    let mut state = ThreadScriptState::default();
    for event in events.iter().take(count) {
        thread_change(&mut state, event);
    }
    state
}
/// Play a text-thread story with pause and restart control.
pub fn use_thread_script(
    events: Vec<ThreadScriptEvent>,
    options: FrameScriptOptions,
    paused: impl Fn() -> bool + 'static,
) -> FrameScript<ThreadScriptState> {
    let mut steps = Vec::new();
    for event in events {
        let delay = match &event {
            ThreadScriptEvent::Wait(wait) => *wait,
            _ => std::time::Duration::ZERO,
        };
        let typing = match &event {
            ThreadScriptEvent::Typing(wait) => Some(*wait),
            _ => None,
        };
        steps.push(FrameStep {
            wait: delay,
            set: gui::Derive::new(move |mut s: ThreadScriptState| {
                thread_change(&mut s, &event);
                s
            }),
        });
        if let Some(wait) = typing {
            steps.push(FrameStep {
                wait,
                set: gui::Derive::new(move |mut s: ThreadScriptState| {
                    s.typing = false;
                    s
                }),
            });
        }
    }
    frame_script(ThreadScriptState::default(), steps, options, paused)
}
