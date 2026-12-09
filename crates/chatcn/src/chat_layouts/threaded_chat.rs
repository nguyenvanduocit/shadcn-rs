//! Threaded chat: side questions go into a thread off one message instead of the main conversation. Pointing at or
//! focusing an assistant message offers Reply in thread; once a thread has replies, the message shows their count in
//! words and the last reply, and pressing it opens the thread again. The thread opens beside the conversation with
//! its message pinned on top, and main and thread keep their own status, so either can be used while the other
//! answers. On a host narrower than [`THREAD_TAKEOVER_BELOW`] the thread takes the whole view, with a way back, and
//! the conversation behind it is inert.
//!
//! Thread buttons report whether their thread is open; the thread is a labelled region. Tab to a thread button and
//! Enter opens it with focus in the reply box; Escape in the thread closes it and focus returns to the button that
//! opened it. The thread rises in over 200 ms; under reduced motion it appears in place.

use std::collections::BTreeMap;
use std::rc::Rc;

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Element, FocusHandle, Icon, KeyEvent, Model, NamedKey, Role, Signal, TextField, div,
    icon, text_bound,
};

use super::core::{Chat, ComposerParts, Sender, Slot, ThreadParts, call, chat_setters, composer, thread};
use super::glyphs;
use crate::composer::PromptInputVariant;
use crate::contract::{ChatcnMessage, Role as From};
use crate::motion;
use crate::stream::StreamStatus;
use crate::theme::use_chatcn;

/// Below this host width, in px, an open thread takes the whole view.
pub const THREAD_TAKEOVER_BELOW: f32 = 720.0;

/// Replies, keyed by the id of the message they answer.
pub type Threads = BTreeMap<String, Vec<ChatcnMessage>>;

/// Every string a threaded chat says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ThreadedChatLabels {
    /// The thread button before any reply.
    pub reply: String,
    /// The reply count, one: `{n}` is replaced.
    pub replies_one: String,
    /// The reply count, several.
    pub replies_many: String,
    /// The thread region's name.
    pub thread: String,
    /// Close the thread.
    pub close: String,
    /// Back to the conversation, on a narrow host.
    pub back: String,
    /// The main input's placeholder.
    pub placeholder: String,
    /// The reply box's placeholder.
    pub reply_placeholder: String,
    /// Try again.
    pub try_again: String,
    /// The main log's name.
    pub conversation: String,
}

impl Default for ThreadedChatLabels {
    fn default() -> Self {
        Self {
            reply: "Reply in thread".to_owned(),
            replies_one: "{n} reply".to_owned(),
            replies_many: "{n} replies".to_owned(),
            thread: "Thread".to_owned(),
            close: "Close thread".to_owned(),
            back: "Back to the conversation".to_owned(),
            placeholder: "Message\u{2026}".to_owned(),
            reply_placeholder: "Reply in the thread\u{2026}".to_owned(),
            try_again: "Try again".to_owned(),
            conversation: "Conversation".to_owned(),
        }
    }
}

/// Which messages offer a thread.
pub type CanThread = Rc<dyn Fn(&ChatcnMessage) -> bool>;

/// A threaded chat being built.
#[must_use]
pub struct ThreadedChat {
    chat: Chat,
    on_send: Option<Callback<String>>,
    threads: Value<Threads>,
    open_thread: Bind<Option<String>>,
    thread_chat: Chat,
    on_reply: Option<Callback<(String, String)>>,
    can_thread: CanThread,
    header: Option<Slot>,
    labels: ThreadedChatLabels,
}

/// A threaded chat.
pub fn threaded_chat() -> ThreadedChat {
    ThreadedChat {
        chat: Chat::default(),
        on_send: None,
        threads: Value::Fixed(Threads::new()),
        open_thread: Bind::default(),
        thread_chat: Chat::default(),
        on_reply: None,
        can_thread: Rc::new(|m| m.role == From::Assistant),
        header: None,
        labels: ThreadedChatLabels::default(),
    }
}

impl ThreadedChat {
    chat_setters!();

    /// Hears a message sent in the main conversation.
    pub fn on_send(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_send = Some(Callback::new(f));
        self
    }

    /// The replies, keyed by parent message id (a value or a closure).
    pub fn threads<M>(mut self, threads: impl IntoValue<Threads, M>) -> Self {
        self.threads = threads.into_value();
        self
    }

    /// The open thread is the caller's, both ways.
    pub fn open_thread(mut self, open: impl Into<Model<Option<String>>>) -> Self {
        self.open_thread = self.open_thread.with_model(open);
        self
    }

    /// The thread open at mount, kept by the threaded chat.
    pub fn default_open_thread(mut self, id: Option<String>) -> Self {
        self.open_thread = self.open_thread.with_default(id);
        self
    }

    /// Hears the open thread change.
    pub fn on_open_thread_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.open_thread = self.open_thread.on_change(Callback::new(f));
        self
    }

    /// The open thread's own status (a value or a closure).
    pub fn thread_status<M>(mut self, status: impl IntoValue<StreamStatus, M>) -> Self {
        self.thread_chat.status = status.into_value();
        self
    }

    /// The open thread's failure (a value or a closure).
    pub fn thread_error<M>(mut self, error: impl IntoValue<Option<String>, M>) -> Self {
        self.thread_chat.error = error.into_value();
        self
    }

    /// Try again in the open thread.
    pub fn on_thread_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.thread_chat.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Stop the open thread's answer.
    pub fn on_thread_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.thread_chat.on_stop = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears a reply in the open thread: `(parent id, text)`.
    pub fn on_reply(mut self, f: impl Fn(String, String) + 'static) -> Self {
        self.on_reply = Some(Callback::new(move |(id, t)| f(id, t)));
        self
    }

    /// The thread's draft is the caller's value; edits call `on_reply_value_change`.
    pub fn reply_value<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.thread_chat.draft.value = Some(value.into_value());
        self
    }

    /// Hears every change of the thread's draft.
    pub fn on_reply_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.thread_chat.draft.on_change = Some(Callback::new(f));
        self
    }

    /// Which messages offer a thread. Default: the assistant's.
    pub fn can_thread(mut self, f: impl Fn(&ChatcnMessage) -> bool + 'static) -> Self {
        self.can_thread = Rc::new(f);
        self
    }

    /// Above the main conversation.
    pub fn header<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.header = Some(Rc::new(move || f().into_element()));
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: ThreadedChatLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The thread button's words: Reply in thread, or the count of replies in words.
#[must_use]
pub fn replies_label(labels: &ThreadedChatLabels, n: usize) -> String {
    match n {
        0 => labels.reply.clone(),
        1 => labels.replies_one.replace("{n}", "1"),
        n => labels.replies_many.replace("{n}", &n.to_string()),
    }
}

impl IntoElement for ThreadedChat {
    fn into_element(self) -> Element {
        let Self {
            chat,
            on_send,
            threads,
            open_thread,
            thread_chat,
            on_reply,
            can_thread,
            header,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let open = once::use_model(open_thread);
            let open_id = move || open.get().flatten();
            let labels = Rc::new(labels);
            let narrow = Signal::new(false);
            // The thread's messages follow the open id and the caller's threads.
            let all = threads.clone();
            let thread_chat = Chat {
                messages: Value::Bound(Rc::new(move || {
                    open_id()
                        .and_then(|id| crate::read(&all).get(&id).cloned())
                        .unwrap_or_default()
                })),
                disabled: chat.disabled.clone(),
                ..thread_chat
            };
            let reply_field = TextField::new("");
            // Each thread keeps its own draft unless the caller holds the draft: switching threads files the
            // text under the thread it was typed in and brings back the one of the thread opened.
            let own_drafts = thread_chat.draft.value.is_none();
            let mut drafts: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            let _focus = gui::watch(open_id, move |now, before| {
                if own_drafts && now != before {
                    let typed = reply_field.edit.with_untracked(|e| e.text().to_owned());
                    if let Some(old) = before {
                        if typed.is_empty() {
                            drafts.remove(old);
                        } else {
                            drafts.insert(old.clone(), typed.clone());
                        }
                    }
                    if let Some(new) = now {
                        let kept = drafts.get(new).cloned().unwrap_or_default();
                        if kept != typed {
                            reply_field.set_text(kept);
                        }
                    }
                }
                if now.is_some() {
                    reply_field.focus.focus();
                }
            });
            let below = {
                let labels = labels.clone();
                let threads = threads.clone();
                let can_thread = can_thread.clone();
                move |m: Computed<ChatcnMessage>, over: Interaction| {
                    let can = can_thread.clone();
                    let labels = labels.clone();
                    let threads = threads.clone();
                    show(
                        move || m.with(|x| can(x)),
                        move || {
                            let labels = labels.clone();
                            let threads = threads.clone();
                            let me = move || m.with(|x| x.id.clone());
                            let count = {
                                let threads = threads.clone();
                                Computed::new(move || crate::read(&threads).get(&me()).map_or(0, Vec::len))
                            };
                            let last = Computed::new(move || {
                                crate::read(&threads)
                                    .get(&me())
                                    .and_then(|r| r.last().map(ChatcnMessage::text))
                                    .unwrap_or_default()
                            });
                            let handle = FocusHandle::new();
                            // Closing this message's thread, by any path, returns focus to its button.
                            let _back = gui::watch(open_id, move |now, before| {
                                if now.is_none() && before.as_deref() == Some(gui::untrack(me).as_str()) {
                                    handle.focus();
                                }
                            });
                            let i = Interaction::new();
                            let shown = move || {
                                count.get() > 0
                                    || i.focused()
                                    || open_id().as_deref() == Some(me().as_str())
                                    || over.hovered()
                                    || over.focus_within()
                            };
                            div()
                                .named("threaded-chat-link")
                                .interaction(i)
                                .track_focus(handle)
                                .role(Role::Button)
                                .focusable()
                                .aria_expanded(move || Some(open_id().as_deref() == Some(me().as_str())))
                                .aria_label({
                                    let labels = labels.clone();
                                    move || Some(replies_label(&labels, count.get()))
                                })
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .margin_top(6.0)
                                .padding_x(8.0)
                                .height(26.0)
                                .radius(move || c.get().radius.md)
                                .cursor(Cursor::Pointer)
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted)
                                .background(move || i.hovered().then(|| c.get().fill_hover))
                                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                .opacity(move || if shown() { 1.0 } else { 0.0 })
                                .transition(Properties::OPACITY)
                                .duration_ms(motion::FAST * 1000.0)
                                .on_click(move |_| open.set(Some(gui::untrack(me))))
                                .child(icon(glyphs::reply()).size(12.0))
                                .child(
                                    text_bound(move || replies_label(&labels, count.get()))
                                        .named("threaded-chat-link-count")
                                        .font_weight(500),
                                )
                                .child(show(
                                    move || count.get() > 0,
                                    move || {
                                        text_bound(move || last.get())
                                            .named("threaded-chat-link-last")
                                            .line_clamp(1)
                                            .min_width(0.0)
                                            .max_width(280.0)
                                            .text_color(move || c.get().fg_subtle)
                                    },
                                ))
                        },
                    )
                }
            };
            let send = on_send.clone();
            let main_sender = Sender::new(&chat, move |t| call(send.as_ref(), t));
            let main = div()
                .named("threaded-chat-main")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .min_width(0.0)
                .inert(move || narrow.get() && open_id().is_some())
                .aria_hidden(move || narrow.get() && open_id().is_some())
                .children(header.as_ref().map(|h| h()))
                .child(thread(
                    c,
                    &chat,
                    ThreadParts::new(
                        ["threaded-chat-thread", "threaded-chat-error", "threaded-chat-retry"],
                        labels.conversation.clone(),
                        labels.try_again.clone(),
                    )
                    .below(below),
                ))
                .child(div().padding(12.0).child(composer(
                    &chat,
                    ComposerParts {
                        label: labels.placeholder.clone(),
                        placeholder: Value::Fixed(labels.placeholder.clone()),
                        variant: PromptInputVariant::Default,
                        field: TextField::new(""),
                    },
                    &main_sender,
                )));
            let panel = {
                let messages = chat.messages.clone();
                move || {
                    let reply = on_reply.clone();
                    let sender = Sender::new(&thread_chat, move |t| {
                        if let Some(id) = gui::untrack(open_id) {
                            call(reply.as_ref(), (id, t));
                        }
                    });
                    let messages = messages.clone();
                    let parent = move || {
                        let id = open_id();
                        crate::read(&messages)
                            .into_iter()
                            .find(|m| Some(&m.id) == id.as_ref())
                            .map(|m| m.text())
                            .unwrap_or_default()
                    };
                    let stop = thread_chat.clone();
                    div()
                        .named("threaded-chat-panel")
                        .role(Role::Region)
                        .aria_label(labels.thread.clone())
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .flex_shrink(0.0)
                        .width(move || if narrow.get() { pct(100.0) } else { Length::Px(360.0) })
                        .height(pct(100.0))
                        .position(move || {
                            if narrow.get() {
                                Position::Absolute
                            } else {
                                Position::Relative
                            }
                        })
                        .inset(0.0)
                        .border_left(1.0)
                        .border_color(move || c.get().border)
                        .background(move || Some(c.get().bg))
                        .animation(crate::conversation::parts::rise(8.0, motion::DISCLOSE))
                        .on_key_down(move |e: &KeyEvent| {
                            if e.is(NamedKey::Escape) {
                                if !stop.stop() {
                                    open.set(None);
                                }
                                return true;
                            }
                            false
                        })
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .height(44.0)
                                .padding_x(8.0)
                                .border_bottom(1.0)
                                .border_color(move || c.get().border)
                                .child(show(move || narrow.get(), {
                                    let back = labels.back.clone();
                                    move || {
                                        super::core::quiet_button(
                                            c,
                                            "threaded-chat-back",
                                            back.clone(),
                                            Icon::ChevronLeft,
                                            move || open.set(None),
                                        )
                                    }
                                }))
                                .child(
                                    div()
                                        .flex_grow(1.0)
                                        .text_size(13.0)
                                        .font_weight(600)
                                        .child(labels.thread.clone()),
                                )
                                .child(super::core::quiet_button(
                                    c,
                                    "threaded-chat-close",
                                    labels.close.clone(),
                                    Icon::X,
                                    move || {
                                        open.set(None);
                                    },
                                )),
                        )
                        .child(
                            text_bound(parent)
                                .named("threaded-chat-parent")
                                .margin(12.0)
                                .padding(10.0)
                                .radius(move || c.get().radius.lg)
                                .background(move || Some(c.get().inset))
                                .text_size(13.0)
                                .line_clamp(4)
                                .text_color(move || c.get().fg_muted),
                        )
                        .child(thread(
                            c,
                            &thread_chat,
                            ThreadParts::new(
                                [
                                    "threaded-chat-replies",
                                    "threaded-chat-thread-error",
                                    "threaded-chat-thread-retry",
                                ],
                                labels.thread.clone(),
                                labels.try_again.clone(),
                            )
                            .measure(720.0, 12.0),
                        ))
                        .child(div().padding(8.0).child(composer(
                            &thread_chat,
                            ComposerParts {
                                label: labels.reply_placeholder.clone(),
                                placeholder: Value::Fixed(labels.reply_placeholder.clone()),
                                variant: PromptInputVariant::Minimal,
                                field: reply_field,
                            },
                            &sender,
                        )))
                }
            };
            div()
                .named("threaded-chat")
                .position(Position::Relative)
                .display(Display::Flex)
                .width(pct(100.0))
                .height(pct(100.0))
                .text_color(move || c.get().fg)
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    let now = b.width < THREAD_TAKEOVER_BELOW;
                    if narrow.get_untracked() != now {
                        narrow.set(now);
                    }
                })
                .child(main)
                .child(show(move || open_id().is_some(), panel))
        })
        .into_element()
    }
}
