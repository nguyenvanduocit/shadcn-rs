//! A comment thread anchored to a message.

use super::presence_stack::{
    CollabMember, action, avatar, column, editor, list_skeleton, muted, panel, rise, row, windowed,
};
use super::typing_presence::{TypingPresenceProps, TypingPresenceTyper, typing_presence};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Element, Role, Signal, TextField, text_bound};

/// A reply reported to the app with a one-shot completion callback.
pub type ThreadReply = (String, Callback<Result<(), String>>);

#[derive(Clone, Default, PartialEq)]
struct PendingReply {
    id: String,
    attempt: u64,
    author: CollabMember,
    body: String,
    error: Option<String>,
}

/// A comment in a shared thread.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadComment {
    /// Stable message identifier.
    pub id: String,
    /// Author.
    pub author: CollabMember,
    /// Comment body.
    pub body: String,
    /// Displayed time.
    pub time: Option<String>,
    /// Whether the body was edited.
    pub edited: bool,
}
/// Translatable wording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadCommentsLabels {
    /// Text for title.
    pub title: String,
    /// Text for resolve.
    pub resolve: String,
    /// Text for reopen.
    pub reopen: String,
    /// Text for resolved.
    pub resolved: String,
    /// Text for placeholder.
    pub placeholder: String,
    /// Text for send.
    pub send: String,
    /// Text for sending.
    pub sending: String,
    /// Text for failed.
    pub failed: String,
    /// Text for retry.
    pub retry: String,
    /// Text for edited.
    pub edited: String,
    /// Text for agent.
    pub agent: String,
    /// Text for you.
    pub you: String,
    /// Text for empty.
    pub empty: String,
}
impl Default for ThreadCommentsLabels {
    fn default() -> Self {
        Self {
            title: "Comments".into(),
            resolve: "Resolve".into(),
            reopen: "Reopen".into(),
            resolved: "Resolved".into(),
            placeholder: "Write a reply".into(),
            send: "Reply".into(),
            sending: "Sending".into(),
            failed: "Reply failed".into(),
            retry: "Retry".into(),
            edited: "edited".into(),
            agent: "agent".into(),
            you: "you".into(),
            empty: "No comments yet".into(),
        }
    }
}
/// Configures ThreadComments.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ThreadCommentsProps {
    /// The quote setting.
    pub quote: String,
    /// The comments setting.
    pub comments: Bind<Vec<ThreadComment>>,
    /// The current user setting.
    pub current_user: Option<CollabMember>,
    /// The on reply setting.
    pub on_reply: Option<Callback<ThreadReply>>,
    /// The typers setting.
    pub typers: Vec<TypingPresenceTyper>,
    /// The resolved setting.
    pub resolved: Bind<bool>,
    /// The resolved by setting.
    pub resolved_by: Option<CollabMember>,
    /// The loading setting.
    pub loading: bool,
    /// The disabled setting.
    pub disabled: bool,
    /// The locale setting.
    pub locale: String,
    /// Localized wording.
    pub labels: ThreadCommentsLabels,
}
impl Default for ThreadCommentsProps {
    fn default() -> Self {
        Self {
            quote: Default::default(),
            comments: Default::default(),
            current_user: Default::default(),
            on_reply: Default::default(),
            typers: Default::default(),
            resolved: Default::default(),
            resolved_by: Default::default(),
            loading: Default::default(),
            disabled: Default::default(),
            locale: "en".into(),
            labels: ThreadCommentsLabels::default(),
        }
    }
}
impl ThreadCommentsProps {
    setters!(quote: String, comments: Bind<Vec<ThreadComment>>, current_user: Option<CollabMember>, on_reply: Option<Callback<ThreadReply>>, typers: Vec<TypingPresenceTyper>, resolved: Bind<bool>, resolved_by: Option<CollabMember>, loading: bool, disabled: bool, locale: String, labels: ThreadCommentsLabels);
}

impl ThreadCommentsProps {
    /// Start with these comments and retain new replies locally.
    pub fn default_comments(mut self, value: Vec<ThreadComment>) -> Self {
        self.comments = Bind::default_value(value);
        self
    }
    /// Start with this resolved state.
    pub fn default_resolved(mut self, value: bool) -> Self {
        self.resolved = Bind::default_value(value);
        self
    }
}

/// The message-margin marker for a comment thread.
pub fn comment_count(
    count: impl Fn() -> usize + Clone + 'static,
    resolved: impl Fn() -> bool + Clone + 'static,
    expanded: impl Fn() -> bool + 'static,
    label: impl Fn(usize, bool) -> String + 'static,
    toggle: impl Fn() + 'static,
) -> Element {
    let spoken_count = count.clone();
    let spoken_resolved = resolved.clone();
    let counted = count.clone();
    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
        .named("comment-count")
        .aria_expanded(move || Some(expanded()))
        .aria_label(move || Some(label(spoken_count(), spoken_resolved())))
        .on_click(move |_| toggle())
        .child(text_bound(move || if resolved() { "✓".to_owned() } else { "▢".to_owned() }).aria_hidden(true))
        .child(show(
            move || counted() != 0,
            move || {
                let count = count.clone();
                text_bound(move || count().to_string())
            },
        ))
        .into_element()
}

/// A windowed conversation with a local optimistic reply and a retry path.
pub fn thread_comments<M>(props: impl IntoValue<ThreadCommentsProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let c = crate::use_chatcn();
        let comments = use_model(initial.comments);
        let resolved = use_model(initial.resolved);
        let field = TextField::new("");
        let pending = Signal::new(Vec::<PendingReply>::new());
        let serial = Signal::new(0_u64);
        let items = Computed::new(move || {
            if data.with(|p| p.loading) {
                Vec::new()
            } else {
                comments.get().unwrap_or_default()
            }
        });
        let optimistic = Computed::new(move || pending.get());
        let busy = move || pending.with(|rows| rows.iter().any(|reply| reply.error.is_none()));
        let press = crate::evals::scores_parts::OnePress::new(|| ());
        let send = Signal::new(Callback::new(move |(body, retry): (String, Option<String>)| {
            let p = latest.now(Clone::clone);
            if p.disabled
                || p.loading
                || resolved.get_untracked().unwrap_or_default()
                || body.trim().is_empty()
                || field.edit.with_untracked(|e| e.preedit().is_some())
                || gui::untrack(busy)
                || gui::untrack(|| press.held())
            {
                return;
            }
            let Some(author) = p.current_user else {
                return;
            };
            let token = serial.get_untracked().wrapping_add(1);
            serial.set(token);
            let row_id = retry.unwrap_or_else(|| token.to_string());
            let mut rows = pending.get_untracked();
            let model = rows.iter_mut().find(|row| row.id == row_id);
            let author = if let Some(model) = model {
                if model.error.is_none() || model.author.id != author.id || model.body != body {
                    return;
                }
                model.error = None;
                model.attempt = token;
                model.author.clone()
            } else {
                rows.push(PendingReply {
                    id: row_id.clone(),
                    attempt: token,
                    author: author.clone(),
                    body: body.clone(),
                    error: None,
                });
                author
            };
            pending.set(rows);
            let submitted_body = body.clone();
            let revision = field.revision();
            let done = Callback::new(move |answer: Result<(), String>| {
                if !pending.is_alive() {
                    return;
                }
                let mut rows = pending.get_untracked();
                let Some(row) = rows.iter_mut().find(|p| p.attempt == token && p.error.is_none()) else {
                    return;
                };
                match answer {
                    Err(error) => {
                        row.error = Some(error);
                        pending.set(rows);
                    }
                    Ok(()) => {
                        rows.retain(|reply| reply.attempt != token);
                        pending.set(rows);
                        if field.revision() == revision && field.text() == submitted_body {
                            field.set_text("");
                        }
                        if !comments.is_controlled() {
                            let mut list = comments.get_untracked().unwrap_or_default();
                            let mut sequence = token;
                            let id = loop {
                                let id = format!("local-reply-{sequence}");
                                if !list.iter().any(|row| row.id == id) {
                                    break id;
                                }
                                sequence = sequence.wrapping_add(1);
                            };
                            list.push(ThreadComment {
                                id,
                                author: author.clone(),
                                body: submitted_body.clone(),
                                ..ThreadComment::default()
                            });
                            comments.set(list);
                        }
                    }
                }
            });
            press.run(|| {
                if let Some(cb) = p.on_reply {
                    cb.call((body, done));
                } else {
                    done.call(Ok(()));
                }
            });
        }));
        let post = move || {
            send.get_untracked().call((field.text(), None));
        };
        let change_resolved = move || {
            if !data.with_untracked(|p| p.disabled || p.loading) {
                resolved.set(!resolved.get_untracked().unwrap_or_default());
            }
        };
        panel()
            .named("thread-comments")
            .role(Role::Region)
            .aria_label(move || Some(data.with(|p| p.labels.title.clone())))
            .child(show(
                move || resolved.get().unwrap_or_default(),
                move || {
                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                        .named("thread-comments-reopen")
                        .aria_expanded(Some(false))
                        .on_click(move |_| change_resolved())
                        .child(text_bound(move || {
                            data.with(|p| {
                                let by = p
                                    .resolved_by
                                    .as_ref()
                                    .map_or(String::new(), |m| format!(" by {}", m.name));
                                format!(
                                    "{}{by} · {} · {}",
                                    p.labels.resolved,
                                    items.with(Vec::len),
                                    p.labels.reopen
                                )
                            })
                        }))
                },
            ))
            .child(show(
                move || !resolved.get().unwrap_or_default(),
                move || {
                    column(8.0)
                        .child(
                            row(8.0)
                                .child(
                                    text_bound(move || {
                                        data.with(|p| format!("{} · {}", p.labels.title, items.with(Vec::len)))
                                    })
                                    .flex_grow(1.0),
                                )
                                .child(action(
                                    "thread-comments-resolve",
                                    move || data.with(|p| p.labels.resolve.clone()),
                                    move || data.with(|p| p.disabled),
                                    change_resolved,
                                )),
                        )
                        .child(show(
                            move || data.with(|p| !p.quote.is_empty()),
                            move || {
                                let c = crate::use_chatcn();
                                column(0.0)
                                    .padding(8.0)
                                    .background(move || c.get().inset)
                                    .child(muted(move || data.with(|p| p.quote.clone())))
                            },
                        ))
                        .child(show(move || data.with(|p| p.loading), || list_skeleton(2)))
                        .child(show(
                            move || !data.with(|p| p.loading) && items.with(Vec::is_empty),
                            move || muted(move || data.with(|p| p.labels.empty.clone())),
                        ))
                        .child(windowed(
                            items,
                            |m| &m.id,
                            58.0,
                            320.0,
                            move |m| {
                                row(8.0)
                                    .align_items(Align::Start)
                                    .position(Position::Relative)
                                    .padding_y(6.0)
                                    .animation(rise(0.2, 4.0))
                                    .child(
                                        gui::div()
                                            .position(Position::Absolute)
                                            .left(12.0)
                                            .top(0.0)
                                            .bottom(0.0)
                                            .width(1.0)
                                            .background(move || c.get().border)
                                            .pass_through()
                                            .aria_hidden(true),
                                    )
                                    .child(avatar(move || m.with(|m| m.author.clone()), 24.0))
                                    .child(
                                        column(3.0)
                                            .child(muted(move || {
                                                m.with(|m| {
                                                    data.with(|p| {
                                                        let mut line = m.author.name.clone();
                                                        for tag in [
                                                            m.author.agent.then_some(&p.labels.agent),
                                                            m.author.you.then_some(&p.labels.you),
                                                            m.time.as_ref(),
                                                            m.edited.then_some(&p.labels.edited),
                                                        ]
                                                        .into_iter()
                                                        .flatten()
                                                        {
                                                            line.push_str(" · ");
                                                            line.push_str(tag);
                                                        }
                                                        line
                                                    })
                                                })
                                            }))
                                            .child(text_bound(move || m.with(|m| m.body.clone()))),
                                    )
                            },
                        ))
                        .child(windowed(
                            optimistic,
                            |p| &p.id,
                            68.0,
                            180.0,
                            move |reply| {
                                column(4.0)
                                    .child(
                                        row(6.0)
                                            .child(avatar(move || reply.with(|p| p.author.clone()), 24.0))
                                            .child(text_bound(move || reply.with(|p| p.body.clone()))),
                                    )
                                    .child(show(
                                        move || reply.with(|p| p.error.is_none()),
                                        move || {
                                            row(4.0)
                                                .role(Role::Status)
                                                .child(muted(move || data.with(|p| p.labels.sending.clone())))
                                        },
                                    ))
                                    .child(show(
                                        move || reply.with(|p| p.error.is_some()),
                                        move || {
                                            row(8.0)
                                                .role(Role::Alert)
                                                .child(muted(move || {
                                                    let reason = reply.with(|p| p.error.clone().unwrap_or_default());
                                                    format!("{} · {reason}", data.with(|p| p.labels.failed.clone()))
                                                }))
                                                .child(action(
                                                    "thread-comments-retry",
                                                    move || data.with(|p| p.labels.retry.clone()),
                                                    move || data.with(|p| p.disabled || p.loading) || busy(),
                                                    move || {
                                                        let (id, body) =
                                                            reply.with_untracked(|p| (p.id.clone(), p.body.clone()));
                                                        send.get_untracked().call((body, Some(id)));
                                                    },
                                                ))
                                        },
                                    ))
                            },
                        ))
                        .child(show(
                            move || data.with(|p| !p.loading && p.current_user.is_some()),
                            move || {
                                column(6.0)
                                    .child(editor(
                                        field,
                                        "thread-comments-input",
                                        move || data.with(|p| p.labels.placeholder.clone()),
                                        move || data.with(|p| p.disabled),
                                        post,
                                    ))
                                    .child(
                                        row(6.0)
                                            .child(typing_presence(move || {
                                                data.with(|p| {
                                                    TypingPresenceProps::default()
                                                        .typers(p.typers.clone())
                                                        .locale(p.locale.clone())
                                                })
                                            }))
                                            .child(action(
                                                "thread-comments-send",
                                                move || data.with(|p| p.labels.send.clone()),
                                                move || {
                                                    field.with_value(|s| s.trim().is_empty())
                                                        || busy()
                                                        || data.with(|p| p.disabled)
                                                },
                                                post,
                                            )),
                                    )
                            },
                        ))
                },
            ))
    })
    .into_element()
}
