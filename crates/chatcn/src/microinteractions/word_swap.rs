//! Word swap interaction.

use super::run_check::{button, column, note, pointer_motion, row};
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, div, text_bound};

use crate::composer::{DiffPart, diff_prompt};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// Decision on the proposed rewrite.
pub enum WordSwapState {
    /// Both versions are visible.
    #[default]
    Pending,
    /// The rewrite was taken.
    Accepted,
    /// The original was kept.
    Rejected,
}
fn word_segments(old: &str, new: &str) -> Vec<(usize, u8, String)> {
    let d = diff_prompt(old, new);
    let mut out = Vec::new();
    let mut push = |look: u8, words: &str| {
        for word in words.split_inclusive(char::is_whitespace) {
            out.push((out.len(), look, word.to_owned()));
        }
    };
    for part in d.parts {
        match part {
            DiffPart::Same(text) => push(0, &text),
            DiffPart::Change(index) => {
                if let Some(change) = d.changes.get(index) {
                    push(1, &change.removed);
                    push(2, &change.added);
                }
            }
        }
    }
    out
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct WordSwapProps {
    /// text setting.
    pub text: String,
    /// suggestion setting.
    pub suggestion: String,
    /// state setting.
    pub state: WordSwapState,
    /// on accept setting.
    pub on_accept: Option<gui::Callback<()>>,
    /// on reject setting.
    pub on_reject: Option<gui::Callback<()>>,
}
impl Default for WordSwapProps {
    fn default() -> Self {
        Self {
            text: "".into(),
            suggestion: "".into(),
            state: Default::default(),
            on_accept: None,
            on_reject: None,
        }
    }
}
impl WordSwapProps {
    setters!(text: String, suggestion: String, state: WordSwapState);
    /// Install the on accept callback.
    #[must_use]
    pub fn on_accept(mut self, f: impl Fn() + 'static) -> Self {
        self.on_accept = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on reject callback.
    #[must_use]
    pub fn on_reject(mut self, f: impl Fn() + 'static) -> Self {
        self.on_reject = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the word swap.
pub fn word_swap<M>(props: impl IntoValue<WordSwapProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let state = move || p.with(|x| x.state);
        let pair = Computed::new(move || p.with(|x| (x.text.clone(), x.suggestion.clone())));
        let segments = Computed::new(move || pair.with(|(a, b)| word_segments(a, b)));
        let guard = crate::evals::scores_parts::OnePress::new(move || (state(), pair.get()));
        let decide = move |accept: bool| {
            let action = source.now(|x| {
                if x.state != WordSwapState::Pending {
                    return None;
                }
                if accept {
                    x.on_accept.clone()
                } else {
                    x.on_reject.clone()
                }
            });
            if let Some(action) = action
                && guard.take()
            {
                let _ = action.call(());
            }
        };
        column()
            .named("word-swap")
            .child(show(
                move || state() == WordSwapState::Pending,
                move || {
                    div()
                        .named("word-swap-diff")
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .gap(0.0)
                        .child(each(
                            move || segments.get(),
                            |s| s.clone(),
                            move |item| {
                                let (i, look, _) = item.key();
                                let altered = look != 0;
                                div()
                                    .position(Position::Relative)
                                    .overflow(Overflow::Hidden)
                                    .aria_label(move || {
                                        item.with_item(|x| match x.1 {
                                            1 => format!("Deleted {}", x.2),
                                            2 => format!("Inserted {}", x.2),
                                            _ => x.2.clone(),
                                        })
                                    })
                                    .role(Role::Note)
                                    .animation(move || {
                                        (altered && pointer_motion()).then(|| {
                                            let delay = crate::generative_ui::parts::fcount(i.min(24)) * 0.045;
                                            crate::motion::enter(0.24).delay(delay)
                                        })
                                    })
                                    .child(
                                        text_bound(move || item.with_item(|x| x.2.clone()))
                                            .aria_hidden(true)
                                            .text_color(move || match look {
                                                1 => c.get().status.red.fg,
                                                2 => c.get().status.green.fg,
                                                _ => c.get().fg,
                                            }),
                                    )
                                    .child(show(
                                        move || look == 1,
                                        move || {
                                            div()
                                                .aria_hidden(true)
                                                .inert(true)
                                                .position(Position::Absolute)
                                                .left(0.0)
                                                .right(0.0)
                                                .top(pct(52.0))
                                                .height(1.0)
                                                .background(move || c.get().status.red.fg)
                                                .animation(move || {
                                                    pointer_motion().then(|| {
                                                        let delay =
                                                            crate::generative_ui::parts::fcount(i.min(24)) * 0.045;
                                                        gui::Animation::new(
                                                            vec![gui::motion::Keyframe::new(
                                                                0.0,
                                                                gui::motion::Pose::default().scale(Some(0.0)),
                                                            )],
                                                            0.24,
                                                            crate::motion::EASE_OUT,
                                                        )
                                                        .delay(delay)
                                                    })
                                                })
                                        },
                                    ))
                            },
                        ))
                },
            ))
            .child(show(
                move || state() != WordSwapState::Pending,
                move || {
                    column()
                        .child(text_bound(move || {
                            pair.with(|(a, b)| {
                                if state() == WordSwapState::Accepted {
                                    b.clone()
                                } else {
                                    a.clone()
                                }
                            })
                        }))
                        .child(
                            note(move || {
                                if state() == WordSwapState::Accepted {
                                    "Edit applied".into()
                                } else {
                                    "Original kept".into()
                                }
                            })
                            .role(Role::Status)
                            .aria_live(gui::Live::Polite),
                        )
                },
            ))
            .child(show(
                move || state() == WordSwapState::Pending && p.with(|x| x.on_accept.is_some() || x.on_reject.is_some()),
                move || {
                    row()
                        .child(show(
                            move || p.with(|x| x.on_accept.is_some()),
                            move || {
                                button("word-swap-accept", || "Accept".into(), move || decide(true))
                                    .unavailable(move || guard.held())
                            },
                        ))
                        .child(show(
                            move || p.with(|x| x.on_reject.is_some()),
                            move || {
                                button("word-swap-reject", || "Reject".into(), move || decide(false))
                                    .unavailable(move || guard.held())
                            },
                        ))
                },
            ))
            .into_element()
    })
    .into_element()
}
