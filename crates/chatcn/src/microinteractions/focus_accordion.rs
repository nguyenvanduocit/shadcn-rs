//! Focus accordion interaction.

use super::run_check::{button, column, icon_mark, note, pointer_motion};
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, text_bound};

/// One question and independently revealed answer passages.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FocusAccordionItem {
    /// Stable identity.
    pub id: String,
    /// The question.
    pub question: String,
    /// One paragraph or sentence per reveal step.
    pub answer: Vec<String>,
}
impl FocusAccordionItem {
    /// Construct a question with its pieces.
    pub fn new(id: impl Into<String>, question: impl Into<String>, answer: Vec<String>) -> Self {
        Self {
            id: id.into(),
            question: question.into(),
            answer,
        }
    }

    /// Split a prose answer at sentence-ending punctuation and line breaks.
    pub fn from_text(id: impl Into<String>, question: impl Into<String>, answer: &str) -> Self {
        let parts = answer
            .split_inclusive(['.', '!', '?', '\n'])
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect();
        Self::new(id, question, parts)
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct FocusAccordionProps {
    /// items setting.
    pub items: Vec<FocusAccordionItem>,
    /// value setting.
    pub value: Option<Option<String>>,
    /// default value setting.
    pub default_value: Option<String>,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<Option<String>>>,
    /// title setting.
    pub title: String,
}
impl Default for FocusAccordionProps {
    fn default() -> Self {
        Self {
            items: Default::default(),
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: None,
            title: "Questions".into(),
        }
    }
}
impl FocusAccordionProps {
    setters!(items: Vec<FocusAccordionItem>, value: Option<Option<String>>, default_value: Option<String>, title: String);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the focus accordion.
pub fn focus_accordion<M>(props: impl IntoValue<FocusAccordionProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_value.clone())));
        let selected = move || p.with(|p| p.value.clone()).unwrap_or_else(|| own.get());
        let toggle = move |id: String| {
            let next = (selected().as_ref() != Some(&id)).then_some(id);
            if source.now(|p| p.value.is_none()) {
                own.set(next.clone());
            }
            if let Some(f) = source.now(|p| p.on_value_change.clone()) {
                let _ = f.call(next);
            }
        };
        column()
            .named("focus-accordion")
            .child(text_bound(move || p.with(|p| format!("{} · {}", p.title, p.items.len()))).font_weight(650))
            .child(each(
                move || p.with(|p| p.items.clone()),
                |item| item.id.clone(),
                move |item| {
                    let id = Signal::new(item.key());
                    let open = move || selected().as_ref() == Some(&id.get());
                    let reference = gui::NodeRef::new();
                    column()
                        .gap(4.0)
                        .child(
                            button(
                                "focus-accordion-question",
                                move || item.with_item(|i| i.question.clone()),
                                move || toggle(id.get_untracked()),
                            )
                            .aria_expanded(move || Some(open()))
                            .controls(reference)
                            .child(
                                icon_mark(Icon::Plus, 14.0)
                                    .rotate(move || if open() { 45.0 } else { 0.0 })
                                    .transition(move || {
                                        if pointer_motion() {
                                            Properties::TRANSFORM
                                        } else {
                                            Properties::NONE
                                        }
                                    })
                                    .duration_ms(190.0),
                            ),
                        )
                        .child(show(open, move || {
                            let panel = column()
                                .named("focus-accordion-answer")
                                .node_ref(reference)
                                .role(Role::Region)
                                .aria_label(move || item.with_item(|i| i.question.clone()))
                                .padding_x(10.0)
                                .padding_y(6.0)
                                .border_left(2.0)
                                .border_color(move || c.get().accent)
                                .child(each(
                                    move || {
                                        let count = item.with_item(|i| i.answer.len());
                                        (0..count).collect::<Vec<_>>()
                                    },
                                    |i| *i,
                                    move |line| {
                                        let i = line.key();
                                        let answer = note(move || {
                                            item.with_item(|question| {
                                                question.answer.get(i).cloned().unwrap_or_default()
                                            })
                                        });
                                        if gui::untrack(pointer_motion) {
                                            answer.animation(
                                                crate::motion::fade_in(0.25)
                                                    .delay(crate::generative_ui::parts::fcount(i.min(6)) * 0.12),
                                            )
                                        } else {
                                            answer
                                        }
                                    },
                                ));
                            panel
                        }))
                },
            ))
            .into_element()
    })
    .into_element()
}
