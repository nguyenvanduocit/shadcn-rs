//! Persona onboarding.

use super::capability_card::{
    BillingLabels, BillingLocale, action, billing_rows, card, ordered_ids, provide_billing_text, reading, status_line,
};
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, FocusHandle, NamedKey, Role, Signal, Toggled, div};
use std::rc::Rc;

type TailorFn = Rc<dyn Fn(&PersonaAnswers) -> PersonaPreview>;
/// Selected option values grouped by onboarding question identifier.
pub type PersonaAnswers = std::collections::BTreeMap<String, Vec<String>>;
/// A question in the persona setup flow.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PersonaQuestion {
    /// Question identifier used to store answers.
    pub id: String,
    /// Heading shown for the question.
    pub title: String,
    /// Supporting text shown below the question.
    pub hint: String,
    /// Options available for the question.
    pub options: Vec<PersonaOption>,
    /// Whether multiple options can be selected.
    pub multiple: bool,
}
/// An answer choice for a persona question.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PersonaOption {
    /// Value stored when the option is selected.
    pub value: String,
    /// Label shown for the option.
    pub label: String,
}
/// A preview of the assistant configured during onboarding.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PersonaPreview {
    /// Greeting shown in the first chat preview.
    pub greeting: String,
    /// Suggested conversation starters shown in the preview.
    pub starters: Vec<String>,
    /// Default answers supplied with the preview.
    pub defaults: PersonaAnswers,
}

/// Inputs and application actions for persona onboarding.
#[non_exhaustive]
#[derive(Clone)]
pub struct PersonaOnboardingProps {
    labels: BillingLabels,
    locale: BillingLocale,
    questions: Value<Vec<PersonaQuestion>>,
    value: Value<Option<PersonaAnswers>>,
    default_value: PersonaAnswers,
    step: Value<Option<usize>>,
    default_step: usize,
    on_value_change: Option<Rc<dyn Fn(PersonaAnswers)>>,
    on_step_change: Option<Rc<dyn Fn(usize)>>,
    on_done: Option<Rc<dyn Fn(PersonaAnswers, PersonaPreview)>>,
    on_skip: Option<Rc<dyn Fn()>>,
    tailor: Option<TailorFn>,
}

impl Default for PersonaOnboardingProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            questions: Value::Fixed(Vec::new()),
            value: Value::Fixed(None),
            default_value: PersonaAnswers::new(),
            step: Value::Fixed(None),
            default_step: 0,
            on_value_change: None,
            on_step_change: None,
            on_done: None,
            on_skip: None,
            tailor: None,
        }
    }
}

impl PersonaOnboardingProps {
    /// Overrides the default Billing copy.
    #[must_use]
    pub fn labels(mut self, labels: BillingLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Supplies the application's locale formatters.
    #[must_use]
    pub fn locale(mut self, locale: BillingLocale) -> Self {
        self.locale = locale;
        self
    }

    /// Supplies a pure function that previews the current answers.
    #[must_use]
    pub fn tailor(mut self, tailor: impl Fn(&PersonaAnswers) -> PersonaPreview + 'static) -> Self {
        self.tailor = Some(Rc::new(tailor));
        self
    }

    /// Sets the questions.
    #[must_use]
    pub fn questions<M>(mut self, value: impl IntoValue<Vec<PersonaQuestion>, M>) -> Self {
        self.questions = value.into_value();
        self
    }

    /// Sets the value.
    #[must_use]
    pub fn value<M>(mut self, value: impl IntoValue<Option<PersonaAnswers>, M>) -> Self {
        self.value = value.into_value();
        self
    }

    /// Sets the default value.
    #[must_use]
    pub fn default_value(mut self, value: PersonaAnswers) -> Self {
        self.default_value = value;
        self
    }

    /// Sets the step.
    #[must_use]
    pub fn step<M>(mut self, value: impl IntoValue<Option<usize>, M>) -> Self {
        self.step = value.into_value();
        self
    }

    /// Sets the default step.
    #[must_use]
    pub fn default_step(mut self, value: usize) -> Self {
        self.default_step = value;
        self
    }

    /// Registers the on value change handler.
    #[must_use]
    pub fn on_value_change(mut self, handler: impl Fn(PersonaAnswers) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on step change handler.
    #[must_use]
    pub fn on_step_change(mut self, handler: impl Fn(usize) + 'static) -> Self {
        self.on_step_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on done handler.
    #[must_use]
    pub fn on_done(mut self, handler: impl Fn(PersonaAnswers, PersonaPreview) + 'static) -> Self {
        self.on_done = Some(Rc::new(handler));
        self
    }

    /// Registers the on skip handler.
    #[must_use]
    pub fn on_skip(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_skip = Some(Rc::new(handler));
        self
    }
}

/// Mounts persona onboarding.
#[must_use]
pub fn persona_onboarding(props: PersonaOnboardingProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let questions = Computed::new(move || crate::read(&props.questions));
        let value = Computed::new(move || crate::read(&props.value));
        let default_value = props.default_value;
        let step = Computed::new(move || crate::read(&props.step));
        let default_step = props.default_step;
        let on_value_change = props.on_value_change;
        let on_step_change = props.on_step_change;
        let on_done = props.on_done;
        let on_skip = props.on_skip;
        let tailor = props.tailor;
        let local = Signal::new(default_value);
        let local_step = Signal::new(default_step);
        let answers = move || {
            let supplied = value.get().unwrap_or_else(|| local.get());
            questions.with(|questions| {
                questions
                    .iter()
                    .filter_map(|question| {
                        let mut choices = supplied
                            .get(&question.id)?
                            .iter()
                            .filter(|id| question.options.iter().any(|choice| &choice.value == *id))
                            .cloned()
                            .collect::<Vec<_>>();
                        if !question.multiple {
                            choices.truncate(1);
                        }
                        Some((question.id.clone(), choices))
                    })
                    .collect::<PersonaAnswers>()
            })
        };
        let index = move || {
            step.get()
                .unwrap_or_else(|| local_step.get())
                .min(questions.with(Vec::len).saturating_sub(1))
        };
        let current = move || questions.with(|all| all.get(index()).cloned());
        let selected = move |id: &str| {
            current().is_some_and(|question| {
                answers()
                    .get(&question.id)
                    .is_some_and(|values| values.iter().any(|item| item == id))
            })
        };
        let set = Rc::new(move |id: String| {
            let Some(question) = current().filter(|question| question.options.iter().any(|choice| choice.value == id))
            else {
                return;
            };
            let mut next = answers();
            let entries = next.entry(question.id).or_default();
            if question.multiple {
                if let Some(index) = entries.iter().position(|item| item == &id) {
                    entries.remove(index);
                } else {
                    entries.push(id);
                }
            } else {
                *entries = vec![id];
            }
            if value.get().is_none() {
                local.set(next.clone());
            }
            if let Some(callback) = &on_value_change {
                callback(next);
            }
        });
        let preview = Computed::new(move || {
            tailor.as_ref().map_or_else(
                || PersonaPreview {
                    greeting: if answers().values().all(Vec::is_empty) {
                        "What would you like to work on?".to_owned()
                    } else {
                        "Ready when you are.".to_owned()
                    },
                    starters: questions.with(|all| {
                        all.iter()
                            .flat_map(|question| {
                                question
                                    .options
                                    .iter()
                                    .filter(|choice| {
                                        answers()
                                            .get(&question.id)
                                            .is_some_and(|values| values.contains(&choice.value))
                                    })
                                    .map(|choice| choice.label.clone())
                            })
                            .collect()
                    }),
                    defaults: answers(),
                },
                |tailor| tailor(&answers()),
            )
        });
        let terminal = move || index().saturating_add(1) >= questions.with(Vec::len);
        let paid = crate::evals::scores_parts::OnePress::new(move || (index(), answers()));
        let set_option = set;
        let heading = FocusHandle::new();
        let _focus = gui::watch(index, move |_, _| heading.focus());
        let candidate = Signal::new(None::<(String, String)>);
        card("persona-onboarding")
            .child(status_line(move || {
                words.message(
                    "Question {0} of {1}",
                    &[
                        ("0", format!("{}", index().saturating_add(1))),
                        ("1", format!("{}", questions.with(Vec::len))),
                    ],
                )
            }))
            .child(
                div().focusable().tab_stop(false).track_focus(heading).child(
                    reading(move || current().map_or_else(|| "Set up your assistant".to_owned(), |item| item.title))
                        .font_weight(600),
                ),
            )
            .child(reading(move || current().map_or_else(String::new, |item| item.hint)))
            .child(
                div()
                    .role(Role::Group)
                    .aria_label(move || current().map(|item| item.title))
                    .child(billing_rows(
                        move || {
                            current().map_or_else(Vec::new, |question| {
                                ordered_ids(question.options.into_iter().map(|item| item.value))
                            })
                        },
                        move |id| {
                            let tap = id.clone();
                            let tap_label = id.clone();
                            let key_id = id.clone();
                            let focus_id = id.clone();
                            let pressed = id.clone();
                            let focus = FocusHandle::new();
                            let _move_focus = gui::watch(
                                move || {
                                    current().is_some_and(|question| {
                                        candidate.get().as_ref() == Some(&(question.id, focus_id.clone()))
                                    })
                                },
                                move |active, _| {
                                    if *active {
                                        focus.focus();
                                    }
                                },
                            );
                            let set = set_option.clone();
                            shadcn::button(
                                move || {
                                    if selected(&id) {
                                        shadcn::ButtonVariant::Default
                                    } else {
                                        shadcn::ButtonVariant::Outline
                                    }
                                },
                                shadcn::ButtonSize::Sm,
                            )
                            .into_div()
                            .named("persona-onboarding-choice")
                            .track_focus(focus)
                            .aria_pressed(move || {
                                Some(if selected(&pressed) {
                                    Toggled::True
                                } else {
                                    Toggled::False
                                })
                            })
                            .on_key_down(move |event| {
                                let Some(question) = current() else {
                                    return false;
                                };
                                let forward = event.is(NamedKey::ArrowRight) || event.is(NamedKey::ArrowDown);
                                let back = event.is(NamedKey::ArrowLeft) || event.is(NamedKey::ArrowUp);
                                if !forward && !back {
                                    return false;
                                }
                                if let Some(index) = question.options.iter().position(|choice| choice.value == key_id) {
                                    let next = if forward {
                                        index.saturating_add(1).min(question.options.len().saturating_sub(1))
                                    } else {
                                        index.saturating_sub(1)
                                    };
                                    if let Some(choice) = question.options.get(next) {
                                        candidate.set(Some((question.id, choice.value.clone())));
                                    }
                                }
                                true
                            })
                            .on_click(move |_| set(tap.clone()))
                            .child(reading(move || {
                                current()
                                    .and_then(|question| {
                                        question.options.into_iter().find(|choice| choice.value == tap_label)
                                    })
                                    .map_or_else(String::new, |choice| choice.label)
                            }))
                        },
                    )),
            )
            .child(
                div()
                    .role(Role::Region)
                    .aria_label(Some(words.label("First chat preview")))
                    .child(status_line(move || preview.with(|view| view.greeting.clone())))
                    .child(reading(move || preview.with(|view| view.starters.join(" · ")))),
            )
            .child(
                shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Sm)
                    .named("persona-onboarding-next")
                    .disabled(move || {
                        paid.held() || current().is_none_or(|q| !q.options.iter().any(|choice| selected(&choice.value)))
                    })
                    .on_click(move |_| {
                        if current().is_none_or(|q| !q.options.iter().any(|choice| selected(&choice.value))) {
                            return;
                        }
                        if terminal() {
                            if let Some(callback) = &on_done
                                && paid.take()
                            {
                                callback(answers(), preview.get());
                            }
                        } else {
                            let next = index().saturating_add(1);
                            if step.get().is_none() {
                                local_step.set(next);
                            }
                            if let Some(callback) = &on_step_change {
                                callback(next);
                            }
                        }
                    })
                    .child(reading(move || {
                        if terminal() { "Start chatting" } else { "Next" }.to_owned()
                    })),
            )
            .child(
                on_skip
                    .is_some()
                    .then(|| action("persona-onboarding-skip", "Skip setup", on_skip, || true)),
            )
    })
    .into_element()
}
