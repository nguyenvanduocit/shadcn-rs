//! Model-policy.
use super::default_models::DefaultModelsProps;
use super::parts::{card, col, heading, quiet, row, windowed};
use crate::agents::parts::Latest;
use crate::composer::ModelOption;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
/// What happens to a model the provider adds later.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NewModelRule {
    /// It waits for an admin's review.
    #[default]
    Review,
    /// It is allowed at once.
    Allow,
}
/// One model provider and its terms.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct PolicyProvider {
    /// Its stable id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its mark.
    pub icon: Option<gui::Icon>,
    /// Where it processes data.
    pub region: Option<String>,
    /// How long it keeps data, as written.
    pub retention: Option<String>,
}

impl PolicyProvider {
    setters!(id: String, name: String, icon: Option<gui::Icon>, region: Option<String>, retention: Option<String>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ModelPolicyLabels {
    /// The heading.
    pub title: String,
}
impl Default for ModelPolicyLabels {
    fn default() -> Self {
        Self {
            title: "Model policy".into(),
        }
    }
}
impl ModelPolicyLabels {
    setters!(title: String);
}
/// Options and live data for model-policy.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct ModelPolicyProps {
    /// Every model the workspace could use.
    pub models: Vec<ModelOption>,
    /// The providers of those models.
    pub providers: Vec<PolicyProvider>,
    /// The ids of the allowed models.
    pub allowed: Vec<String>,
    /// What happens to models added later.
    pub new_models: NewModelRule,
    /// The default models, shown under the policy.
    pub defaults: Option<DefaultModelsProps>,
    /// Its words.
    pub labels: ModelPolicyLabels,
    /// Called with the ids of the allowed models.
    pub on_allowed_change: Option<gui::Callback<Vec<String>>>,
    /// Called with the new rule for models added later.
    pub on_new_models_change: Option<gui::Callback<NewModelRule>>,
}

impl ModelPolicyProps {
    setters!(models: Vec<ModelOption>, providers: Vec<PolicyProvider>, allowed: Vec<String>, new_models: NewModelRule, defaults: Option<DefaultModelsProps>, labels: ModelPolicyLabels);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_allowed_change(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_allowed_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_new_models_change(mut self, f: impl Fn(NewModelRule) + 'static) -> Self {
        self.on_new_models_change = Some(gui::Callback::new(f));
        self
    }
}
/// Build the model-policy.
pub fn model_policy<M>(props: impl IntoValue<ModelPolicyProps, M>) -> Element {
    let props: Value<ModelPolicyProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let providers = Computed::new(move || {
            data.with(|p| {
                let mut providers = p.providers.clone();
                for model in &p.models {
                    if !providers.iter().any(|v| v.id == model.provider) {
                        providers.push(
                            PolicyProvider::default()
                                .id(model.provider.clone())
                                .name(model.provider.clone()),
                        );
                    }
                }
                providers
            })
        });
        let update = move |ids: Vec<String>, on: bool| {
            let mut allowed = latest.now(|p| p.allowed.clone());
            if on {
                for id in ids {
                    if !allowed.contains(&id) {
                        allowed.push(id);
                    }
                }
            } else {
                allowed.retain(|id| !ids.contains(id));
            }
            if let Some(f) = latest.now(|p| p.on_allowed_change.clone()) {
                f.call(allowed);
            }
        };
        card("model-policy")
            .child(heading(move || data.with(|p| p.labels.title.clone())))
            .child(
                crate::observability::parts::segmented(
                    c,
                    "model-policy-rule",
                    "New models",
                    vec![("Allow", NewModelRule::Allow), ("Review", NewModelRule::Review)],
                    move || data.with(|p| p.new_models),
                    move |v| {
                        if let Some(f) = latest.now(|p| p.on_new_models_change.clone()) {
                            f.call(v);
                        }
                    },
                )
                .disabled(move || data.with(|p| p.on_new_models_change.is_none())),
            )
            .child(windowed(
                90.0,
                400.0,
                providers,
                |p| p.id.clone(),
                move |p| {
                    let models = Computed::new(move || {
                        p.with(|v| {
                            data.with(|p| {
                                p.models
                                    .iter()
                                    .filter(|m| m.provider == v.id)
                                    .cloned()
                                    .map(Some)
                                    .collect::<Vec<_>>()
                            })
                        })
                    });
                    col(6.0)
                        .child(heading(move || p.with(|p| p.name.clone())))
                        .child(quiet(c, move || {
                            p.with(|p| {
                                [p.region.clone(), p.retention.clone()]
                                    .into_iter()
                                    .flatten()
                                    .collect::<Vec<_>>()
                                    .join(" · ")
                            })
                        }))
                        .child(
                            shadcn::switch()
                                .checked(move || {
                                    models.with(|m| {
                                        !m.is_empty()
                                            && data.with(|p| m.iter().flatten().all(|m| p.allowed.contains(&m.id)))
                                    })
                                })
                                .disabled(move || {
                                    data.with(|p| p.on_allowed_change.is_none()) || models.with(Vec::is_empty)
                                })
                                .class(move |v| {
                                    v.aria_label(move || Some(p.with(|p| format!("Allow every {} model", p.name))))
                                })
                                .on_change(move |on| {
                                    update(
                                        models.with_untracked(|m| m.iter().flatten().map(|m| m.id.clone()).collect()),
                                        on,
                                    )
                                }),
                        )
                        .child(windowed(
                            36.0,
                            240.0,
                            models,
                            |m| m.as_ref().map(|m| m.id.clone()).unwrap_or_default(),
                            move |m| {
                                row(8.0)
                                    .child(quiet(c, move || {
                                        m.with(|m| m.as_ref().map(|m| m.name.clone()).unwrap_or_default())
                                    }))
                                    .child(
                                        shadcn::switch()
                                            .checked(move || {
                                                m.with(|m| {
                                                    m.as_ref().is_some_and(|m| data.with(|p| p.allowed.contains(&m.id)))
                                                })
                                            })
                                            .disabled(move || data.with(|p| p.on_allowed_change.is_none()))
                                            .class(move |v| {
                                                v.aria_label(move || {
                                                    m.with(|m| m.as_ref().map(|m| format!("Allow {}", m.name)))
                                                })
                                            })
                                            .on_change(move |on| {
                                                if let Some(id) = m.with_untracked(|m| m.as_ref().map(|m| m.id.clone()))
                                                {
                                                    update(vec![id], on);
                                                }
                                            }),
                                    )
                            },
                        ))
                },
            ))
            .child(show(
                move || data.with(|p| p.defaults.is_some()),
                move || {
                    super::default_models::default_models(move || {
                        data.with(|p| {
                            p.defaults
                                .clone()
                                .unwrap_or_default()
                                .models(p.models.clone())
                                .allowed(Some(p.allowed.clone()))
                        })
                    })
                },
            ))
    })
    .into_element()
}
