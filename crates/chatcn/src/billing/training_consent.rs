//! Training consent.

use super::capability_card::{
    BillingLabels, BillingLocale, billing_rows, card, muted, ordered_ids, provide_billing_text, reading, status_line,
};
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Signal};
use std::rc::Rc;
/// Consent decisions keyed by choice identifier.
pub type ConsentValues = std::collections::BTreeMap<String, bool>;
/// A consent setting presented to the user.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConsentChoice {
    /// Identifier used to store the consent choice.
    pub id: String,
    /// Heading shown for the consent choice.
    pub title: String,
    /// Summary of what the choice controls.
    pub description: String,
    /// Additional explanation of the consent choice.
    pub detail: String,
    /// Whether the choice is initially on when no decision is supplied.
    pub default_on: bool,
    /// Whether the choice is always on and cannot be toggled.
    pub required: bool,
}

/// Inputs and application actions for training consent.
#[non_exhaustive]
#[derive(Clone)]
pub struct TrainingConsentProps {
    labels: BillingLabels,
    locale: BillingLocale,
    choices: Value<Vec<ConsentChoice>>,
    value: Value<Option<ConsentValues>>,
    title: Value<String>,
    confirm_label: Value<String>,
    later_label: Value<String>,
    on_value_change: Option<Rc<dyn Fn(ConsentValues)>>,
    on_confirm: Option<Rc<dyn Fn(ConsentValues)>>,
    on_later: Option<Rc<dyn Fn()>>,
}

impl Default for TrainingConsentProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            choices: Value::Fixed(Vec::new()),
            value: Value::Fixed(None),
            title: Value::Fixed("Choose how your data is used".to_owned()),
            confirm_label: Value::Fixed("Save choices".to_owned()),
            later_label: Value::Fixed("Decide later".to_owned()),
            on_value_change: None,
            on_confirm: None,
            on_later: None,
        }
    }
}

impl TrainingConsentProps {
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

    /// Sets the choices.
    #[must_use]
    pub fn choices<M>(mut self, value: impl IntoValue<Vec<ConsentChoice>, M>) -> Self {
        self.choices = value.into_value();
        self
    }

    /// Sets the value.
    #[must_use]
    pub fn value<M>(mut self, value: impl IntoValue<Option<ConsentValues>, M>) -> Self {
        self.value = value.into_value();
        self
    }

    /// Sets the title.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Sets the confirm label.
    #[must_use]
    pub fn confirm_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.confirm_label = value.into_value();
        self
    }

    /// Sets the later label.
    #[must_use]
    pub fn later_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.later_label = value.into_value();
        self
    }

    /// Registers the on value change handler.
    #[must_use]
    pub fn on_value_change(mut self, handler: impl Fn(ConsentValues) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on confirm handler.
    #[must_use]
    pub fn on_confirm(mut self, handler: impl Fn(ConsentValues) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(handler));
        self
    }

    /// Registers the on later handler.
    #[must_use]
    pub fn on_later(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_later = Some(Rc::new(handler));
        self
    }
}

/// Mounts training consent.
#[must_use]
pub fn training_consent(props: TrainingConsentProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let choices = Computed::new(move || crate::read(&props.choices));
        let value = Computed::new(move || crate::read(&props.value));
        let title = Computed::new(move || crate::read(&props.title));
        let confirm_label = Computed::new(move || crate::read(&props.confirm_label));
        let later_label = Computed::new(move || crate::read(&props.later_label));
        let on_value_change = props.on_value_change;
        let on_confirm = props.on_confirm;
        let on_later = props.on_later;
        let local = Signal::new(ConsentValues::new());
        let selected = move |item: &ConsentChoice| {
            item.required
                || value
                    .with(|current| current.as_ref().and_then(|map| map.get(&item.id)).copied())
                    .unwrap_or_else(|| local.with(|map| map.get(&item.id).copied().unwrap_or(item.default_on)))
        };
        let effective = move || {
            choices.with(|rows| {
                rows.iter()
                    .map(|row| (row.id.clone(), selected(row)))
                    .collect::<ConsentValues>()
            })
        };
        let save = crate::evals::scores_parts::OnePress::new(effective);
        let has_confirm = on_confirm.is_some();
        let has_later = on_later.is_some();
        let theme = crate::theme::use_chatcn();
        card("training-consent")
            .max_width(520.0)
            .gap(12.0)
            .child(reading(move || title.get()).font_weight(600))
            .child(status_line(move || {
                let names = choices.with(|rows| {
                    rows.iter()
                        .filter(|row| !row.required && selected(row))
                        .map(|row| row.title.clone())
                        .collect::<Vec<_>>()
                });
                if names.is_empty() {
                    "No optional data sharing".to_owned()
                } else {
                    words.message("Sharing enabled: {0}", &[("0", names.join(", "))])
                }
            }))
            .child(billing_rows(
                move || ordered_ids(choices.get().into_iter().map(|row| row.id)),
                move |id| {
                    let choice = Computed::new(move || {
                        choices.with(|rows| rows.iter().find(|item| item.id == id).cloned().unwrap_or_default())
                    });
                    let on_value_change = on_value_change.clone();
                    crate::observability::parts::col(4.0)
                        .padding_y(10.0)
                        .border_top(1.0)
                        .border_color(move || theme.get().border)
                        .child(reading(move || choice.with(|item| item.title.clone())).font_weight(600))
                        .child(muted(move || choice.with(|item| item.description.clone())))
                        .child(gui::component::show(
                            move || choice.with(|item| !item.detail.is_empty()),
                            move || {
                                shadcn::collapsible(
                                    gui::Bind::default_value(false),
                                    shadcn::CollapsibleOptions::default(),
                                    move |cx| {
                                        cx.column([
                                            cx.trigger(
                                                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                                    .named("training-consent-details")
                                                    .child(gui::text(words.label("Details")))
                                                    .into_div(),
                                            ),
                                            cx.content(
                                                reading(move || choice.with(|item| item.detail.clone()))
                                                    .animation(crate::motion::enter(crate::motion::DISCLOSE)),
                                            ),
                                        ])
                                    },
                                )
                            },
                        ))
                        .child(
                            shadcn::switch()
                                .checked(move || choice.with(selected))
                                .disabled(move || choice.with(|item| item.required))
                                .class(move |view| {
                                    view.named("training-consent-choice")
                                        .aria_label(move || Some(choice.with(|item| item.title.clone())))
                                        .aria_description(move || choice.with(|item| item.description.clone()))
                                })
                                .on_change(move |next| {
                                    let item = choice.get();
                                    if item.required {
                                        return;
                                    }
                                    let mut current = effective();
                                    current.insert(item.id.clone(), next);
                                    if value.get().is_none() {
                                        local.update(|map| {
                                            map.insert(item.id, next);
                                        });
                                    }
                                    if let Some(callback) = &on_value_change {
                                        callback(current);
                                    }
                                }),
                        )
                },
            ))
            .child(has_confirm.then(|| {
                shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Sm)
                    .named("training-consent-confirm")
                    .disabled(move || save.held())
                    .on_click(move |_| {
                        if let Some(callback) = &on_confirm
                            && save.take()
                        {
                            callback(effective());
                        }
                    })
                    .child(reading(move || confirm_label.get()))
            }))
            .child(has_later.then(|| {
                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                    .named("training-consent-later")
                    .on_click(move |_| {
                        if let Some(callback) = &on_later
                            && save.take()
                        {
                            let next = choices.with(|rows| {
                                rows.iter()
                                    .map(|row| (row.id.clone(), row.required))
                                    .collect::<ConsentValues>()
                            });
                            if value.get().is_none() {
                                local.set(next);
                            }
                            callback();
                        }
                    })
                    .child(reading(move || later_label.get()))
            }))
    })
    .into_element()
}
