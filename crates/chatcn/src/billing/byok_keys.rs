//! Bring your own keys.

use super::capability_card::{
    BillingLabels, BillingLocale, action, billing_rows, card, ordered_ids, provide_billing_text, reading, status_line,
};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, FocusHandle, InputType, NamedKey, Role, Signal, TextField, div};
use std::rc::Rc;

type ValidateCallback = Rc<dyn Fn(String, String, u64)>;
/// Verification state of a saved provider key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ByokKeyStatus {
    /// The key has not been tested.
    #[default]
    Untested,
    /// A key test is in progress.
    Testing,
    /// The key passed its test.
    Working,
    /// The key failed its test.
    Invalid,
}
/// A provider and its saved key status in the key manager.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ByokProvider {
    /// Provider identifier.
    pub id: String,
    /// Display name of the provider.
    pub name: String,
    /// Whether a key is saved for this provider.
    pub has_key: bool,
    /// The final four characters supplied by the account service.
    pub ending: Option<String>,
    /// Optional prefix required for a key entered for this provider.
    pub format: Option<String>,
    /// Verification state of the saved key.
    pub status: ByokKeyStatus,
    /// Time when the key was last checked, if known.
    pub checked_at: Option<std::time::SystemTime>,
    /// Description of what the key is used for.
    pub used_for: String,
    /// Usage text shown for this provider.
    pub usage: String,
    /// Optional error message for an invalid key.
    pub error: Option<String>,
}

/// Inputs and application actions for bring your own keys.
#[non_exhaustive]
#[derive(Clone)]
pub struct ByokKeysProps {
    labels: BillingLabels,
    locale: BillingLocale,
    providers: Value<Vec<ByokProvider>>,
    now: Value<Option<std::time::SystemTime>>,
    on_test: Option<Rc<dyn Fn(String)>>,
    on_validate: Option<ValidateCallback>,
    validation: Value<Option<super::api_key_setup::ApiKeyValidation>>,
    on_save: Option<Rc<dyn Fn(String, String)>>,
    on_remove: Option<Rc<dyn Fn(String)>>,
}

impl Default for ByokKeysProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            providers: Value::Fixed(Vec::new()),
            now: Value::Fixed(None),
            on_test: None,
            on_validate: None,
            validation: Value::Fixed(None),
            on_save: None,
            on_remove: None,
        }
    }
}

impl ByokKeysProps {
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
    pub fn providers<M>(mut self, value: impl IntoValue<Vec<ByokProvider>, M>) -> Self {
        self.providers = value.into_value();
        self
    }

    /// Sets the now.
    #[must_use]
    pub fn now<M>(mut self, value: impl IntoValue<Option<std::time::SystemTime>, M>) -> Self {
        self.now = value.into_value();
        self
    }

    /// Registers the on test handler.
    #[must_use]
    pub fn on_test(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_test = Some(Rc::new(handler));
        self
    }

    /// Registers the on validate handler.
    #[must_use]
    pub fn on_validate(mut self, handler: impl Fn(String, String, u64) + 'static) -> Self {
        self.on_validate = Some(Rc::new(handler));
        self
    }

    /// Supplies an answer to a replacement-key validation request.
    #[must_use]
    pub fn validation<M>(mut self, value: impl IntoValue<Option<super::api_key_setup::ApiKeyValidation>, M>) -> Self {
        self.validation = value.into_value();
        self
    }

    /// Registers the on save handler.
    #[must_use]
    pub fn on_save(mut self, handler: impl Fn(String, String) + 'static) -> Self {
        self.on_save = Some(Rc::new(handler));
        self
    }

    /// Registers the on remove handler.
    #[must_use]
    pub fn on_remove(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }
}

/// Mounts bring your own keys.
#[must_use]
pub fn byok_keys(props: ByokKeysProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let providers = Computed::new(move || crate::read(&props.providers));
        let now = Computed::new(move || crate::read(&props.now));
        let validation = Computed::new(move || crate::read(&props.validation));
        let on_test = props.on_test;
        let on_validate = props.on_validate;
        let on_save = props.on_save;
        let on_remove = props.on_remove;
        let editor = Signal::new(None::<String>);
        let removing = Signal::new(None::<String>);
        let validation_id = Signal::new(0_u64);
        let tick = crate::agents::parts::use_now(std::time::Duration::from_secs(60), move || {
            now.get().is_none() && providers.with(|all| all.iter().any(|provider| provider.checked_at.is_some()))
        });
        card("byok-keys")
            .child(reading(|| "Provider keys".to_owned()).font_weight(600))
            .child(billing_rows(
                move || ordered_ids(providers.get().into_iter().map(|row| row.id)),
                move |id| {
                    let id_for_data = id.clone();
                    let item = Computed::new(move || {
                        providers.with(|all| {
                            all.iter()
                                .find(|item| item.id == id_for_data)
                                .cloned()
                                .unwrap_or_default()
                        })
                    });
                    let edit_id = id.clone();
                    let active = move || editor.with(|current| current.as_ref() == Some(&item.get().id));
                    let test = on_test.clone();
                    let remove = on_remove.clone();
                    let validate = on_validate.clone();
                    let save = on_save.clone();
                    let test_guard = crate::evals::scores_parts::OnePress::new(move || item.get());
                    let remove_guard = crate::evals::scores_parts::OnePress::new(move || item.get());
                    let remove_focus = FocusHandle::new();
                    let confirm_id = id.clone();
                    let request_id = id;
                    let confirm = move || removing.get().as_ref() == Some(&confirm_id) && item.get().has_key;
                    crate::observability::parts::col(5.0)
                        .child(reading(move || item.get().name).font_weight(600))
                        .child(status_line(move || {
                            item.with(|item| {
                                let mask = match item
                                    .ending
                                    .as_ref()
                                    .filter(|ending| item.has_key && ending.chars().count() == 4)
                                {
                                    Some(ending) => {
                                        words.message("•••••••• ending in {ending}", &[("ending", ending.clone())])
                                    }
                                    None if item.has_key => "••••••••".to_owned(),
                                    None => words.label("No key"),
                                };
                                let status = words.label(match item.status {
                                    ByokKeyStatus::Untested => "Untested",
                                    ByokKeyStatus::Testing => "Testing",
                                    ByokKeyStatus::Working => "Working",
                                    ByokKeyStatus::Invalid => "Invalid",
                                });
                                words.message("{key} · {status}", &[("key", mask), ("status", status)])
                            })
                        }))
                        .child(show(
                            move || item.with(|item| item.status == ByokKeyStatus::Invalid),
                            move || {
                                reading(move || {
                                    item.with(|item| {
                                        item.error
                                            .clone()
                                            .unwrap_or_else(|| "This key needs to be replaced.".to_owned())
                                    })
                                })
                                .role(Role::Alert)
                            },
                        ))
                        .child(reading(move || {
                            item.with(|item| format!("{} {}", item.usage, item.used_for))
                        }))
                        .child(reading(move || {
                            let _sample = tick.get();
                            item.get().checked_at.map_or_else(
                                || "Never checked".to_owned(),
                                |checked| {
                                    let now = now.get().unwrap_or_else(gui::clock::wall_time);
                                    let elapsed = now.duration_since(checked).unwrap_or_default().as_secs();
                                    if elapsed < 60 {
                                        "Checked just now".to_owned()
                                    } else {
                                        words.message(
                                            "Checked {0} min ago",
                                            &[("0", format!("{}", elapsed.checked_div(60).unwrap_or_default()))],
                                        )
                                    }
                                },
                            )
                        }))
                        .child(action(
                            "byok-keys-edit",
                            "Add or replace key",
                            Some(Rc::new(move || editor.set(Some(edit_id.clone())))),
                            || true,
                        ))
                        .child(show(
                            move || item.with(|item| item.has_key),
                            move || {
                                let test = test.clone().map(|callback| -> Rc<dyn Fn()> {
                                    Rc::new(move || {
                                        if test_guard.take() {
                                            callback(item.get().id);
                                        }
                                    })
                                });
                                let can_remove = remove.is_some();
                                let remove = remove.clone();
                                let request_id = request_id.clone();
                                div()
                                    .child(action("byok-keys-test", "Test", test, move || {
                                        !test_guard.held() && item.get().status != ByokKeyStatus::Testing
                                    }))
                                    .child(can_remove.then(|| {
                                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                            .named("byok-keys-remove")
                                            .track_focus(remove_focus)
                                            .disabled(move || remove_guard.held())
                                            .on_click(move |_| removing.set(Some(request_id.clone())))
                                            .child(gui::text(words.label("Remove")))
                                    }))
                                    .child(show(confirm.clone(), move || {
                                        let remove = remove.clone();
                                        let cancel = FocusHandle::new();
                                        gui::component::on_mounted(move || cancel.focus());
                                        let exit = move || {
                                            removing.set(None);
                                            remove_focus.focus();
                                        };
                                        div()
                                            .role(Role::Group)
                                            .aria_label(Some(words.label("Remove key")))
                                            .on_key_down(move |event| {
                                                if event.is(NamedKey::Escape) {
                                                    exit();
                                                    true
                                                } else {
                                                    false
                                                }
                                            })
                                            .child(reading(move || {
                                                words.message("Remove the key for {0}?", &[("0", item.get().name)])
                                            }))
                                            .child(
                                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                                    .named("byok-keys-keep")
                                                    .track_focus(cancel)
                                                    .on_click(move |_| exit())
                                                    .child(gui::text(words.label("Cancel"))),
                                            )
                                            .child(
                                                shadcn::button(
                                                    shadcn::ButtonVariant::Destructive,
                                                    shadcn::ButtonSize::Sm,
                                                )
                                                .named("byok-keys-confirm-remove")
                                                .on_click(move |_| {
                                                    if let Some(callback) = &remove
                                                        && item.get().has_key
                                                        && remove_guard.take()
                                                    {
                                                        callback(item.get().id);
                                                        exit();
                                                    }
                                                })
                                                .child(gui::text(words.label("Remove key"))),
                                            )
                                    }))
                            },
                        ))
                        .child(show(active, move || {
                            let field = TextField::new(String::new());
                            let validate = validate.clone();
                            let save = save.clone();
                            let validates = validate.is_some();
                            let requested = Signal::new(None::<(u64, u64)>);
                            let _validation = gui::watch(
                                move || field.revision(),
                                move |field_revision, _| {
                                    requested.set(None);
                                    if let Some(callback) = &validate {
                                        let key = field.text();
                                        if !key.is_empty()
                                            && let Some(id) = validation_id.get_untracked().checked_add(1)
                                        {
                                            validation_id.set(id);
                                            requested.set(Some((id, *field_revision)));
                                            callback(item.get().id, key, id);
                                        }
                                    }
                                },
                            );
                            let reply = move || {
                                let (id, revision) = requested.get()?;
                                if field.revision() != revision {
                                    return None;
                                }
                                validation
                                    .get()
                                    .filter(|reply| reply.provider == item.get().id && reply.revision == id)
                            };
                            let valid = move || {
                                let key = field.text();
                                !key.trim().is_empty()
                                    && item
                                        .with(|item| item.format.as_ref().is_none_or(|prefix| key.starts_with(prefix)))
                                    && (!validates || reply().is_some_and(|reply| reply.valid))
                                    && field.edit.with_untracked(|edit| edit.preedit().is_none())
                            };
                            div()
                                .child(
                                    shadcn::input()
                                        .field(field)
                                        .input_type(InputType::Password)
                                        .map(move |view| view.aria_label(Some(words.label("Replacement API key")))),
                                )
                                .child(show(
                                    move || reply().is_some_and(|reply| !reply.valid),
                                    || {
                                        reading(|| "The replacement key could not be validated.".to_owned())
                                            .role(Role::Alert)
                                    },
                                ))
                                .child(show(
                                    move || validates && requested.get().is_some() && reply().is_none(),
                                    || status_line(|| "Checking replacement key…".to_owned()),
                                ))
                                .child(action(
                                    "byok-keys-save",
                                    "Save",
                                    save.map(|callback| -> Rc<dyn Fn()> {
                                        Rc::new(move || {
                                            if valid() {
                                                callback(item.get().id, field.text());
                                                editor.set(None);
                                            }
                                        })
                                    }),
                                    valid,
                                ))
                                .child(action(
                                    "byok-keys-cancel",
                                    "Cancel",
                                    Some(Rc::new(move || editor.set(None))),
                                    || true,
                                ))
                        }))
                },
            ))
    })
    .into_element()
}
