//! Ask popover: ask about a selection without leaving the page. A selection of at least `min_length` characters in
//! the target text offers an Ask button (next in tab order after the content); Ask opens a popover with the quote
//! on top, a question box and the answer streaming in place. Once there is an answer, Continue in a thread hands
//! the quote to `on_promote`. Escape closes it; a click outside closes it too, except while an answer streams.
//!
//! gui gives no geometry for a text range, so the button and the popover sit at the content's end edge rather than
//! at the selection itself (filed with the selection toolbar's gap). The popover is a dialog named by its quote;
//! opening moves focus to the question box, closing returns it to the text. It opens in 200 ms from its edge, and
//! only fades under reduced motion.

use std::rc::Rc;

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Element, Icon, KeyEvent, NamedKey, Role, Signal, TextField, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::core::{Chat, ComposerParts, Sender, ThreadParts, call, chat_setters, composer, thread};
use super::glyphs;
use crate::composer::PromptInputVariant;
use crate::contract::Role as From;
use crate::motion;
use crate::theme::use_chatcn;

/// Every string an ask popover says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AskPopoverLabels {
    /// The Ask button.
    pub ask: String,
    /// The question box's placeholder.
    pub placeholder: String,
    /// Continue in a thread.
    pub promote: String,
    /// Close.
    pub close: String,
    /// Try again.
    pub try_again: String,
    /// The answer log's name.
    pub answer: String,
}

impl Default for AskPopoverLabels {
    fn default() -> Self {
        Self {
            ask: "Ask".to_owned(),
            placeholder: "Ask about this\u{2026}".to_owned(),
            promote: "Continue in a thread".to_owned(),
            close: "Close".to_owned(),
            try_again: "Try again".to_owned(),
            answer: "Answer".to_owned(),
        }
    }
}

/// An ask popover being built.
#[must_use]
pub struct AskPopover {
    content: Element,
    target: Option<TextField>,
    chat: Chat,
    on_ask: Option<Callback<(String, String)>>,
    on_dismiss: Option<Callback<()>>,
    on_promote: Option<Callback<String>>,
    min_length: usize,
    default_quote: Option<String>,
    labels: AskPopoverLabels,
}

/// An ask popover over `content`, the text people select from (give its field with [`AskPopover::target`]).
pub fn ask_popover(content: impl IntoElement) -> AskPopover {
    AskPopover {
        content: content.into_element(),
        target: None,
        chat: Chat::default(),
        on_ask: None,
        on_dismiss: None,
        on_promote: None,
        min_length: 3,
        default_quote: None,
        labels: AskPopoverLabels::default(),
    }
}

impl AskPopover {
    chat_setters!();

    /// The text field whose selection offers Ask (a read-only `text_input` inside the content).
    pub fn target(mut self, field: TextField) -> Self {
        self.target = Some(field);
        self
    }

    /// Hears a question about the quoted text: `(question, quote)`.
    pub fn on_ask(mut self, f: impl Fn(String, String) + 'static) -> Self {
        self.on_ask = Some(Callback::new(move |(q, quote)| f(q, quote)));
        self
    }

    /// Hears the popover closed: start a fresh `messages` list for the next quote.
    pub fn on_dismiss(mut self, f: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows Continue in a thread once there is an answer, which hands on the quote.
    pub fn on_promote(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_promote = Some(Callback::new(f));
        self
    }

    /// The shortest selection, in characters, that offers Ask. Default 3.
    pub fn min_length(mut self, n: usize) -> Self {
        self.min_length = n;
        self
    }

    /// Open on mount with this quote.
    pub fn default_quote(mut self, quote: impl Into<String>) -> Self {
        self.default_quote = Some(quote.into());
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: AskPopoverLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The selection of `field` when it is at least `min` characters of more than space.
#[must_use]
pub fn selected_quote(field: TextField, min: usize) -> Option<String> {
    if !field.is_alive() {
        return None;
    }
    field.edit.with(|e| {
        let (a, b) = e.selection();
        let t = e.text().get(a.min(b)..a.max(b))?;
        (t.chars().count() >= min.max(1) && !t.trim().is_empty()).then(|| t.to_owned())
    })
}

impl IntoElement for AskPopover {
    fn into_element(self) -> Element {
        let Self {
            content,
            target,
            chat,
            on_ask,
            on_dismiss,
            on_promote,
            min_length,
            default_quote,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let quote: Signal<Option<String>> = Signal::new(default_quote.clone());
            let selection = move || target.and_then(|f| selected_quote(f, min_length));
            let field = TextField::new("");
            let busy = chat.busy();
            let labels = Rc::new(labels);
            // Opening moves focus to the question box; closing returns it to the text, whoever closes it.
            let _focus = gui::watch(
                move || quote.get().is_some(),
                move |open, _| {
                    if *open {
                        field.focus.focus();
                    } else if let Some(t) = target {
                        t.focus.focus();
                    }
                },
            );
            let close = {
                let on_dismiss = on_dismiss.clone();
                Rc::new(move || {
                    if quote.get_untracked().is_some() {
                        quote.set(None);
                        call(on_dismiss.as_ref(), ());
                    }
                })
            };
            let ask_button = {
                let labels = labels.clone();
                move || {
                    button(ButtonVariant::Secondary, ButtonSize::Xs)
                        .named("ask-popover-ask")
                        .child(icon(Icon::Sparkles).size(12.0))
                        .child(labels.ask.clone())
                        .on_click(move |_| quote.set(gui::untrack(selection)))
                        .into_element()
                }
            };
            let popover = {
                let chat = chat.clone();
                let close = close.clone();
                let has_promote = on_promote.is_some();
                move || {
                    let ask = on_ask.clone();
                    let sender = Sender::new(&chat, move |q| {
                        let quote_now = gui::untrack(|| quote.get()).unwrap_or_default();
                        call(ask.as_ref(), (q, quote_now));
                    });
                    let promote = on_promote.clone();
                    let messages = chat.messages.clone();
                    let answered = {
                        let busy = chat.busy();
                        move || !busy() && crate::read(&messages).iter().any(|m| m.role == From::Assistant)
                    };
                    let (stop, close_key, close_button) = (chat.clone(), close.clone(), close.clone());
                    div()
                        .named("ask-popover")
                        .role(Role::Dialog)
                        .aria_label(move || quote.get())
                        .position(Position::Absolute)
                        .top(pct(100.0))
                        .right(0.0)
                        .margin_top(8.0)
                        .width(380.0)
                        .max_height(420.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .radius(move || c.get().radius.xl)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .background(move || Some(c.get().bg))
                        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Lg))
                        .overflow(Overflow::Hidden)
                        .animation(if motion::reduced() {
                            motion::fade_in(motion::DISCLOSE)
                        } else {
                            motion::enter(motion::DISCLOSE)
                        })
                        .on_key_down(move |e: &KeyEvent| {
                            if e.is(NamedKey::Escape) {
                                if !stop.stop() {
                                    close_key();
                                }
                                return true;
                            }
                            false
                        })
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(8.0)
                                .padding(12.0)
                                .border_bottom(1.0)
                                .border_color(move || c.get().border)
                                .child(
                                    icon(glyphs::quote())
                                        .size(12.0)
                                        .flex_shrink(0.0)
                                        .margin_top(3.0)
                                        .text_color(move || c.get().fg_subtle),
                                )
                                .child(
                                    text_bound(move || quote.get().unwrap_or_default())
                                        .named("ask-popover-quote")
                                        .flex_grow(1.0)
                                        .min_width(0.0)
                                        .line_clamp(3)
                                        .text_size(13.0)
                                        .text_color(move || c.get().fg_muted),
                                )
                                .child(super::core::quiet_button(
                                    c,
                                    "ask-popover-close",
                                    labels.close.clone(),
                                    Icon::X,
                                    move || close_button(),
                                )),
                        )
                        .child(
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .height(220.0)
                                .child(thread(
                                    c,
                                    &chat,
                                    ThreadParts {
                                        names: ["ask-popover-thread", "ask-popover-error", "ask-popover-retry"],
                                        label: labels.answer.clone(),
                                        try_again: labels.try_again.clone(),
                                        max_width: 720.0,
                                        gap: 12.0,
                                        empty: None,
                                        dim: None,
                                        below: None,
                                        overlay: None,
                                        parts: None,
                                    },
                                )),
                        )
                        .child(show(move || has_promote && answered(), {
                            let promote_label = labels.promote.clone();
                            move || {
                                let promote = promote.clone();
                                div().padding_x(12.0).child(
                                    button(ButtonVariant::Ghost, ButtonSize::Xs)
                                        .named("ask-popover-promote")
                                        .child(promote_label.clone())
                                        .on_click(move |_| {
                                            if let Some(q) = quote.get_untracked() {
                                                call(promote.as_ref(), q);
                                            }
                                        }),
                                )
                            }
                        }))
                        .child(div().padding(8.0).child(composer(
                            &chat,
                            ComposerParts {
                                label: labels.placeholder.clone(),
                                placeholder: Value::Fixed(labels.placeholder.clone()),
                                variant: PromptInputVariant::Minimal,
                                field,
                            },
                            &sender,
                        )))
                }
            };
            let outside = {
                move || {
                    let close = close.clone();
                    let busy = busy.clone();
                    div()
                        .named("ask-popover-outside")
                        .position(Position::Absolute)
                        .inset(0.0)
                        .on_click(move |_| {
                            // A click outside never cuts off an answer that is still arriving.
                            if !gui::untrack(&busy) {
                                close();
                            }
                        })
                }
            };
            div()
                .named("ask-popover-host")
                .position(Position::Relative)
                .child(content)
                .child(show(move || quote.get().is_some(), outside))
                .child(
                    div()
                        .display(Display::Flex)
                        .justify_content(Justify::End)
                        .min_height(28.0)
                        .padding_top(4.0)
                        .child(show(move || quote.get().is_none() && selection().is_some(), ask_button)),
                )
                .child(show(move || quote.get().is_some(), popover))
        })
        .into_element()
    }
}
