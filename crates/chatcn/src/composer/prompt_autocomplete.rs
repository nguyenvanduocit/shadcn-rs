//! Prompt autocomplete: the composer with a ghost completion after the caret. Tab takes all of it, Cmd/Ctrl+Right
//! the next word, Alt+] and Alt+[ cycle the suggestions, Escape hides it for this text (a second Escape stops a
//! reply), Enter sends what was typed (the ghost is never sent). Everything else is [`prompt_input`]'s.
//!
//! The completion is asked through `on_complete` after `debounce` ms of quiet, from `min_length` characters, with
//! the caret at the end, never while an input method composes or a reply streams. The caller answers through the
//! [`CompletionRequest`] whenever it likes (at once, or after a search); an answer to a text that has changed since
//! is dropped, answers are kept in a small cache, and typing the next letters of a suggestion keeps the rest in place
//! without asking again. No answer is silent: the composer works as usual.
//!
//! The ghost is drawn in the text's own box, after the same words drawn transparent (as chatcn's mirror does), so it
//! lands exactly where the caret is. A polite live region reads a suggestion once when it arrives.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Element, Key, KeyEvent, Live, NamedKey, Role, Signal, TextField, div, span, text, text_bound, text_spans,
};

use super::prompt_input::{PromptEditor, PromptInputHandle, PromptInputProps, TextBox, prompt_input};
use super::send_button::SendStatus;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How a suggestion was taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AcceptHow {
    /// Tab: all of it.
    All,
    /// Cmd/Ctrl+Right: the next word.
    Word,
}

/// One ask for a completion: the text before the caret, and where the answer goes.
#[derive(Clone)]
pub struct CompletionRequest {
    text: String,
    id: u64,
    sink: Signal<Answer>,
    asked: Signal<u64>,
}

/// The latest answer: the request it answers, the text it was for, the suggestions.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct Answer {
    id: u64,
    text: String,
    suggestions: Vec<String>,
}

impl CompletionRequest {
    /// The text before the caret.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether this ask is still the latest (the text has not changed since): the abort signal.
    #[must_use]
    pub fn is_current(&self) -> bool {
        self.asked.is_alive() && self.asked.get_untracked() == self.id
    }

    /// Answer with what comes after the text: one suggestion or a few to cycle. Dropped once the text has changed.
    pub fn answer(&self, suggestions: Vec<String>) {
        if !self.is_current() {
            return;
        }
        let suggestions: Vec<String> = suggestions.into_iter().filter(|s| !s.trim().is_empty()).collect();
        self.sink.set(Answer {
            id: self.id,
            text: self.text.clone(),
            suggestions,
        });
    }
}

/// Every string the element shows or says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PromptAutocompleteLabels {
    /// The key hint for taking all of it.
    pub accept: String,
    /// The key hint for one word.
    pub next_word: String,
    /// What the live region says before a suggestion.
    pub suggestion: String,
    /// What it says after.
    pub how_to_take: String,
}

impl Default for PromptAutocompleteLabels {
    fn default() -> Self {
        Self {
            accept: "Accept".to_owned(),
            next_word: "Next word".to_owned(),
            suggestion: "Suggestion:".to_owned(),
            how_to_take: "Press Tab to accept.".to_owned(),
        }
    }
}

/// What the autocomplete composer shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct PromptAutocompleteProps {
    /// The composer underneath: status, disabled, placeholder, `on_submit`, `on_stop`, files.
    pub prompt: PromptInputProps,
    /// Asked for what comes after the text.
    pub on_complete: Option<Callback<CompletionRequest>>,
    /// Ms of quiet before asking.
    pub debounce: u64,
    /// Ask only from this many characters.
    pub min_length: usize,
    /// Hears what was taken and how.
    pub on_accept: Option<Callback<(String, AcceptHow)>>,
    /// Every string.
    pub labels: PromptAutocompleteLabels,
    /// The key hints under the composer.
    pub show_hints: Value<bool>,
}

impl Default for PromptAutocompleteProps {
    fn default() -> Self {
        Self {
            prompt: PromptInputProps::default(),
            on_complete: None,
            debounce: 160,
            min_length: 3,
            on_accept: None,
            labels: PromptAutocompleteLabels::default(),
            show_hints: Value::Fixed(true),
        }
    }
}

impl PromptAutocompleteProps {
    setters!(prompt: PromptInputProps, debounce: u64, min_length: usize, labels: PromptAutocompleteLabels);

    /// Set [`on_complete`](Self::on_complete).
    #[must_use]
    pub fn on_complete(mut self, f: impl Fn(CompletionRequest) + 'static) -> Self {
        self.on_complete = Some(Callback::new(f));
        self
    }

    /// Set [`on_accept`](Self::on_accept).
    #[must_use]
    pub fn on_accept(mut self, f: impl Fn(String, AcceptHow) + 'static) -> Self {
        self.on_accept = Some(Callback::new(move |(t, h)| f(t, h)));
        self
    }

    /// Set [`show_hints`](Self::show_hints): a value or a closure.
    #[must_use]
    pub fn show_hints<M>(mut self, shown: impl IntoValue<bool, M>) -> Self {
        self.show_hints = shown.into_value();
        self
    }
}

/// An autocomplete composer being built.
#[must_use]
pub struct PromptAutocomplete {
    props: PromptAutocompleteProps,
    default_value: String,
}

/// An autocomplete composer. Names: `prompt-autocomplete`, the ghost `prompt-autocomplete-ghost`.
pub fn prompt_autocomplete(props: PromptAutocompleteProps) -> PromptAutocomplete {
    PromptAutocomplete {
        props,
        default_value: String::new(),
    }
}

impl PromptAutocomplete {
    /// The draft it starts with.
    pub fn default_value(mut self, text: impl Into<String>) -> Self {
        self.default_value = text.into();
        self
    }
}

/// The ghost's state.
#[derive(Clone, Copy)]
struct Ghost {
    field: TextField,
    answer: Signal<Answer>,
    /// Which suggestion shows.
    pick: Signal<usize>,
    /// The text Escape hid the ghost for.
    hidden_for: Signal<Option<String>>,
    status: Signal<SendStatus>,
}

impl Ghost {
    /// What shows after the caret now (tracked): the rest of the picked suggestion past what was typed into it.
    fn rest(&self) -> Option<String> {
        let (text, ok) = self.field.edit.with(|e| {
            (
                e.text().to_owned(),
                !e.has_selection() && e.preedit().is_none() && e.caret == e.text().len(),
            )
        });
        if !ok || self.status.get() != SendStatus::Idle || self.hidden_for.with(|h| h.as_deref() == Some(&text)) {
            return None;
        }
        self.answer.with(|a| {
            let typed = text.strip_prefix(a.text.as_str())?;
            let n = a.suggestions.len();
            let s = a.suggestions.get(self.pick.get().checked_rem(n)?)?;
            let rest = s.strip_prefix(typed)?;
            (!rest.is_empty()).then(|| rest.to_owned())
        })
    }

    /// The suggestions' count and which shows.
    fn place(&self) -> (usize, usize) {
        let n = self.answer.with(|a| a.suggestions.len());
        (n, self.pick.get().checked_rem(n).unwrap_or(0))
    }
}

/// The next word of `rest`: leading spaces and the word after them.
fn next_word(rest: &str) -> &str {
    let lead = rest.len().saturating_sub(rest.trim_start().len());
    let word = rest.get(lead..).unwrap_or("");
    let end = word.find(char::is_whitespace).unwrap_or(word.len());
    rest.get(..lead.saturating_add(end)).unwrap_or(rest)
}

impl IntoElement for PromptAutocomplete {
    fn into_element(self) -> Element {
        let Self { props, default_value } = self;
        once::component(move || {
            let c = use_chatcn();
            let field = TextField::new(default_value.clone());
            let status_value = props.prompt.status.clone();
            let ghost = Ghost {
                field,
                answer: Signal::new(Answer::default()),
                pick: Signal::new(0),
                hidden_for: Signal::new(None),
                status: Signal::new(SendStatus::Idle),
            };
            gui::watch(move || crate::read(&status_value), move |s, _| ghost.status.set(*s));
            let asked = Signal::new(0_u64);
            let cache: Signal<Vec<Answer>> = Signal::new(Vec::new());
            let timer = Signal::new(None::<gui::clock::TimerId>);
            // Keep answers in a small cache, newest first.
            gui::watch(
                move || ghost.answer.get(),
                move |a, _| {
                    if !a.suggestions.is_empty() {
                        cache.update(|c| {
                            c.retain(|x| x.text != a.text);
                            c.insert(0, a.clone());
                            c.truncate(24);
                        });
                    }
                },
            );
            let source = Rc::new(props.clone());
            let ask_source = Rc::clone(&source);
            // Every change of the text: keep a suggestion typed into, else ask again after a pause.
            gui::watch(
                move || field.text(),
                move |text, _| {
                    if let Some(t) = timer.get_untracked() {
                        gui::clock::cancel(t);
                    }
                    let id = asked.get_untracked().wrapping_add(1);
                    asked.set(id);
                    if ghost.pick.get_untracked() != 0 && gui::untrack(|| ghost.rest()).is_none() {
                        ghost.pick.set(0);
                    }
                    if gui::untrack(|| ghost.rest()).is_some() {
                        return;
                    }
                    if let Some(hit) = cache.with_untracked(|c| c.iter().find(|a| a.text == *text).cloned()) {
                        ghost.answer.set(hit);
                        return;
                    }
                    let at_end = field
                        .edit
                        .with_untracked(|e| e.caret == e.text().len() && e.preedit().is_none());
                    if text.chars().count() < ask_source.min_length || !at_end {
                        return;
                    }
                    let Some(f) = ask_source.on_complete.clone() else {
                        return;
                    };
                    let request = CompletionRequest {
                        text: text.clone(),
                        id,
                        sink: ghost.answer,
                        asked,
                    };
                    timer.set(Some(gui::clock::after(
                        Duration::from_millis(ask_source.debounce),
                        move || {
                            if request.is_current() && ghost.status.get_untracked() == SendStatus::Idle {
                                let _ = f.call(request.clone());
                            }
                        },
                    )));
                },
            );
            let take = {
                let source = Rc::clone(&source);
                move |how: AcceptHow| -> bool {
                    let Some(rest) = gui::untrack(|| ghost.rest()) else {
                        return false;
                    };
                    let piece = match how {
                        AcceptHow::All => rest.as_str(),
                        AcceptHow::Word => next_word(&rest),
                    }
                    .to_owned();
                    // In as typing: the field's own edit, so the composer's model follows.
                    field.edit.update(|e| e.insert(&piece));
                    if let Some(f) = &source.on_accept {
                        let _ = f.call((piece, how));
                    }
                    true
                }
            };
            let keys = move |_: &PromptInputHandle, ev: &KeyEvent| {
                let m = ev.modifiers;
                if ev.is(NamedKey::Tab) && !m.shift && !m.primary() && !m.alt {
                    return take(AcceptHow::All);
                }
                if ev.is(NamedKey::ArrowRight) && m.primary() && !m.shift {
                    return take(AcceptHow::Word);
                }
                if let Key::Character(ch) = &ev.key
                    && m.alt
                    && (ch == "]" || ch == "[" || ch == "\u{2018}" || ch == "\u{201c}")
                {
                    let (n, at) = gui::untrack(|| ghost.place());
                    if n < 2 {
                        return false;
                    }
                    let up = ch == "]" || ch == "\u{2018}";
                    ghost.pick.set(if up {
                        at.saturating_add(1).checked_rem(n).unwrap_or(0)
                    } else {
                        at.checked_sub(1).unwrap_or(n.saturating_sub(1))
                    });
                    return true;
                }
                if ev.is(NamedKey::Escape) && gui::untrack(|| ghost.rest()).is_some() {
                    ghost.hidden_for.set(Some(field.text()));
                    return true;
                }
                false
            };
            let editor = PromptEditor::default()
                .field(field)
                .keys(keys)
                .over(move |b| ghost_text(c, ghost, b));
            let composer = prompt_input(props.prompt.clone())
                .default_value(default_value.clone())
                .editor(editor);
            let labels = props.labels.clone();
            let said = move || {
                ghost.answer.with(|a| {
                    a.suggestions.first().map_or_else(String::new, |s| {
                        format!("{} {}. {}", labels.suggestion, s.trim(), labels.how_to_take)
                    })
                })
            };
            let hints = props.show_hints.clone();
            let l = props.labels;
            div()
                .named("prompt-autocomplete")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .width(pct(100.0))
                .min_width(0.0)
                .child(composer)
                .child(show(
                    move || crate::read(&hints) && ghost.rest().is_some(),
                    move || footnote(c, ghost, &l),
                ))
                .child(
                    text_bound(said)
                        .named("prompt-autocomplete-said")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .position(Position::Absolute)
                        .size(0.0)
                        .overflow(Overflow::Hidden),
                )
        })
        .into_element()
    }
}

/// The ghost after the words: the same text transparent, then the rest in the ghost gray and a Tab badge.
fn ghost_text(c: ChatcnHandle, ghost: Ghost, b: TextBox) -> Element {
    text_spans(move || {
        let t = c.get();
        match ghost.rest() {
            Some(rest) => vec![
                span(ghost.field.text()).text_color(gui::Color::TRANSPARENT),
                span(rest).text_color(t.fg_subtle),
            ],
            None => Vec::new(),
        }
    })
    .named("prompt-autocomplete-ghost")
    .aria_hidden(true)
    .padding_x(b.pad_x)
    .padding_top(b.pad_top)
    .text_size(b.size)
    .line_height(LineHeight::Px(b.line))
    .into_element()
}

/// The key hints under the composer, while a suggestion shows.
fn footnote(c: ChatcnHandle, ghost: Ghost, l: &PromptAutocompleteLabels) -> gui::Div {
    let keys = |ks: &[&str], label: String| {
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .child(shadcn::kbd_group().children(ks.iter().map(|k| shadcn::kbd().child(text((*k).to_owned())))))
            .child(text(label))
    };
    let primary = if cfg!(target_os = "macos") { "\u{2318}" } else { "Ctrl" };
    let alt = if cfg!(target_os = "macos") { "\u{2325}" } else { "Alt" };
    div()
        .named("prompt-autocomplete-hints")
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(16.0)
        .padding_x(4.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_subtle)
        .child(keys(&["Tab"], l.accept.clone()))
        .child(keys(&[primary, "\u{2192}"], l.next_word.clone()))
        .child(show(
            move || ghost.place().0 > 1,
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .margin_left(Length::Auto)
                    .child(
                        shadcn::kbd_group()
                            .child(shadcn::kbd().child(text(alt)))
                            .child(shadcn::kbd().child(text("]"))),
                    )
                    .child(text_bound(move || {
                        let (n, at) = ghost.place();
                        format!("{} of {n}", at.saturating_add(1))
                    }))
            },
        ))
}
