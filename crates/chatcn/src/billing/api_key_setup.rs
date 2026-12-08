//! API key setup.

use super::capability_card::{
    BillingLabels, BillingLocale, billing_rows, card, ordered_ids, provide_billing_text, reading, status_line,
};
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, InputType, Role, Signal, TextField, Toggled, div};
use std::rc::Rc;

type ValidateCallback = Rc<dyn Fn(String, String, u64)>;
type TestCallback = Rc<dyn Fn(u64, String, String, String)>;
/// A provider offered during API key setup.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ApiKeyProvider {
    /// Provider identifier.
    pub id: String,
    /// Display name of the provider.
    pub name: String,
    /// Optional link to the provider’s API key page.
    pub keys_url: Option<String>,
    /// Required key prefix, when configured.
    pub prefix: Option<String>,
    /// Optional model identifier for testing the key.
    pub test_model: Option<String>,
}
/// A model offered after API key verification.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ApiKeyModel {
    /// Model identifier.
    pub id: String,
    /// Display name of the model.
    pub name: String,
    /// Additional information shown for the model.
    pub note: String,
    /// Optional context window size in tokens.
    pub context: Option<u32>,
    /// Whether the model is unavailable for selection.
    pub off: bool,
    /// Whether the model is recommended.
    pub recommended: bool,
}
/// The application’s response to a key verification attempt.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ApiKeyTestResult {
    /// Identifier of the test attempt this result answers.
    pub attempt: u64,
    /// Whether the test succeeded.
    pub ok: bool,
    /// Optional test duration in milliseconds.
    pub latency_ms: Option<u32>,
    /// Optional HTTP status code from the test.
    pub status_code: Option<u16>,
    /// Optional token count reported by the test.
    pub tokens: Option<u32>,
    /// Output returned by a successful test.
    pub output: String,
    /// Error message for a failed test.
    pub error: String,
    /// Models returned by the test.
    pub models: Vec<ApiKeyModel>,
}

/// An app validation reply for an exact provider and key edit revision.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApiKeyValidation {
    /// Identifier of the provider whose key was validated.
    pub provider: String,
    /// Key edit revision that was validated.
    pub revision: u64,
    /// Whether the key passed validation.
    pub valid: bool,
    /// Message returned by the validation check.
    pub message: String,
}

fn redact(message: String, secret: &str) -> String {
    if secret.is_empty() {
        message
    } else {
        message.replace(secret, "••••••••")
    }
}

/// The provider, key, and model selections submitted by setup.
#[derive(Clone)]
pub struct ApiKeySetupSubmission {
    /// Identifier of the selected provider.
    pub provider: String,
    /// API key entered by the user.
    pub key: String,
    /// Identifiers of the selected models.
    pub models: Vec<String>,
    /// Identifier of the default model.
    pub default_model: String,
}

/// Inputs and application actions for api key setup.
#[non_exhaustive]
#[derive(Clone)]
pub struct ApiKeySetupProps {
    labels: BillingLabels,
    locale: BillingLocale,
    providers: Value<Vec<ApiKeyProvider>>,
    provider: Value<Option<String>>,
    default_provider: String,
    default_key: String,
    test_prompt: Value<String>,
    result: Value<Option<ApiKeyTestResult>>,
    on_provider_change: Option<Rc<dyn Fn(String)>>,
    on_validate: Option<ValidateCallback>,
    validation: Value<Option<ApiKeyValidation>>,
    on_keys_link: Option<Rc<dyn Fn(String)>>,
    on_test: Option<TestCallback>,
    on_list_models: Option<Rc<dyn Fn(String, String)>>,
    on_save: Option<Rc<dyn Fn(ApiKeySetupSubmission)>>,
}

impl Default for ApiKeySetupProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            providers: Value::Fixed(Vec::new()),
            provider: Value::Fixed(None),
            default_provider: String::new(),
            default_key: String::new(),
            test_prompt: Value::Fixed("Reply with the word ready.".to_owned()),
            result: Value::Fixed(None),
            on_provider_change: None,
            on_validate: None,
            validation: Value::Fixed(None),
            on_keys_link: None,
            on_test: None,
            on_list_models: None,
            on_save: None,
        }
    }
}

impl ApiKeySetupProps {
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

    /// Sets the providers.
    #[must_use]
    pub fn providers<M>(mut self, value: impl IntoValue<Vec<ApiKeyProvider>, M>) -> Self {
        self.providers = value.into_value();
        self
    }

    /// Sets the provider.
    #[must_use]
    pub fn provider<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.provider = value.into_value();
        self
    }

    /// Sets the default provider.
    #[must_use]
    pub fn default_provider(mut self, value: String) -> Self {
        self.default_provider = value;
        self
    }

    /// Sets the default key.
    #[must_use]
    pub fn default_key(mut self, value: String) -> Self {
        self.default_key = value;
        self
    }

    /// Sets the test prompt.
    #[must_use]
    pub fn test_prompt<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.test_prompt = value.into_value();
        self
    }

    /// Sets the result.
    #[must_use]
    pub fn result<M>(mut self, value: impl IntoValue<Option<ApiKeyTestResult>, M>) -> Self {
        self.result = value.into_value();
        self
    }

    /// Registers the on provider change handler.
    #[must_use]
    pub fn on_provider_change(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_provider_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on validate handler.
    #[must_use]
    pub fn on_validate(mut self, handler: impl Fn(String, String, u64) + 'static) -> Self {
        self.on_validate = Some(Rc::new(handler));
        self
    }

    /// Supplies validation for the revision reported to the application.
    #[must_use]
    pub fn validation<M>(mut self, value: impl IntoValue<Option<ApiKeyValidation>, M>) -> Self {
        self.validation = value.into_value();
        self
    }

    /// Opens the active provider's key management link.
    #[must_use]
    pub fn on_keys_link(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_keys_link = Some(Rc::new(handler));
        self
    }

    /// Registers the on test handler.
    #[must_use]
    pub fn on_test(mut self, handler: impl Fn(u64, String, String, String) + 'static) -> Self {
        self.on_test = Some(Rc::new(handler));
        self
    }

    /// Registers the on list models handler.
    #[must_use]
    pub fn on_list_models(mut self, handler: impl Fn(String, String) + 'static) -> Self {
        self.on_list_models = Some(Rc::new(handler));
        self
    }

    /// Registers the on save handler.
    #[must_use]
    pub fn on_save(mut self, handler: impl Fn(ApiKeySetupSubmission) + 'static) -> Self {
        self.on_save = Some(Rc::new(handler));
        self
    }
}

/// Mounts api key setup.
#[must_use]
pub fn api_key_setup(props: ApiKeySetupProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let providers = Computed::new(move || crate::read(&props.providers));
        let provider = Computed::new(move || crate::read(&props.provider));
        let default_provider = props.default_provider;
        let default_key = props.default_key;
        let test_prompt = Computed::new(move || crate::read(&props.test_prompt));
        let result = Computed::new(move || crate::read(&props.result));
        let validation = Computed::new(move || crate::read(&props.validation));
        let on_provider_change = props.on_provider_change;
        let on_validate = props.on_validate;
        let on_test = props.on_test;
        let on_list_models = props.on_list_models;
        let on_save = props.on_save;
        let local = Signal::new(default_provider);
        let field = TextField::new(default_key);
        let attempted = Signal::new(None::<(String, u64, u64)>);
        let model = Signal::new(None::<String>);
        let active = move || {
            provider
                .get()
                .filter(|id| providers.with(|all| all.iter().any(|item| item.id == *id)))
                .or_else(|| {
                    if provider.get().is_none() {
                        providers.with(|all| {
                            all.iter()
                                .find(|item| item.id == local.get())
                                .or_else(|| all.first())
                                .map(|item| item.id.clone())
                        })
                    } else {
                        None
                    }
                })
        };
        let _provider_change = gui::watch(active, move |_, _| {
            field.set_text(String::new());
            attempted.set(None);
            model.set(None);
        });
        let format_valid = move || {
            let key = field.text();
            active().is_some_and(|id| {
                !key.trim().is_empty()
                    && providers.with(|all| {
                        all.iter()
                            .find(|row| row.id == id)
                            .is_some_and(|row| row.prefix.as_ref().is_none_or(|prefix| key.starts_with(prefix)))
                    })
            })
        };
        let current_validation = move || {
            let provider = active()?;
            validation
                .get()
                .filter(|reply| reply.provider == provider && reply.revision == field.revision())
        };
        let validates = on_validate.is_some();
        let validate = Rc::new(move || {
            if format_valid()
                && let (Some(id), Some(validate)) = (active(), &on_validate)
            {
                validate(id, field.text(), field.revision());
            }
        });
        let validate_edits = validate.clone();
        let _validate = gui::watch(
            move || field.revision(),
            move |_, _| {
                attempted.set(None);
                model.set(None);
                validate_edits();
            },
        );
        let valid = move || format_valid() && (!validates || current_validation().is_some_and(|reply| reply.valid));
        let current_result = move || {
            let (id, key_revision, attempt) = attempted.get()?;
            if active().as_ref() != Some(&id) || field.revision() != key_revision {
                return None;
            }
            result.get().filter(|answer| answer.attempt == attempt)
        };
        let enabled_test = on_test.is_some();
        let testing = move || attempted.get().is_some() && current_result().is_none();
        let run_test = Rc::new(move || {
            if !valid() || testing() || field.edit.with_untracked(|edit| edit.preedit().is_some()) {
                return;
            }
            if let (Some(id), Some(test)) = (active(), &on_test) {
                let attempt = gui::random::next_u64();
                let key = field.text();
                attempted.set(Some((id.clone(), field.revision(), attempt)));
                test(attempt, id.clone(), key.clone(), test_prompt.get());
                if let Some(list) = &on_list_models {
                    list(id, key);
                }
            }
        });
        let initial_test = run_test.clone();
        gui::component::on_mounted(move || {
            validate();
            if attempted.get_untracked().is_none() {
                initial_test();
            }
        });
        let validated_test = run_test.clone();
        let _test_validated = gui::watch(
            move || (field.revision(), valid()),
            move |(_, allowed), _| {
                if *allowed && attempted.get_untracked().is_none() {
                    validated_test();
                }
            },
        );
        let can_save = on_save.is_some();
        let ready =
            move || current_result().is_some_and(|answer| answer.ok && answer.models.iter().any(|model| !model.off));
        let save = crate::evals::scores_parts::OnePress::new(move || (current_result(), model.get()));
        card("api-key-setup")
            .child(reading(|| "Connect with an API key".to_owned()).font_weight(600))
            .child(billing_rows(
                move || ordered_ids(providers.get().into_iter().map(|row| row.id)),
                move |id| {
                    let tap = id.clone();
                    let on_provider_change = on_provider_change.clone();
                    let pressed = id.clone();
                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                        .into_div()
                        .aria_pressed(move || {
                            Some(if active().as_ref() == Some(&pressed) {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                        })
                        .on_click(move |_| {
                            if provider.get().is_none() {
                                local.set(tap.clone());
                            }
                            if let Some(callback) = &on_provider_change {
                                callback(tap.clone());
                            }
                        })
                        .child(reading(move || {
                            providers.with(|all| {
                                all.iter()
                                    .find(|row| row.id == id)
                                    .map_or_else(String::new, |row| row.name.clone())
                            })
                        }))
                },
            ))
            .child(
                shadcn::input()
                    .field(field)
                    .input_type(InputType::Password)
                    .named("api-key-setup-key")
                    .map(move |view| view.aria_label(Some(words.label("API key")))),
            )
            .child(gui::component::show(
                move || current_validation().is_some_and(|reply| !reply.valid),
                move || {
                    reading(move || {
                        current_validation().map_or_else(String::new, |reply| redact(reply.message, &field.text()))
                    })
                    .role(Role::Alert)
                },
            ))
            .child(gui::component::show(
                move || active().is_some() && format_valid() && validates && current_validation().is_none(),
                || status_line(|| "Checking key format and access…".to_owned()),
            ))
            .child({
                let href = move || {
                    let id = active()?;
                    providers.with(|all| {
                        all.iter()
                            .find(|provider| provider.id == id)
                            .and_then(|provider| provider.keys_url.clone())
                    })
                };
                let on_link = props.on_keys_link;
                gui::component::show(
                    move || href().is_some(),
                    move || {
                        let on_link = on_link.clone();
                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                            .disabled(on_link.is_none())
                            .on_click(move |_| {
                                if let (Some(link), Some(handler)) = (href(), &on_link) {
                                    handler(link);
                                }
                            })
                            .child(gui::text(words.label("Create a key")))
                    },
                )
            })
            .child(
                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                    .named("api-key-setup-test")
                    .disabled(move || !enabled_test || !valid() || testing())
                    .on_click(move |_| run_test())
                    .child(reading(move || {
                        if testing() { "Testing key…" } else { "Test key" }.to_owned()
                    })),
            )
            .child(status_line(move || match current_result() {
                Some(answer) if answer.ok => answer.latency_ms.map_or_else(
                    || "Key verified".to_owned(),
                    |ms| words.message("Key verified · {ms} ms", &[("ms", ms.to_string())]),
                ),
                Some(_) => String::new(),
                None if attempted.get().is_some() => "Testing key…".to_owned(),
                None => String::new(),
            }))
            .child(gui::component::show(
                move || current_result().is_some_and(|answer| !answer.ok),
                move || {
                    div().role(Role::Alert).child(reading(move || {
                        current_result().map_or_else(String::new, |answer| {
                            if answer.error.is_empty() {
                                "Key test failed. Check the provider and key, then try again.".to_owned()
                            } else {
                                redact(answer.error, &field.text())
                            }
                        })
                    }))
                },
            ))
            .child(gui::component::show(
                move || current_result().is_some_and(|answer| answer.ok),
                move || {
                    reading(move || {
                        current_result().map_or_else(String::new, |answer| {
                            let status = answer.status_code.map_or_else(String::new, |code| {
                                words.message("HTTP {code} · ", &[("code", code.to_string())])
                            });
                            let tokens = answer.tokens.map_or_else(String::new, |tokens| {
                                words.message(" · {tokens} tokens", &[("tokens", tokens.to_string())])
                            });
                            format!("{status}{}{tokens}", redact(answer.output, &field.text()))
                        })
                    })
                    .animation(crate::motion::enter(0.22))
                },
            ))
            .child(gui::component::show(
                move || current_result().is_some_and(|answer| answer.ok && answer.models.iter().all(|model| model.off)),
                || status_line(|| "No available models for this key".to_owned()),
            ))
            .child(billing_rows(
                move || {
                    current_result()
                        .filter(|answer| answer.ok)
                        .map_or_else(Vec::new, |answer| {
                            ordered_ids(
                                answer
                                    .models
                                    .into_iter()
                                    .filter(|model| !model.off)
                                    .map(|model| model.id),
                            )
                        })
                },
                move |id| {
                    let tap = id.clone();
                    let pressed = id.clone();
                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                        .into_div()
                        .aria_pressed(move || {
                            Some(if model.get().as_ref() == Some(&pressed) {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                        })
                        .on_click(move |_| model.set(Some(tap.clone())))
                        .child(reading(move || {
                            current_result()
                                .and_then(|answer| answer.models.into_iter().find(|entry| entry.id == id))
                                .map_or_else(String::new, |entry| entry.name)
                        }))
                },
            ))
            .child(
                shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Sm)
                    .named("api-key-setup-save")
                    .disabled(move || !can_save || !ready() || save.held())
                    .on_click(move |_| {
                        if let (Some(answer), Some(provider), Some(callback)) =
                            (current_result().filter(|answer| answer.ok), active(), &on_save)
                        {
                            let models = answer.models.into_iter().filter(|entry| !entry.off).collect::<Vec<_>>();
                            let default_model = model
                                .get()
                                .filter(|id| models.iter().any(|entry| entry.id == *id))
                                .or_else(|| {
                                    models
                                        .iter()
                                        .find(|entry| entry.recommended)
                                        .or_else(|| models.first())
                                        .map(|entry| entry.id.clone())
                                });
                            if let Some(default_model) = default_model
                                && save.take()
                            {
                                callback(ApiKeySetupSubmission {
                                    provider,
                                    key: field.text(),
                                    models: models.into_iter().map(|entry| entry.id).collect(),
                                    default_model,
                                });
                            }
                        }
                    })
                    .child(reading(|| "Save key".to_owned())),
            )
    })
    .into_element()
}
