//! What every chat layout shares: the chat it is given (messages, status, error, stop and retry, the draft), the
//! thread drawn from it with a failed answer's Try again, the starters of an empty thread, and the composer.
//!
//! The thread is the kit's [`conversation`] of [`message`]s with their [`message_parts`]; the composer is
//! [`prompt_input`]. A layout arranges them; it does not redraw them.

use std::rc::Rc;

use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Computed, Div, Element, Icon, Live, Model, Role, TextField, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::composer::{PromptEditor, PromptInput, PromptInputProps, PromptInputVariant, SendStatus, prompt_input};
use crate::contract::{ChatcnMessage, Role as From};
use crate::conversation::{
    ConversationProps, MessagePartsProps, MessageProps, MessageState, Suggestion, conversation, message, message_parts,
    suggestions,
};
use crate::motion;
use crate::stream::StreamStatus;
use crate::theme::ChatcnHandle;

/// Call `f` with `v` when there is one.
pub(crate) fn call<T: 'static>(f: Option<&Callback<T>>, v: T) {
    if let Some(f) = f {
        let _ = f.call(v);
    }
}

/// A quiet 28 px icon button named `label` that calls `f`.
pub(crate) fn quiet_button(c: ChatcnHandle, name: &'static str, label: String, g: Icon, f: impl Fn() + 'static) -> Div {
    crate::conversation::parts::icon_button(
        c,
        name,
        28.0,
        move || label.clone(),
        crate::conversation::parts::glyph(g),
    )
    .on_click(move |_| f())
}

/// A quiet 28 px icon button whose name follows `label` (tracked).
pub(crate) fn icon_button_bound(
    c: ChatcnHandle,
    name: &'static str,
    label: impl Fn() -> String + 'static,
    g: Icon,
) -> Div {
    crate::conversation::parts::icon_button(c, name, 28.0, label, crate::conversation::parts::glyph(g))
}

/// The draft as the caller gives it: controlled (`model`, `value`) or kept by the composer (`default_value`).
#[derive(Clone, Default)]
pub(crate) struct Draft {
    pub(crate) model: Option<Model<String>>,
    pub(crate) value: Option<Value<String>>,
    pub(crate) default: String,
    pub(crate) on_change: Option<Callback<String>>,
}

impl Draft {
    /// `input` with this draft wired in.
    pub(crate) fn apply(self, input: PromptInput) -> PromptInput {
        let mut input = input.default_value(self.default);
        if let Some(m) = self.model {
            input = input.model(m);
        }
        if let Some(v) = self.value {
            input = input.value(move || crate::read(&v));
        }
        if let Some(f) = self.on_change {
            input = input.on_value_change(f);
        }
        input
    }
}

/// The chat a layout is given.
#[derive(Clone)]
pub(crate) struct Chat {
    pub(crate) messages: Value<Vec<ChatcnMessage>>,
    pub(crate) status: Value<StreamStatus>,
    pub(crate) error: Value<Option<String>>,
    pub(crate) on_stop: Option<Callback<()>>,
    pub(crate) on_retry: Option<Callback<()>>,
    pub(crate) disabled: Value<bool>,
    pub(crate) suggestions: Value<Vec<String>>,
    pub(crate) draft: Draft,
}

impl Default for Chat {
    fn default() -> Self {
        Self {
            messages: Value::Fixed(Vec::new()),
            status: Value::Fixed(StreamStatus::Ready),
            error: Value::Fixed(None),
            on_stop: None,
            on_retry: None,
            disabled: Value::Fixed(false),
            suggestions: Value::Fixed(Vec::new()),
            draft: Draft::default(),
        }
    }
}

impl Chat {
    /// The status now (tracked where it is called).
    pub(crate) fn status(&self) -> impl Fn() -> StreamStatus + Clone + 'static {
        let s = self.status.clone();
        move || crate::read(&s)
    }

    /// Whether an answer is on its way (tracked).
    pub(crate) fn busy(&self) -> impl Fn() -> bool + Clone + 'static {
        let s = self.status();
        move || s().is_busy()
    }

    /// The error shown now: only while the status is `Error` (tracked).
    pub(crate) fn failed(&self) -> impl Fn() -> Option<String> + Clone + 'static {
        let (s, e) = (self.status(), self.error.clone());
        move || (s() == StreamStatus::Error).then(|| crate::read(&e).unwrap_or_default())
    }

    /// Whether there are no messages (tracked).
    pub(crate) fn empty(&self) -> impl Fn() -> bool + Clone + 'static {
        let m = self.messages.clone();
        move || crate::read(&m).is_empty()
    }

    /// Stop the answer, when one is on its way and a handler is given. Whether it stopped.
    pub(crate) fn stop(&self) -> bool {
        if gui::untrack(|| crate::read(&self.status)).is_busy() && self.on_stop.is_some() {
            call(self.on_stop.as_ref(), ());
            return true;
        }
        false
    }
}

/// The one gate every way of sending goes through (the composer, a starter, a follow up): not disabled, no answer on
/// its way, not empty, and nothing sent that the status has not moved on from yet. The last holds when the caller
/// controls the status and has not updated it: a second Enter is not a second send.
#[derive(Clone)]
pub(crate) struct Sender {
    chat: Chat,
    pending: gui::Signal<bool>,
    deliver: Rc<dyn Fn(String)>,
    steer: bool,
}

impl Sender {
    /// Sends while an answer is on its way too (a steer never waits for the run).
    pub(crate) fn steering(mut self) -> Self {
        self.steer = true;
        self
    }

    /// A gate for `chat` that hands accepted text to `deliver`. Make it in the setup of the scope that owns it.
    pub(crate) fn new(chat: &Chat, deliver: impl Fn(String) + 'static) -> Self {
        Self::watching(chat, || 0, deliver)
    }

    /// [`Self::new`], where a change of `answered` (a count of the layout's own data: events, nodes) also answers
    /// a send.
    pub(crate) fn watching(
        chat: &Chat,
        answered: impl Fn() -> usize + 'static,
        deliver: impl Fn(String) + 'static,
    ) -> Self {
        let pending = gui::Signal::new(false);
        let (status, messages) = (chat.status.clone(), chat.messages.clone());
        // Any move of the status or the thread answers the send: the gate opens again.
        let _answered = gui::watch(
            move || (crate::read(&status), crate::read(&messages).len(), answered()),
            move |_, _| {
                if pending.get_untracked() {
                    pending.set(false);
                }
            },
        );
        Self {
            chat: chat.clone(),
            pending,
            deliver: Rc::new(deliver),
            steer: false,
        }
    }

    /// Whether a send would be accepted now (tracked).
    pub(crate) fn can_send(&self) -> bool {
        !crate::read(&self.chat.disabled)
            && (self.steer || !crate::read(&self.chat.status).is_busy())
            && !self.pending.get()
    }

    /// Send `text` if the gate allows it. Whether it was accepted.
    pub(crate) fn send(&self, text: String) -> bool {
        if text.trim().is_empty() || !gui::untrack(|| self.can_send()) {
            return false;
        }
        self.pending.set(true);
        (self.deliver)(text);
        true
    }
}

/// The chat setters every layout takes, on a builder with a `chat: Chat` field.
macro_rules! chat_setters {
    () => {
        /// The thread, in the kit's message contract (a value or a closure).
        pub fn messages<M>(mut self, messages: impl gui::value::IntoValue<Vec<crate::ChatcnMessage>, M>) -> Self {
            self.chat.messages = messages.into_value();
            self
        }

        /// Ready, submitted, streaming or failed (a value or a closure): Send becomes Stop while busy.
        pub fn status<M>(mut self, status: impl gui::value::IntoValue<crate::StreamStatus, M>) -> Self {
            self.chat.status = status.into_value();
            self
        }

        /// What failed, shown with Try again while the status is `Error` (a value or a closure).
        pub fn error<M>(mut self, error: impl gui::value::IntoValue<Option<String>, M>) -> Self {
            self.chat.error = error.into_value();
            self
        }

        /// Stop the answer (Stop, Escape).
        pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
            self.chat.on_stop = Some(gui::Callback::new(move |()| f()));
            self
        }

        /// Try again after a failed answer.
        pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
            self.chat.on_retry = Some(gui::Callback::new(move |()| f()));
            self
        }

        /// Nothing can be sent (a value or a closure).
        pub fn disabled<M>(mut self, disabled: impl gui::value::IntoValue<bool, M>) -> Self {
            self.chat.disabled = disabled.into_value();
            self
        }

        /// The draft is the caller's, both ways.
        pub fn model(mut self, model: impl Into<gui::Model<String>>) -> Self {
            self.chat.draft.model = Some(model.into());
            self
        }

        /// The draft is the caller's value; edits only call `on_value_change`.
        pub fn value<M>(mut self, value: impl gui::value::IntoValue<String, M>) -> Self {
            self.chat.draft.value = Some(value.into_value());
            self
        }

        /// The draft starts as `text`, kept by the layout.
        pub fn default_value(mut self, text: impl Into<String>) -> Self {
            self.chat.draft.default = text.into();
            self
        }

        /// Hears every change of the draft.
        pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
            self.chat.draft.on_change = Some(gui::Callback::new(f));
            self
        }
    };
}
pub(crate) use chat_setters;

/// The suggestions setter, for layouts with starters.
macro_rules! suggestion_setter {
    () => {
        /// Starter questions in the empty state (a value or a closure); picking one sends it.
        pub fn suggestions<M>(mut self, items: impl gui::value::IntoValue<Vec<String>, M>) -> Self {
            self.chat.suggestions = items.into_value();
            self
        }
    };
}
pub(crate) use suggestion_setter;

/// What a thread shows besides the turns.
pub(crate) struct ThreadParts {
    /// The node names of the thread, its error and its Try again.
    pub(crate) names: [&'static str; 3],
    /// The log's name.
    pub(crate) label: String,
    /// Try again's words.
    pub(crate) try_again: String,
    /// The widest the column grows, in px.
    pub(crate) max_width: f32,
    /// The room between turns, in px.
    pub(crate) gap: f32,
    /// Drawn over the empty thread.
    pub(crate) empty: Option<Rc<dyn Fn() -> Element>>,
    /// Whether the turn with this id steps back (tracked; only its opacity changes).
    pub(crate) dim: Option<Dim>,
    /// Drawn under each turn, inside its message (a thread link).
    pub(crate) below: Option<Below>,
    /// Built inside the conversation, over it.
    pub(crate) overlay: Option<Slot>,
    /// How an answer's parts draw (citations, a data part).
    pub(crate) parts: Option<Parts>,
}

/// Changes the props an answer's parts draw with, from its message.
pub(crate) type Parts = Rc<dyn Fn(Computed<ChatcnMessage>, MessagePartsProps) -> MessagePartsProps>;

/// Drawn under a turn from its message and the pointer and focus over the whole turn.
pub(crate) type Below = Rc<dyn Fn(Computed<ChatcnMessage>, Interaction) -> Element>;

/// A part the caller draws (a header, a sidebar), built where it is shown.
pub(crate) type Slot = Rc<dyn Fn() -> Element>;

/// Whether the turn with an id steps back.
pub(crate) type Dim = Rc<dyn Fn(&str) -> bool>;

impl ThreadParts {
    /// A thread named `names`, its log named `label`, with the kit's measure and no empty state.
    pub(crate) fn new(names: [&'static str; 3], label: impl Into<String>, try_again: impl Into<String>) -> Self {
        Self {
            names,
            label: label.into(),
            try_again: try_again.into(),
            max_width: 720.0,
            gap: 16.0,
            empty: None,
            dim: None,
            below: None,
            overlay: None,
            parts: None,
        }
    }

    /// Drawn over the thread while it is empty (starters).
    pub(crate) fn empty(mut self, f: impl Fn() -> Element + 'static) -> Self {
        self.empty = Some(Rc::new(f));
        self
    }

    /// How an answer's parts draw.
    pub(crate) fn parts(
        mut self,
        f: impl Fn(Computed<ChatcnMessage>, MessagePartsProps) -> MessagePartsProps + 'static,
    ) -> Self {
        self.parts = Some(Rc::new(f));
        self
    }

    /// Built inside the conversation, over it (reads `use_conversation`).
    pub(crate) fn overlay<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.overlay = Some(Rc::new(move || f().into_element()));
        self
    }

    /// Drawn under each turn.
    pub(crate) fn below<E: IntoElement>(
        mut self,
        f: impl Fn(Computed<ChatcnMessage>, Interaction) -> E + 'static,
    ) -> Self {
        self.below = Some(Rc::new(move |m, over| f(m, over).into_element()));
        self
    }

    /// The column's widest and the room between turns, in px.
    pub(crate) fn measure(mut self, max_width: f32, gap: f32) -> Self {
        self.max_width = max_width;
        self.gap = gap;
        self
    }

    /// Which turns step back.
    pub(crate) fn dim(mut self, f: impl Fn(&str) -> bool + 'static) -> Self {
        self.dim = Some(Rc::new(f));
        self
    }
}

/// The turn of `m` in a thread whose newest turn is `last` and whose status is `busy`.
pub(crate) fn turn(
    m: Computed<ChatcnMessage>,
    last: Computed<Option<String>>,
    busy: Computed<bool>,
    below: Option<&Below>,
    parts: Option<&Parts>,
) -> Element {
    // A role is the message's for its whole life under its id.
    let from = gui::untrack(|| m.with(|x| x.role));
    let streaming =
        Computed::new(move || busy.get() && from == From::Assistant && last.get() == Some(m.with(|x| x.id.clone())));
    let props = MessageProps::new(from).state(move || {
        if streaming.get() {
            MessageState::Streaming
        } else {
            MessageState::Done
        }
    });
    let msg = if from == From::User {
        message(props).text(move || m.with(ChatcnMessage::text))
    } else {
        let p = MessagePartsProps::new(move || m.get()).streaming(move || streaming.get());
        message(props).content(message_parts(match parts {
            Some(f) => f(m, p),
            None => p,
        }))
    };
    match below {
        // Below the message, not in its hover-revealed actions row: the part is always there to Tab to.
        Some(b) => {
            let over = Interaction::new();
            div()
                .interaction(over)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(msg)
                .child(b(m, over))
                .into_element()
        }
        None => msg.into_element(),
    }
}

/// [`turn`], stepping back to 35% while `dim` says so for its id. Readers still hear it at full contrast.
fn dimmed_turn(
    m: Computed<ChatcnMessage>,
    last: Computed<Option<String>>,
    busy: Computed<bool>,
    dim: Option<Dim>,
    below: Option<&Below>,
    parts: Option<&Parts>,
) -> Element {
    match dim {
        None => turn(m, last, busy, below, parts),
        Some(dim) => div()
            .named("chat-layout-turn")
            .opacity(move || if m.with(|x| dim(&x.id)) { 0.35 } else { 1.0 })
            .transition(Properties::OPACITY)
            .duration_ms(move || if motion::reduced() { 0.0 } else { 500.0 })
            .child(turn(m, last, busy, below, parts))
            .into_element(),
    }
}

/// The newest message's id and whether an answer is on its way, for [`turn`].
pub(crate) fn thread_state(chat: &Chat) -> (Computed<Option<String>>, Computed<bool>) {
    let messages = chat.messages.clone();
    let last = Computed::new(move || crate::read(&messages).last().map(|m| m.id.clone()));
    let busy = chat.busy();
    (last, Computed::new(busy))
}

/// The thread: the turns, then a failed answer with Try again, and `parts.empty` over it while there are none.
pub(crate) fn thread(c: ChatcnHandle, chat: &Chat, parts: ThreadParts) -> Div {
    let ThreadParts {
        names: [name, error, retry],
        label,
        try_again,
        max_width,
        gap,
        empty,
        dim,
        below,
        overlay,
        parts,
    } = parts;
    let (last, busy) = thread_state(chat);
    let list = conversation(
        ConversationProps::default().label(label).max_width(max_width).gap(gap),
        {
            let messages = chat.messages.clone();
            move || crate::read(&messages)
        },
        move |m| dimmed_turn(m, last, busy, dim.clone(), below.as_ref(), parts.as_ref()),
    );
    let list = match overlay {
        Some(o) => list.overlay(move || o()),
        None => list,
    };
    let is_empty = chat.empty();
    div()
        .named(name)
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .min_height(0.0)
        .child(div().flex_grow(1.0).min_height(0.0).display(Display::Flex).child(list))
        .child(error_row(c, chat, [error, retry], try_again))
        .child(show(
            {
                let some = empty.is_some();
                move || is_empty() && some
            },
            move || {
                div()
                    .position(Position::Absolute)
                    .inset(0.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .justify_content(Justify::End)
                    .padding(16.0)
                    .children(empty.as_ref().map(|e| e()))
            },
        ))
}

/// A failed answer: the icon, what failed in words, and Try again when a handler is given. Read as it appears.
pub(crate) fn error_row(
    c: ChatcnHandle,
    chat: &Chat,
    [name, retry_name]: [&'static str; 2],
    try_again: String,
) -> Element {
    let failed = chat.failed();
    let retry = chat.on_retry.clone();
    let has_retry = retry.is_some();
    show(
        {
            let failed = failed.clone();
            move || failed().is_some()
        },
        move || {
            let failed = failed.clone();
            let retry = retry.clone();
            div()
                .named(name)
                .role(Role::Alert)
                .aria_live(Live::Assertive)
                .display(Display::Flex)
                .gap(8.0)
                .padding_x(16.0)
                .padding_y(8.0)
                .text_size(13.0)
                .child(
                    icon(Icon::CircleAlert)
                        .size(14.0)
                        .flex_shrink(0.0)
                        .margin_top(2.0)
                        .text_color(move || c.get().status.red.fg),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::Start)
                        .gap(8.0)
                        .min_width(0.0)
                        .child(text_bound(move || failed().unwrap_or_default()).text_color(move || c.get().fg))
                        .when(has_retry, |d| {
                            d.child(
                                button(ButtonVariant::Outline, ButtonSize::Xs)
                                    .named(retry_name)
                                    .child(icon(Icon::RotateCcw).size(12.0))
                                    .child(try_again.clone())
                                    .on_click(move |_| call(retry.as_ref(), ())),
                            )
                        }),
                )
        },
    )
    .into_element()
}

/// Starters under a heading; picking one calls `pick` with its text.
pub(crate) fn starters(items: Value<Vec<String>>, heading: String, sender: &Sender) -> Element {
    let sender = sender.clone();
    suggestions(move || crate::read(&items).into_iter().map(Suggestion::new).collect::<Vec<_>>())
        .label(heading)
        .on_select(move |q| {
            let _ = sender.send(q);
        })
        .into_element()
}

/// What a composer shows.
pub(crate) struct ComposerParts {
    /// Its name for a reader.
    pub(crate) label: String,
    /// The placeholder (a value or a closure).
    pub(crate) placeholder: Value<String>,
    /// The look.
    pub(crate) variant: PromptInputVariant,
    /// The text field, so the layout can focus it.
    pub(crate) field: TextField,
}

/// The composer: the draft, Send that becomes Stop while busy, and no attach button. `send` hears the text.
pub(crate) fn composer(chat: &Chat, parts: ComposerParts, sender: &Sender) -> Element {
    let ComposerParts {
        label,
        placeholder,
        variant,
        field,
    } = parts;
    let status = chat.status();
    let disabled = chat.disabled.clone();
    let stop = chat.on_stop.clone();
    let controlled = chat.draft.model.is_some() || chat.draft.value.is_some();
    let sender = sender.clone();
    let props = PromptInputProps::default()
        .status(move || SendStatus::from(status()))
        .disabled(move || crate::read(&disabled))
        .placeholder(move || crate::read(&placeholder))
        .label(label)
        .variant(variant)
        // The draft clears only when the send was accepted (and only when it is the layout's own).
        .clear_on_submit(false)
        .on_submit(move |s| {
            if sender.send(s.text) && !controlled {
                field.set_text("");
            }
        })
        .on_stop(move || call(stop.as_ref(), ()));
    chat.draft
        .clone()
        .apply(prompt_input(props))
        .tools(div)
        .editor(PromptEditor::default().field(field))
        .into_element()
}
