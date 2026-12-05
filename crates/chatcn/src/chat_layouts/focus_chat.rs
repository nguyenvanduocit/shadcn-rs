//! Focus chat: a centred chat for writing, where the interface gets out of the way. A moment after typing starts,
//! quiet mode comes on: the header, the side column and the footer fade, and every turn before the latest question
//! steps back, so the latest exchange and the draft stay at full strength. A real pointer movement (more than a
//! resting hand's jitter), leaving the input or Escape brings everything back. Only opacity changes, so nothing
//! shifts under the cursor.
//!
//! Faded chrome is inert and hidden from readers while quiet; dimmed turns stay in the reading order at full
//! contrast. A polite note says how to bring everything back. Chrome fades out over 500 ms and back in over
//! 200 ms; under reduced motion the changes are instant.

use std::rc::Rc;
use std::time::Duration;

use gui::clock::TimerId;
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element, KeyEvent, Model, NamedKey, Scope, Signal, TextField, div};

use super::core::{Chat, ComposerParts, Sender, Slot, ThreadParts, call, chat_setters, composer, thread};
use crate::composer::PromptInputVariant;
use crate::contract::Role as From;
use crate::motion;
use crate::theme::use_chatcn;

/// How long after a keystroke quiet mode comes on.
pub const FOCUS_CHAT_SETTLE: Duration = Duration::from_millis(700);
/// How far, in px, the pointer must travel to count as a real movement rather than jitter.
pub const FOCUS_CHAT_JITTER: f32 = 12.0;

/// Every string a focus chat says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FocusChatLabels {
    /// The input's placeholder.
    pub placeholder: String,
    /// The polite note while quiet.
    pub quiet_note: String,
    /// Try again.
    pub try_again: String,
    /// The thread's name.
    pub thread: String,
}

impl Default for FocusChatLabels {
    fn default() -> Self {
        Self {
            placeholder: "Write your question\u{2026}".to_owned(),
            quiet_note: "Quiet mode. Press Escape or move the pointer to bring everything back.".to_owned(),
            try_again: "Try again".to_owned(),
            thread: "Conversation".to_owned(),
        }
    }
}

/// A focus chat being built.
#[must_use]
pub struct FocusChat {
    chat: Chat,
    on_send: Option<Callback<String>>,
    header: Option<Slot>,
    sidebar: Option<Slot>,
    footer: Option<Slot>,
    quiet: Bind<bool>,
    dim_while_typing: bool,
    labels: FocusChatLabels,
}

/// A focus chat.
pub fn focus_chat() -> FocusChat {
    FocusChat {
        chat: Chat::default(),
        on_send: None,
        header: None,
        sidebar: None,
        footer: None,
        quiet: Bind::default(),
        dim_while_typing: true,
        labels: FocusChatLabels::default(),
    }
}

impl FocusChat {
    chat_setters!();

    /// Hears what is sent.
    pub fn on_send(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_send = Some(Callback::new(f));
        self
    }

    /// Above the thread; fades while quiet.
    pub fn header<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.header = Some(Rc::new(move || f().into_element()));
        self
    }

    /// The side column; fades while quiet.
    pub fn sidebar<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.sidebar = Some(Rc::new(move || f().into_element()));
        self
    }

    /// Under the composer (a word count, hints); fades while quiet.
    pub fn footer<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.footer = Some(Rc::new(move || f().into_element()));
        self
    }

    /// Quiet mode is the caller's, both ways.
    pub fn quiet(mut self, quiet: impl Into<Model<bool>>) -> Self {
        self.quiet = self.quiet.with_model(quiet);
        self
    }

    /// Quiet mode starts on (or not), kept by the focus chat.
    pub fn default_quiet(mut self, quiet: bool) -> Self {
        self.quiet = self.quiet.with_default(quiet);
        self
    }

    /// Hears quiet mode turn on and off.
    pub fn on_quiet_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.quiet = self.quiet.on_change(Callback::new(f));
        self
    }

    /// Typing turns quiet mode on. Default true; off, drive `quiet` yourself.
    pub fn dim_while_typing(mut self, on: bool) -> Self {
        self.dim_while_typing = on;
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: FocusChatLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The ids of the turns before the latest user question: what steps back while quiet.
#[must_use]
pub fn turns_before_latest_question(messages: &[crate::ChatcnMessage]) -> Vec<String> {
    let latest = messages.iter().rposition(|m| m.role == From::User).unwrap_or(0);
    messages.iter().take(latest).map(|m| m.id.clone()).collect()
}

impl IntoElement for FocusChat {
    fn into_element(self) -> Element {
        let Self {
            chat,
            on_send,
            header,
            sidebar,
            footer,
            quiet,
            dim_while_typing,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let quiet = once::use_model(quiet);
            let is_quiet = move || quiet.get().unwrap_or(false);
            let set_quiet = move |on: bool| {
                if quiet.get_untracked().unwrap_or(false) != on {
                    quiet.set(on);
                }
            };
            let field = TextField::new("");
            // One timer for "a moment after typing": restarted by each keystroke, cancelled by what brings the
            // chrome back. It belongs to this instance, whoever schedules it.
            let scope = Scope::new();
            let timer: Signal<Option<TimerId>> = Signal::new(None);
            let cancel = move || {
                if let Some(t) = timer.get_untracked() {
                    gui::clock::cancel(t);
                    timer.set(None);
                }
            };
            if dim_while_typing {
                let _typing = gui::watch(
                    move || field.revision(),
                    move |_, _| {
                        cancel();
                        if !field.focus.is_focused() || field.text().is_empty() {
                            return;
                        }
                        let t = scope.run(|| gui::clock::after(FOCUS_CHAT_SETTLE, move || set_quiet(true)));
                        timer.set(Some(t));
                    },
                );
            }
            // Leaving the input brings everything back.
            let _left = gui::watch(
                move || field.focus.is_focused(),
                move |focused, _| {
                    if !*focused {
                        cancel();
                        set_quiet(false);
                    }
                },
            );
            // Where the pointer was when quiet came on: a real movement from there wakes the chrome.
            let rest: Signal<Option<(f32, f32)>> = Signal::new(None);
            let _rest = gui::watch(is_quiet, move |_, _| rest.set(None));
            let messages = chat.messages.clone();
            let earlier = gui::Computed::new(move || turns_before_latest_question(&crate::read(&messages)));
            let fade = move || {
                if motion::reduced() {
                    0.0
                } else if is_quiet() {
                    500.0
                } else {
                    200.0
                }
            };
            let chrome = move |name: &'static str, slot: Option<Slot>| {
                show(
                    {
                        let some = slot.is_some();
                        move || some
                    },
                    move || {
                        div()
                            .named(name)
                            .opacity(move || if is_quiet() { 0.0 } else { 1.0 })
                            .transition(Properties::OPACITY)
                            .duration_ms(fade)
                            .inert(is_quiet)
                            .aria_hidden(is_quiet)
                            .children(slot.as_ref().map(|s| s()))
                    },
                )
            };
            let send = on_send.clone();
            let sender = Sender::new(&chat, move |t| call(send.as_ref(), t));
            let stop = chat.clone();
            let note = labels.quiet_note.clone();
            div()
                .named("focus-chat")
                .display(Display::Flex)
                .width(pct(100.0))
                .height(pct(100.0))
                .text_color(move || c.get().fg)
                .background(move || Some(c.get().bg))
                .on_pointer_move(move |e| {
                    if !gui::untrack(is_quiet) {
                        return;
                    }
                    match rest.get_untracked() {
                        None => rest.set(Some((e.x, e.y))),
                        Some((x, y)) => {
                            if (e.x - x).hypot(e.y - y) > FOCUS_CHAT_JITTER {
                                cancel();
                                set_quiet(false);
                            }
                        }
                    }
                })
                .on_key_down(move |e: &KeyEvent| {
                    if e.is(NamedKey::Escape) {
                        if stop.stop() {
                            return true;
                        }
                        cancel();
                        if gui::untrack(is_quiet) {
                            set_quiet(false);
                            return true;
                        }
                    }
                    false
                })
                .child(
                    div()
                        .flex_shrink(0.0)
                        .display(Display::Flex)
                        .border_right(1.0)
                        .border_color(move || c.get().border)
                        .child(chrome("focus-chat-sidebar", sidebar.clone())),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(chrome("focus-chat-header", header.clone()))
                        .child(thread(
                            c,
                            &chat,
                            ThreadParts::new(
                                ["focus-chat-thread", "focus-chat-error", "focus-chat-retry"],
                                labels.thread.clone(),
                                labels.try_again.clone(),
                            )
                            .dim(move |id| is_quiet() && earlier.with(|e| e.iter().any(|x| x == id))),
                        ))
                        .child(
                            div()
                                .width(pct(100.0))
                                .max_width(720.0)
                                .margin_x(Length::Auto)
                                .padding_x(16.0)
                                .padding_bottom(12.0)
                                .child(composer(
                                    &chat,
                                    ComposerParts {
                                        label: labels.placeholder.clone(),
                                        placeholder: Value::Fixed(labels.placeholder.clone()),
                                        variant: PromptInputVariant::Default,
                                        field,
                                    },
                                    &sender,
                                )),
                        )
                        .child(chrome("focus-chat-footer", footer.clone()))
                        .child(crate::conversation::parts::announcer("focus-chat-note", move || {
                            if is_quiet() { note.clone() } else { String::new() }
                        })),
                )
        })
        .into_element()
    }
}
