//! Default-models.
use super::parts::{card, col, heading, quiet, windowed};
use crate::agents::parts::Latest;
use crate::composer::{ModelOption, ModelPickerProps, ModelProvider, model_picker};
use gui::Role;
use gui::component::once::component;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use std::collections::BTreeMap;
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct ModelTask {
    /// Its stable id.
    pub id: String,
    /// Its name (`Chat`, `Code`).
    pub label: String,
    /// What it is used for.
    pub description: String,
    /// The ids of the only models that can do it; none takes any.
    pub only: Option<Vec<String>>,
}

impl ModelTask {
    setters!(id: String, label: String, description: String, only: Option<Vec<String>>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DefaultModelsLabels {
    /// The heading.
    pub title: String,
    /// Said of a default the policy blocks.
    pub blocked: String,
    /// Said of a default that cannot do its task.
    pub incompatible: String,
    /// The hint to pick a new default.
    pub choose_another: String,
}
impl Default for DefaultModelsLabels {
    fn default() -> Self {
        Self {
            title: "Default models".into(),
            blocked: "Blocked by workspace policy".into(),
            incompatible: "Unavailable for this task".into(),
            choose_another: "Choose another default".into(),
        }
    }
}
impl DefaultModelsLabels {
    setters!(title: String, blocked: String, incompatible: String, choose_another: String);
}
/// Options and live data for default-models.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct DefaultModelsProps {
    /// The tasks that each have a default.
    pub tasks: Vec<ModelTask>,
    /// The models to pick from.
    pub models: Vec<ModelOption>,
    /// The providers of those models.
    pub providers: Vec<ModelProvider>,
    /// The ids of the models the policy allows; none allows all.
    pub allowed: Option<Vec<String>>,
    /// The default model id of each task id.
    pub value: BTreeMap<String, String>,
    /// Whether members may pick their own model, per task id.
    pub member_choice: BTreeMap<String, bool>,
    /// Its words.
    pub labels: DefaultModelsLabels,
    /// Called with the defaults after a change.
    pub on_value_change: Option<gui::Callback<BTreeMap<String, String>>>,
    /// Called with the member choices after a change.
    pub on_member_choice_change: Option<gui::Callback<BTreeMap<String, bool>>>,
}

impl DefaultModelsProps {
    setters!(tasks: Vec<ModelTask>, models: Vec<ModelOption>, providers: Vec<ModelProvider>, allowed: Option<Vec<String>>, value: BTreeMap<String, String>, member_choice: BTreeMap<String, bool>, labels: DefaultModelsLabels);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(BTreeMap<String, String>) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_member_choice_change(mut self, f: impl Fn(BTreeMap<String, bool>) + 'static) -> Self {
        self.on_member_choice_change = Some(gui::Callback::new(f));
        self
    }
}
/// Build the default-models.
pub fn default_models<M>(props: impl IntoValue<DefaultModelsProps, M>) -> Element {
    let props: Value<DefaultModelsProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let tasks = Computed::new(move || data.with(|p| p.tasks.clone()));
        card("default-models")
            .child(heading(move || data.with(|p| p.labels.title.clone())))
            .child(windowed(
                83.0,
                400.0,
                tasks,
                |t| t.id.clone(),
                move |task| {
                    let current = move || task.with(|t| data.with(|p| p.value.get(&t.id).cloned()));
                    let choices = Computed::new(move || {
                        task.with(|t| {
                            data.with(|p| {
                                p.models
                                    .iter()
                                    .cloned()
                                    .map(|m| {
                                        let reason = if p.allowed.as_ref().is_some_and(|a| !a.contains(&m.id)) {
                                            Some(p.labels.blocked.clone())
                                        } else if t.only.as_ref().is_some_and(|a| !a.contains(&m.id)) {
                                            Some(p.labels.incompatible.clone())
                                        } else {
                                            m.disabled_reason.clone()
                                        };
                                        let disabled = m.disabled || reason.is_some();
                                        m.disabled(disabled).disabled_reason(reason)
                                    })
                                    .collect::<Vec<_>>()
                            })
                        })
                    });
                    let providers = Computed::new(move || data.with(|p| p.providers.clone()));
                    col(5.0)
                        .child(heading(move || task.with(|t| t.label.clone())))
                        .child(quiet(c, move || task.with(|t| t.description.clone())))
                        .child(show(
                            move || {
                                current()
                                    .is_some_and(|id| choices.with(|m| !m.iter().any(|m| m.id == id && !m.disabled)))
                            },
                            move || {
                                col(0.0)
                                    .role(Role::Status)
                                    .child(quiet(c, move || data.with(|p| p.labels.choose_another.clone())))
                            },
                        ))
                        .child(dynamic_view(
                            move || {
                                (
                                    choices.get(),
                                    providers.get(),
                                    data.with(|p| p.on_value_change.is_none()),
                                )
                            },
                            move |(models, provider_rows, disabled)| {
                                model_picker(
                                    ModelPickerProps::new(models.clone(), provider_rows.clone()).disabled(*disabled),
                                )
                                .value(move || current().unwrap_or_default())
                                .on_change(move |id: String| {
                                    if choices.with_untracked(|models| models.iter().any(|m| m.id == id && !m.disabled))
                                    {
                                        let mut values = latest.now(|p| p.value.clone());
                                        values.insert(task.with_untracked(|t| t.id.clone()), id);
                                        if let Some(f) = latest.now(|p| p.on_value_change.clone()) {
                                            f.call(values);
                                        }
                                    }
                                })
                            },
                        ))
                        .child(show(
                            move || task.with(|t| data.with(|p| p.member_choice.contains_key(&t.id))),
                            move || {
                                shadcn::switch()
                                    .checked(move || {
                                        task.with(|t| {
                                            data.with(|p| p.member_choice.get(&t.id).copied().unwrap_or_default())
                                        })
                                    })
                                    .disabled(move || data.with(|p| p.on_member_choice_change.is_none()))
                                    .class(move |v| {
                                        v.aria_label(move || {
                                            Some(task.with(|t| format!("Let members choose for {}", t.label)))
                                        })
                                    })
                                    .on_change(move |v| {
                                        let mut next = latest.now(|p| p.member_choice.clone());
                                        next.insert(task.with_untracked(|t| t.id.clone()), v);
                                        if let Some(f) = latest.now(|p| p.on_member_choice_change.clone()) {
                                            f.call(next);
                                        }
                                    })
                            },
                        ))
                },
            ))
    })
    .into_element()
}
