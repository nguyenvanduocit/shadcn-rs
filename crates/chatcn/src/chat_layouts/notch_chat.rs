//! Notch chat: a dark island at the top of the window, under a camera notch, that changes shape with what the
//! assistant is doing. Idle, a small pill with its shortcut; listening, wider, with the words it hears and a meter
//! driven by the level given; thinking, one word and a seconds count; answering while collapsed, one word; open, the
//! thread and the composer. When an answer starts streaming it opens on its own; once it finishes it holds open for
//! the hold time and shrinks to a pill with a one line summary (the first sentence of the reply), which stays for the
//! finished time. Pointing at the island or typing in it keeps it open. Mod J opens or collapses it.
//!
//! A polite live region says listening, thinking, the summary and failures, never token by token. The collapse
//! button reports its expanded state; every phase carries a word, never colour alone. Width, height and radius move
//! together and retarget from where they are; under reduced motion the shape snaps.

use std::rc::Rc;
use std::time::Duration;

use gui::clock::TimerId;
use gui::component::dynamic_view;
use gui::component::once::{self, UseModel};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Element, Icon, Key, KeyEvent, Model, NamedKey, Role, Scope, Signal, TextField, div, icon, text,
    text_bound,
};

use super::core::{Chat, ComposerParts, Sender, ThreadParts, call, chat_setters, composer, thread};
use crate::composer::PromptInputVariant;
use crate::contract::{ChatcnMessage, Role as From};
use crate::hooks::elapsed::use_elapsed;
use crate::motion;
use crate::stream::StreamStatus;
use crate::theme::use_chatcn;

/// How long a finished answer stays open, by default.
pub const NOTCH_HOLD: Duration = Duration::from_millis(2400);

/// How long the summary pill stays, by default.
pub const NOTCH_FINISHED: Duration = Duration::from_millis(8000);

/// What the island is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum NotchPhase {
    /// A small pill with its shortcut.
    #[default]
    Idle,
    /// Hearing the user.
    Listening,
    /// Sent, nothing back yet.
    Thinking,
    /// Answering while collapsed.
    Working,
    /// The thread, open.
    Open,
    /// The summary of the last answer.
    Finished,
    /// The answer failed.
    Error,
}

/// The phase from the island's state, in priority order: open, failed, listening, thinking, answering, finished.
#[must_use]
pub fn notch_phase(open: bool, status: StreamStatus, listening: bool, finished: bool) -> NotchPhase {
    if open {
        NotchPhase::Open
    } else if status == StreamStatus::Error {
        NotchPhase::Error
    } else if listening {
        NotchPhase::Listening
    } else if status == StreamStatus::Submitted {
        NotchPhase::Thinking
    } else if status == StreamStatus::Streaming {
        NotchPhase::Working
    } else if finished {
        NotchPhase::Finished
    } else {
        NotchPhase::Idle
    }
}

/// The first sentence of `text` (to its first `.`, `!` or `?` before a space or the end), else its first line; at
/// most 90 characters, cut on a word with an ellipsis.
#[must_use]
pub fn first_sentence(text: &str) -> String {
    let t = text.trim();
    let line = t.lines().next().unwrap_or_default();
    let mut end = line.len();
    let mut chars = line.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if matches!(ch, '.' | '!' | '?') && chars.peek().is_none_or(|(_, n)| n.is_whitespace()) {
            end = i.saturating_add(ch.len_utf8());
            break;
        }
    }
    let s = line.get(..end).unwrap_or(line);
    if s.chars().count() <= 90 {
        return s.to_owned();
    }
    let cut: String = s.chars().take(89).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a).trim_end();
    format!("{cut}\u{2026}")
}

/// The island's width, height and corner radius in a phase, in px.
#[must_use]
pub fn notch_shape(phase: NotchPhase) -> (f32, f32, f32) {
    match phase {
        NotchPhase::Idle => (168.0, 32.0, 16.0),
        NotchPhase::Listening => (360.0, 44.0, 22.0),
        NotchPhase::Thinking => (180.0, 32.0, 16.0),
        NotchPhase::Working => (220.0, 32.0, 16.0),
        NotchPhase::Finished => (380.0, 40.0, 20.0),
        NotchPhase::Error => (380.0, 40.0, 20.0),
        NotchPhase::Open => (440.0, 440.0, 24.0),
    }
}

/// Every string a notch chat says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct NotchChatLabels {
    /// The idle pill.
    pub ask: String,
    /// The shortcut shown on the idle pill.
    pub shortcut: String,
    /// Listening.
    pub listening: String,
    /// Thinking.
    pub thinking: String,
    /// Answering while collapsed.
    pub working: String,
    /// The thread's name.
    pub thread: String,
    /// Open the island.
    pub open: String,
    /// Collapse it.
    pub collapse: String,
    /// Start listening.
    pub listen: String,
    /// Stop listening.
    pub stop_listening: String,
    /// The input's placeholder.
    pub placeholder: String,
    /// Try again.
    pub try_again: String,
}

impl Default for NotchChatLabels {
    fn default() -> Self {
        Self {
            ask: "Ask".to_owned(),
            shortcut: if cfg!(target_os = "macos") {
                "\u{2318}J"
            } else {
                "Ctrl J"
            }
            .to_owned(),
            listening: "Listening".to_owned(),
            thinking: "Thinking".to_owned(),
            working: "Answering".to_owned(),
            thread: "Assistant".to_owned(),
            open: "Open assistant".to_owned(),
            collapse: "Collapse assistant".to_owned(),
            listen: "Speak".to_owned(),
            stop_listening: "Stop listening".to_owned(),
            placeholder: "Ask anything\u{2026}".to_owned(),
            try_again: "Try again".to_owned(),
        }
    }
}

/// A notch chat being built.
#[must_use]
pub struct NotchChat {
    chat: Chat,
    on_send: Option<Callback<String>>,
    open: Bind<bool>,
    listening: Value<bool>,
    transcript: Value<String>,
    level: Value<f32>,
    on_listen_change: Option<Callback<bool>>,
    summary: Value<Option<String>>,
    default_finished: bool,
    hold: Duration,
    finished_for: Option<Duration>,
    hotkey: Option<char>,
    hotkey_target: Option<gui::Interaction>,
    on_phase_change: Option<Callback<NotchPhase>>,
    labels: NotchChatLabels,
}

/// A notch chat.
pub fn notch_chat() -> NotchChat {
    NotchChat {
        chat: Chat::default(),
        on_send: None,
        open: Bind::default().with_default(false),
        listening: Value::Fixed(false),
        transcript: Value::Fixed(String::new()),
        level: Value::Fixed(0.0),
        on_listen_change: None,
        summary: Value::Fixed(None),
        default_finished: false,
        hold: NOTCH_HOLD,
        finished_for: Some(NOTCH_FINISHED),
        hotkey: Some('j'),
        hotkey_target: None,
        on_phase_change: None,
        labels: NotchChatLabels::default(),
    }
}

impl NotchChat {
    chat_setters!();

    /// Hears what is sent.
    pub fn on_send(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_send = Some(Callback::new(f));
        self
    }

    /// Whether it is open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// It starts open (or not), kept by the island.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every open and collapse.
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.open = self.open.on_change(Callback::new(f));
        self
    }

    /// Whether it hears the user now (a value or a closure).
    pub fn listening<M>(mut self, on: impl IntoValue<bool, M>) -> Self {
        self.listening = on.into_value();
        self
    }

    /// The words heard so far (a value or a closure).
    pub fn transcript<M>(mut self, words: impl IntoValue<String, M>) -> Self {
        self.transcript = words.into_value();
        self
    }

    /// The input level, 0 to 1, for the meter (a value or a closure).
    pub fn level<M>(mut self, level: impl IntoValue<f32, M>) -> Self {
        self.level = level.into_value();
        self
    }

    /// Starts and stops listening: adds the microphone and its stop button.
    pub fn on_listen_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_listen_change = Some(Callback::new(f));
        self
    }

    /// The finished pill's words, instead of the reply's first sentence (a value or a closure).
    pub fn summary<M>(mut self, summary: impl IntoValue<Option<String>, M>) -> Self {
        self.summary = summary.into_value();
        self
    }

    /// Start on the summary pill.
    pub fn default_finished(mut self, on: bool) -> Self {
        self.default_finished = on;
        self
    }

    /// How long a finished answer stays open.
    pub fn hold(mut self, hold: Duration) -> Self {
        self.hold = hold;
        self
    }

    /// How long the summary pill stays; `None` keeps it.
    pub fn finished_for(mut self, d: Option<Duration>) -> Self {
        self.finished_for = d;
        self
    }

    /// The letter that with Mod opens or collapses it; `None` turns it off.
    pub fn hotkey(mut self, key: Option<char>) -> Self {
        self.hotkey = key;
        self
    }

    /// Handle the shortcut only while focus is inside the node tracking this interaction.
    pub fn hotkey_target(mut self, target: gui::Interaction) -> Self {
        self.hotkey_target = Some(target);
        self
    }

    /// Hears every change of phase.
    pub fn on_phase_change(mut self, f: impl Fn(NotchPhase) + 'static) -> Self {
        self.on_phase_change = Some(Callback::new(f));
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: NotchChatLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// A small timer slot: one pending callback at a time, owned by the instance.
#[derive(Clone, Copy)]
struct Slot {
    scope: Scope,
    timer: Signal<Option<TimerId>>,
}

impl Slot {
    fn new() -> Self {
        Self {
            scope: Scope::new(),
            timer: Signal::new(None),
        }
    }

    fn cancel(self) {
        if let Some(t) = self.timer.get_untracked() {
            gui::clock::cancel(t);
            self.timer.set(None);
        }
    }

    fn after(self, d: Duration, f: impl FnOnce() + 'static) {
        self.cancel();
        let timer = self.timer;
        let once = std::cell::Cell::new(Some(f));
        let t = self.scope.run(|| {
            gui::clock::after(d, move || {
                timer.set(None);
                if let Some(f) = once.take() {
                    f();
                }
            })
        });
        self.timer.set(Some(t));
    }
}

impl IntoElement for NotchChat {
    #[expect(clippy::too_many_lines, reason = "one layout, read top to bottom")]
    fn into_element(self) -> Element {
        let Self {
            chat,
            on_send,
            open,
            listening,
            transcript,
            level,
            on_listen_change,
            summary,
            default_finished,
            hold,
            finished_for,
            hotkey,
            hotkey_target,
            on_phase_change,
            labels,
        } = self;
        once::component(move || {
            let open: UseModel<bool> = once::use_model(open);
            let is_open = move || open.get().unwrap_or(false);
            let finished = Signal::new(default_finished);
            let labels = Rc::new(labels);
            let field = TextField::new("");
            let over = Interaction::new();
            let status = chat.status();
            let listening_now = {
                let l = listening.clone();
                move || crate::read(&l)
            };
            let phase = gui::Computed::new({
                let status = status.clone();
                move || notch_phase(is_open(), status(), listening_now(), finished.get())
            });
            // Hold open after an answer, then the summary pill for a while; pointing or typing holds it longer.
            let holding = Slot::new();
            let pill = Slot::new();
            let collapse = move || {
                holding.cancel();
                // One step: the island goes from open to the summary, never through idle.
                gui::batch(|| {
                    open.set(false);
                    finished.set(true);
                });
                if let Some(d) = finished_for {
                    pill.after(d, move || finished.set(false));
                }
            };
            /// After `d`, `done` unless `kept` says the island is still in use; then wait `d` again.
            fn hold_then(slot: Slot, d: Duration, kept: impl Fn() -> bool + 'static, done: impl Fn() + 'static) {
                slot.after(d, move || {
                    if kept() {
                        hold_then(slot, d, kept, done);
                    } else {
                        done();
                    }
                });
            }
            // Opened by the user (a key, a click, the caller), focus goes to the input; opened by an answer, it
            // stays where the user is.
            let auto = Signal::new(false);
            let _focus = gui::watch(is_open, move |now, _| {
                // Opening or closing by any path ends a pending hold: a hold left from an earlier answer must not
                // collapse an island the user opened again.
                holding.cancel();
                if *now {
                    pill.cancel();
                }
                if *now && !auto.get_untracked() {
                    field.focus.focus();
                }
                auto.set(false);
            });
            let kept = move || over.hovered() || (field.focus.is_focused() && !field.text().is_empty());
            let _answer = gui::watch(status.clone(), move |now, before| {
                if now.is_busy() {
                    holding.cancel();
                    pill.cancel();
                    finished.set(false);
                }
                // An answer starting opens the island.
                if *now == StreamStatus::Streaming && *before != StreamStatus::Streaming && !gui::untrack(is_open) {
                    auto.set(true);
                    open.set(true);
                }
                if before.is_busy() && *now == StreamStatus::Ready {
                    let kept_now = move || gui::untrack(kept);
                    if gui::untrack(is_open) {
                        hold_then(holding, hold, kept_now, collapse);
                    } else {
                        finished.set(true);
                        if let Some(d) = finished_for {
                            pill.after(d, move || finished.set(false));
                        }
                    }
                }
            });
            // Heard after the watch above has opened or finished the island: one phase per step, not the ones
            // in between.
            if let Some(f) = on_phase_change.clone() {
                let _heard = gui::watch(
                    move || phase.get(),
                    move |p, _| {
                        let _ = f.call(*p);
                    },
                );
            }
            let elapsed = use_elapsed(move || status() == StreamStatus::Submitted);

            let send = on_send.clone();
            let sender = Sender::new(&chat, move |t| call(send.as_ref(), t));
            let messages = chat.messages.clone();
            let said = {
                let summary = summary.clone();
                move || {
                    crate::read(&summary).unwrap_or_else(|| {
                        crate::read(&messages)
                            .iter()
                            .rev()
                            .find(|m| m.role == From::Assistant)
                            .map(|m| first_sentence(&ChatcnMessage::text(m)))
                            .unwrap_or_default()
                    })
                }
            };
            let failed = chat.failed();

            // What each phase shows inside the shape.
            let inner = {
                let labels = labels.clone();
                let chat = chat.clone();
                let said = said.clone();
                let failed = failed.clone();
                let transcript = transcript.clone();
                let level = level.clone();
                let listen = on_listen_change.clone();
                // Built inside the dark scope, with its tokens.
                move |c: crate::theme::ChatcnHandle| {
                    let (labels, chat, said, failed) = (labels.clone(), chat.clone(), said.clone(), failed.clone());
                    let (transcript, level, listen, sender) =
                        (transcript.clone(), level.clone(), listen.clone(), sender.clone());
                    move |p: &NotchPhase| -> Element {
                        let row = || {
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .width(pct(100.0))
                                .height(pct(100.0))
                                .padding_x(14.0)
                                .text_size(13.0)
                        };
                        let el = match p {
                            NotchPhase::Idle => row()
                                .named("notch-chat-idle")
                                .role(Role::Button)
                                .focusable()
                                .aria_label(Some(labels.open.clone()))
                                .cursor(Cursor::Pointer)
                                .on_click(move |_| open.set(true))
                                .child(icon(Icon::Sparkles).aria_hidden(true).size(14.0))
                                .child(text(labels.ask.clone()).flex_grow(1.0))
                                .child(
                                    text(labels.shortcut.clone())
                                        .aria_hidden(true)
                                        .text_size(11.0)
                                        .text_color(move || c.get().fg_subtle),
                                ),
                            NotchPhase::Listening => {
                                let words = transcript.clone();
                                let level = level.clone();
                                let listen = listen.clone();
                                let stop_words = labels.stop_listening.clone();
                                row()
                                    .named("notch-chat-listening")
                                    .child(
                                        div()
                                            .aria_hidden(true)
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .gap(2.0)
                                            .children([0.6_f32, 1.0, 0.8, 0.5].into_iter().map(|w| {
                                                let level = level.clone();
                                                div()
                                                    .named("notch-chat-meter")
                                                    .width(3.0)
                                                    .radius(1.5)
                                                    .height(move || {
                                                        4.0 + 16.0 * w * crate::read(&level).clamp(0.0, 1.0)
                                                    })
                                                    .background(move || Some(c.get().fg))
                                            })),
                                    )
                                    .child(
                                        text_bound(move || {
                                            let w = crate::read(&words);
                                            let n = w.chars().count();
                                            // The newest words; the oldest leave at the start edge.
                                            w.chars().skip(n.saturating_sub(48)).collect()
                                        })
                                        .named("notch-chat-transcript")
                                        .flex_grow(1.0)
                                        .min_width(0.0)
                                        .line_clamp(1)
                                        .text_align(TextAlign::Right),
                                    )
                                    .when(listen.is_some(), |d| {
                                        d.child(super::core::quiet_button(
                                            c,
                                            "notch-chat-stop-listening",
                                            stop_words,
                                            Icon::Square,
                                            move || {
                                                call(listen.as_ref(), false);
                                            },
                                        ))
                                    })
                            }
                            NotchPhase::Thinking => row()
                                .named("notch-chat-thinking")
                                .child(
                                    icon(Icon::LoaderCircle)
                                        .aria_hidden(true)
                                        .size(14.0)
                                        .animation(motion::blink()),
                                )
                                .child(text(labels.thinking.clone()).flex_grow(1.0))
                                .child(
                                    text_bound(move || format!("{}s", elapsed.seconds()))
                                        .named("notch-chat-seconds")
                                        .tabular_nums(true)
                                        .text_color(move || c.get().fg_subtle),
                                ),
                            NotchPhase::Working => row()
                                .named("notch-chat-working")
                                .role(Role::Button)
                                .focusable()
                                .aria_label(Some(labels.open.clone()))
                                .cursor(Cursor::Pointer)
                                .on_click(move |_| open.set(true))
                                .child(
                                    icon(Icon::Sparkles)
                                        .aria_hidden(true)
                                        .size(14.0)
                                        .animation(motion::blink()),
                                )
                                .child(text(labels.working.clone())),
                            NotchPhase::Finished => {
                                let said = said.clone();
                                row()
                                    .named("notch-chat-summary")
                                    .role(Role::Button)
                                    .focusable()
                                    .aria_label({
                                        let said = said.clone();
                                        move || Some(said())
                                    })
                                    .cursor(Cursor::Pointer)
                                    .on_click(move |_| {
                                        pill.cancel();
                                        finished.set(false);
                                        open.set(true);
                                    })
                                    .child(icon(Icon::Check).aria_hidden(true).size(14.0))
                                    .child(text_bound(said).line_clamp(1).min_width(0.0))
                            }
                            NotchPhase::Error => {
                                let failed = failed.clone();
                                let retry = chat.on_retry.clone();
                                let words = labels.try_again.clone();
                                row()
                                    .named("notch-chat-failed")
                                    .child(
                                        icon(Icon::CircleAlert)
                                            .aria_hidden(true)
                                            .size(14.0)
                                            .text_color(move || c.get().status.red.fg),
                                    )
                                    .child(
                                        text_bound(move || failed().unwrap_or_default())
                                            .flex_grow(1.0)
                                            .min_width(0.0)
                                            .line_clamp(1),
                                    )
                                    .when(retry.is_some(), |d| {
                                        d.child(
                                            shadcn::button(shadcn::ButtonVariant::Secondary, shadcn::ButtonSize::Xs)
                                                .named("notch-chat-retry")
                                                .child(words)
                                                .on_click(move |_| call(retry.as_ref(), ())),
                                        )
                                    })
                            }
                            NotchPhase::Open => {
                                let listen = listen.clone();
                                let listen_words = labels.listen.clone();
                                div()
                                    .named("notch-chat-open")
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .width(pct(100.0))
                                    .height(pct(100.0))
                                    .child(
                                        div()
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .gap(8.0)
                                            .padding_x(14.0)
                                            .height(40.0)
                                            .flex_shrink(0.0)
                                            .child(icon(Icon::Sparkles).aria_hidden(true).size(14.0))
                                            .child(
                                                text(labels.thread.clone())
                                                    .flex_grow(1.0)
                                                    .text_size(13.0)
                                                    .font_weight(600),
                                            )
                                            .when(listen.is_some(), |d| {
                                                d.child(super::core::quiet_button(
                                                    c,
                                                    "notch-chat-listen",
                                                    listen_words,
                                                    super::glyphs::mic(),
                                                    move || {
                                                        call(listen.as_ref(), true);
                                                    },
                                                ))
                                            })
                                            .child(
                                                super::core::quiet_button(
                                                    c,
                                                    "notch-chat-collapse",
                                                    labels.collapse.clone(),
                                                    Icon::ChevronUp,
                                                    move || {
                                                        open.set(false);
                                                    },
                                                )
                                                .aria_expanded(Some(true)),
                                            ),
                                    )
                                    .child(thread(
                                        c,
                                        &chat,
                                        ThreadParts::new(
                                            ["notch-chat-thread", "notch-chat-error", "notch-chat-retry"],
                                            labels.thread.clone(),
                                            labels.try_again.clone(),
                                        )
                                        .measure(720.0, 12.0),
                                    ))
                                    .child(div().padding(8.0).flex_shrink(0.0).child(composer(
                                        &chat,
                                        ComposerParts {
                                            label: labels.placeholder.clone(),
                                            placeholder: Value::Fixed(labels.placeholder.clone()),
                                            variant: PromptInputVariant::Default,
                                            field,
                                        },
                                        &sender,
                                    )))
                            }
                        };
                        if *p == NotchPhase::Open {
                            el.into_element()
                        } else {
                            el.animation(motion::fade_in(motion::FAST)).into_element()
                        }
                    }
                }
            };

            let shape = move || notch_shape(phase.get());
            let stop = chat.clone();
            let announce = {
                move || match phase.get() {
                    NotchPhase::Listening => labels.listening.clone(),
                    NotchPhase::Thinking => labels.thinking.clone(),
                    NotchPhase::Finished => said(),
                    NotchPhase::Error => failed().unwrap_or_default(),
                    _ => String::new(),
                }
            };
            let island = move || {
                let stop = stop.clone();
                let c = use_chatcn();
                let inner = inner(c);
                let open_panel = inner(&NotchPhase::Open);
                let content_open = move || phase.get() == NotchPhase::Open;
                div()
                    .named("notch-chat")
                    .interaction(over)
                    .overflow(Overflow::Hidden)
                    .width(move || shape().0)
                    .height(move || shape().1)
                    .radius(move || shape().2)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .background(move || Some(c.get().bg))
                    .text_color(move || c.get().fg)
                    .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Lg))
                    .transition(Properties::WIDTH | Properties::HEIGHT)
                    .duration_ms(if motion::reduced() { 0.0 } else { 300.0 })
                    .ease(motion::EASE_OUT)
                    .on_key_down(move |e: &KeyEvent| {
                        if e.is(NamedKey::Escape) {
                            if !stop.stop() && gui::untrack(is_open) {
                                open.set(false);
                            }
                            return true;
                        }
                        false
                    })
                    .child(
                        div()
                            .width(pct(100.0))
                            .height(pct(100.0))
                            .display(move || if content_open() { Display::Flex } else { Display::None })
                            .inert(move || !content_open())
                            .aria_hidden(move || !content_open())
                            .child(open_panel),
                    )
                    .child(dynamic_view(
                        move || (!content_open()).then(|| phase.get()),
                        move |phase| phase.as_ref().map_or_else(|| div().into_element(), &inner),
                    ))
            };
            let toggle = hotkey.map(|k| k.to_ascii_lowercase().to_string());
            div()
                .named("notch-chat-host")
                .position(Position::Absolute)
                .left(0.0)
                .right(0.0)
                .top(8.0)
                .display(Display::Flex)
                .justify_content(Justify::Center)
                .pass_through()
                .on_window_key(move |e: &KeyEvent| {
                    if hotkey_target.is_some_and(|target| !target.focus_within()) {
                        return false;
                    }
                    let Some(k) = &toggle else { return false };
                    match &e.key {
                        Key::Character(ch) if e.modifiers.primary() && ch.eq_ignore_ascii_case(k) => {
                            if gui::untrack(is_open) {
                                collapse();
                            } else {
                                pill.cancel();
                                finished.set(false);
                                open.set(true);
                            }
                            true
                        }
                        _ => false,
                    }
                })
                .child(shadcn::with_theme(|t| t.scheme = shadcn::Scheme::Dark, island))
                .child(crate::conversation::parts::announcer("notch-chat-said", announce))
        })
        .into_element()
    }
}
