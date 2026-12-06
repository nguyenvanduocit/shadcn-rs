//! Pairwise vote: two answers side by side, A and B, and a vote among A better, B better, a tie and both bad. The
//! vote is a radio group with its key (1 to 4) on each option; the keys work while focus is inside. Model names stay
//! hidden until the vote is cast, so a name cannot sway it, unless `reveal_names` shows them from the start.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Role, Signal, Toggled, div, text, text_bound};

use super::review_parts::kbd_hint;
use crate::data::parts::now;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A pairwise vote.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PairwiseChoice {
    /// A is better (key 1).
    A,
    /// B is better (key 2).
    B,
    /// Neither is better (key 3).
    Tie,
    /// Both are bad (key 4).
    BothBad,
}

impl PairwiseChoice {
    /// Every choice in key order.
    pub const ALL: [Self; 4] = [Self::A, Self::B, Self::Tie, Self::BothBad];

    /// The option's words.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::A => "A is better",
            Self::B => "B is better",
            Self::Tie => "Tie",
            Self::BothBad => "Both are bad",
        }
    }

    /// Its key.
    #[must_use]
    pub const fn key(self) -> char {
        match self {
            Self::A => '1',
            Self::B => '2',
            Self::Tie => '3',
            Self::BothBad => '4',
        }
    }
}

/// A pairwise vote's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct PairwiseVoteProps {
    /// What both answered, shown above them.
    pub prompt: Option<String>,
    /// The first answer.
    pub a: String,
    /// The second answer.
    pub b: String,
    /// The two models, revealed after the vote.
    pub names: (String, String),
    /// The vote, controlled: `Some(None)` is no vote yet; `None` lets the element keep it.
    pub value: Option<Option<PairwiseChoice>>,
    /// The first vote when the element keeps it.
    pub default_value: Option<PairwiseChoice>,
    /// Told each vote.
    pub on_value_change: Option<Callback<PairwiseChoice>>,
    /// Show the names before the vote.
    pub reveal_names: bool,
}

impl PairwiseVoteProps {
    /// Answer `a` against answer `b`.
    #[must_use]
    pub fn new(a: impl Into<String>, b: impl Into<String>) -> Self {
        Self {
            a: a.into(),
            b: b.into(),
            ..Self::default()
        }
    }
    setters!(
        prompt: Option<String>,
        names: (String, String),
        value: Option<Option<PairwiseChoice>>,
        default_value: Option<PairwiseChoice>,
        reveal_names: bool,
    );

    /// Tell `f` each vote.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(PairwiseChoice) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }
}

/// The pair a kept vote was cast on.
#[derive(Clone, Debug, PartialEq)]
struct PairKey {
    a: String,
    b: String,
    names: (String, String),
}

impl PairKey {
    fn of(p: &PairwiseVoteProps) -> Self {
        Self {
            a: p.a.clone(),
            b: p.b.clone(),
            names: p.names.clone(),
        }
    }

    fn is(&self, p: &PairwiseVoteProps) -> bool {
        self.a == p.a && self.b == p.b && self.names == p.names
    }
}

/// A pairwise vote.
#[must_use]
pub fn pairwise_vote<M>(props: impl IntoValue<PairwiseVoteProps, M>) -> Element {
    let source: Value<PairwiseVoteProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        // A kept vote belongs to the pair it was cast on: a new pair (answers or names) starts unvoted, so the next
        // pair's names stay hidden until someone votes on it.
        let local: Signal<Option<(PairKey, PairwiseChoice)>> = Signal::new(gui::untracked(|| {
            data.with(|p| p.default_value.map(|v| (PairKey::of(p), v)))
        }));
        let vote = Computed::new(move || {
            data.with(|p| {
                p.value
                    .unwrap_or_else(|| local.with(|l| l.as_ref().filter(|(k, _)| k.is(p)).map(|(_, v)| *v)))
            })
        });
        let cast = move |v: PairwiseChoice| {
            let p = now(&source);
            if p.value.is_none() {
                local.set(Some((PairKey::of(&p), v)));
            }
            if let Some(f) = p.on_value_change {
                let _ = f.call(v);
            }
        };
        let shown = Computed::new(move || data.with(|p| p.reveal_names) || vote.with(Option::is_some));
        let cast_key = cast.clone();
        div()
            .named("pairwise-vote")
            .role(Role::Group)
            .aria_label("Pairwise vote")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(14.0)
            .on_key_down(move |ev| {
                let m = ev.modifiers;
                if m.control || m.command || m.alt {
                    return false;
                }
                let picked = ev
                    .text
                    .as_deref()
                    .and_then(|t| PairwiseChoice::ALL.into_iter().find(|v| t == v.key().to_string()));
                match picked {
                    Some(v) => {
                        cast_key(v);
                        true
                    }
                    None => false,
                }
            })
            .child(show(
                move || data.with(|p| p.prompt.is_some()),
                move || {
                    text_bound(move || data.with(|p| p.prompt.clone().unwrap_or_default()))
                        .named("pairwise-vote-prompt")
                        .text_size(13.0)
                        .font_weight(500)
                        .text_color(move || c.get().fg)
                },
            ))
            .child(
                div()
                    .display(Display::Flex)
                    .gap(12.0)
                    .child(answer(c, data, vote, shown, false))
                    .child(answer(c, data, vote, shown, true)),
            )
            .child(options(c, vote, cast))
            .child(
                text_bound(move || {
                    let names = data.with(|p| p.names.clone());
                    match vote.get() {
                        None => String::new(),
                        Some(v) if names.0.is_empty() && names.1.is_empty() => format!("Voted: {}.", v.word()),
                        Some(v) => format!("Voted: {}. A was {}, B was {}.", v.word(), names.0, names.1),
                    }
                })
                .named("pairwise-vote-result")
                .role(Role::Status)
                .aria_live(gui::Live::Polite)
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
            )
            .into_element()
    })
    .into_element()
}

/// One answer's card: its letter, the model once shown, the text; tinted by the vote.
fn answer(
    c: ChatcnHandle,
    data: Computed<PairwiseVoteProps>,
    vote: Computed<Option<PairwiseChoice>>,
    shown: Computed<bool>,
    second: bool,
) -> Div {
    let letter = if second { "B" } else { "A" };
    let won = move || vote.get() == Some(if second { PairwiseChoice::B } else { PairwiseChoice::A });
    let bad = move || vote.get() == Some(PairwiseChoice::BothBad);
    let name = move || data.with(|p| if second { p.names.1.clone() } else { p.names.0.clone() });
    div()
        .named("pairwise-vote-answer")
        .role(Role::Region)
        .aria_label(move || {
            let n = name();
            Some(if shown.get() && !n.is_empty() {
                format!("Answer {letter}, {n}")
            } else {
                format!("Answer {letter}")
            })
        })
        .flex_grow(1.0)
        .flex_basis(0.0)
        .min_width(0.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(14.0)
        .radius(move || c.get().radius.xl)
        .border(move || if won() { 1.5 } else { 1.0 })
        .border_color(move || {
            let t = c.get();
            if won() {
                t.status.green.fg
            } else if bad() {
                t.status.red.fg.opacity(0.5)
            } else {
                t.border
            }
        })
        .background(move || {
            let t = c.get();
            if won() {
                t.status.green.bg
            } else if bad() {
                t.status.red.bg
            } else {
                t.card
            }
        })
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    div()
                        .aria_hidden(true)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .size(20.0)
                        .radius(999.0)
                        .background(move || c.get().fill)
                        .text_size(11.0)
                        .font_weight(600)
                        .text_color(move || c.get().fg)
                        .child(text(letter)),
                )
                .child(
                    text_bound(move || {
                        let n = name();
                        if shown.get() && !n.is_empty() {
                            n
                        } else {
                            "Hidden until you vote".to_owned()
                        }
                    })
                    .named("pairwise-vote-name")
                    .aria_hidden(true)
                    .text_size(12.0)
                    .font_weight(move || if shown.get() { 500 } else { 400 })
                    .text_color(move || if shown.get() { c.get().fg } else { c.get().fg_subtle }),
                ),
        )
        .child(
            text_bound(move || data.with(|p| if second { p.b.clone() } else { p.a.clone() }))
                .named("pairwise-vote-text")
                .text_size(13.0)
                .line_height(1.55)
                .text_color(move || c.get().fg),
        )
}

fn options(
    c: ChatcnHandle,
    vote: Computed<Option<PairwiseChoice>>,
    cast: impl Fn(PairwiseChoice) + Clone + 'static,
) -> Div {
    div()
        .named("pairwise-vote-options")
        .role(Role::RadioGroup)
        .aria_label("Which answer is better")
        .display(Display::Flex)
        .flex_wrap(true)
        .gap(8.0)
        .children(PairwiseChoice::ALL.into_iter().map(move |v| {
            let i = Interaction::new();
            let on = move || vote.get() == Some(v);
            let (cast_click, cast_key) = (cast.clone(), cast.clone());
            div()
                .named("pairwise-vote-option")
                .interaction(i)
                .role(Role::RadioButton)
                .focusable()
                .aria_label(format!("{}, key {}", v.word(), v.key()))
                .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .height(32.0)
                .padding_x(12.0)
                .radius(move || c.get().radius.md)
                .border(1.0)
                .border_color(move || if on() { c.get().fg } else { c.get().border })
                .background(move || {
                    let t = c.get();
                    if on() {
                        t.fill_active
                    } else if i.hovered() {
                        t.fill_hover
                    } else {
                        t.card
                    }
                })
                .cursor(Cursor::Pointer)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .text_size(13.0)
                .text_color(move || c.get().fg)
                .on_click(move |_| cast_click(v))
                .on_key_down(move |ev| {
                    if ev.is(gui::NamedKey::Enter) || ev.is(gui::NamedKey::Space) {
                        cast_key(v);
                        true
                    } else {
                        false
                    }
                })
                .child(text(v.word()))
                .child(kbd_hint(c, v.key()))
        }))
}
