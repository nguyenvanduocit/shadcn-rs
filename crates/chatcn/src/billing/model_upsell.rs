//! Model upsell.

use super::capability_card::{
    BillingLabels, BillingLocale, billing_rows_with, card, ordered_ids, provide_billing_text, reading, status_line,
};
use super::mobile_paywall::BillingStatus;
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, NamedKey, Role, Side, SideAlign, Signal, TextField, div};
use std::rc::Rc;

type LabelFn = Rc<dyn Fn(&str) -> String>;
type MarkFn = Rc<dyn Fn(&str) -> Element>;
/// A model option shown in the upsell picker.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UpsellModel {
    /// Model identifier.
    pub id: String,
    /// Display name of the model.
    pub name: String,
    /// Identifier of the provider offering the model.
    pub provider: String,
    /// Required plan, if the model is locked behind an upgrade.
    pub plan: Option<String>,
    /// Text describing what the upgrade unlocks.
    pub unlocks: String,
    /// Highlights shown for the model.
    pub highlights: Vec<String>,
    /// Whether the model is unavailable for selection.
    pub disabled: bool,
}
/// A provider used to group model options.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UpsellProvider {
    /// Provider identifier.
    pub id: String,
    /// Display name of the provider.
    pub name: String,
}

/// Inputs and application actions for model upsell.
#[non_exhaustive]
#[derive(Clone)]
pub struct ModelUpsellProps {
    labels: BillingLabels,
    locale: BillingLocale,
    models: Value<Vec<UpsellModel>>,
    providers: Value<Vec<UpsellProvider>>,
    value: Value<Option<String>>,
    default_value: String,
    inline: Value<bool>,
    open: Value<Option<bool>>,
    default_open: bool,
    loading: Value<bool>,
    disabled: Value<bool>,
    status: Value<BillingStatus>,
    error: Value<String>,
    on_open_change: Option<Rc<dyn Fn(bool)>>,
    on_value_change: Option<Rc<dyn Fn(String)>>,
    on_upgrade: Option<Rc<dyn Fn(UpsellModel)>>,
    size: shadcn::ButtonSize,
    side: Side,
    align: SideAlign,
    upgrade_label: Option<LabelFn>,
    provider_mark: Option<MarkFn>,
}

impl Default for ModelUpsellProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            models: Value::Fixed(Vec::new()),
            providers: Value::Fixed(Vec::new()),
            value: Value::Fixed(None),
            default_value: String::new(),
            inline: Value::Fixed(false),
            open: Value::Fixed(None),
            default_open: false,
            loading: Value::Fixed(false),
            disabled: Value::Fixed(false),
            status: Value::Fixed(BillingStatus::Idle),
            error: Value::Fixed("Unable to upgrade".to_owned()),
            on_open_change: None,
            on_value_change: None,
            on_upgrade: None,
            size: shadcn::ButtonSize::Sm,
            side: Side::Top,
            align: SideAlign::Start,
            upgrade_label: None,
            provider_mark: None,
        }
    }
}

impl ModelUpsellProps {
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

    /// Sets the trigger size.
    #[must_use]
    pub fn size(mut self, size: shadcn::ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the menu placement.
    #[must_use]
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Sets the menu alignment.
    #[must_use]
    pub fn align(mut self, align: SideAlign) -> Self {
        self.align = align;
        self
    }

    /// Formats the upgrade action for the required plan.
    #[must_use]
    pub fn upgrade_label(mut self, label: impl Fn(&str) -> String + 'static) -> Self {
        self.upgrade_label = Some(Rc::new(label));
        self
    }

    /// Supplies a provider mark by provider id.
    #[must_use]
    pub fn render_provider_mark(mut self, mark: impl Fn(&str) -> Element + 'static) -> Self {
        self.provider_mark = Some(Rc::new(mark));
        self
    }

    /// Sets the models.
    #[must_use]
    pub fn models<M>(mut self, value: impl IntoValue<Vec<UpsellModel>, M>) -> Self {
        self.models = value.into_value();
        self
    }

    /// Sets the providers.
    #[must_use]
    pub fn providers<M>(mut self, value: impl IntoValue<Vec<UpsellProvider>, M>) -> Self {
        self.providers = value.into_value();
        self
    }

    /// Sets the value.
    #[must_use]
    pub fn value<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.value = value.into_value();
        self
    }

    /// Sets the default value.
    #[must_use]
    pub fn default_value(mut self, value: String) -> Self {
        self.default_value = value;
        self
    }

    /// Sets the inline.
    #[must_use]
    pub fn inline<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.inline = value.into_value();
        self
    }

    /// Sets the open.
    #[must_use]
    pub fn open<M>(mut self, value: impl IntoValue<Option<bool>, M>) -> Self {
        self.open = value.into_value();
        self
    }

    /// Sets the default open.
    #[must_use]
    pub fn default_open(mut self, value: bool) -> Self {
        self.default_open = value;
        self
    }

    /// Sets the loading.
    #[must_use]
    pub fn loading<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.loading = value.into_value();
        self
    }

    /// Sets the disabled.
    #[must_use]
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }

    /// Sets the status.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<BillingStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Sets the error.
    #[must_use]
    pub fn error<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error = value.into_value();
        self
    }

    /// Registers the on open change handler.
    #[must_use]
    pub fn on_open_change(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on value change handler.
    #[must_use]
    pub fn on_value_change(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on upgrade handler.
    #[must_use]
    pub fn on_upgrade(mut self, handler: impl Fn(UpsellModel) + 'static) -> Self {
        self.on_upgrade = Some(Rc::new(handler));
        self
    }
}

/// Mounts model upsell.
#[must_use]
pub fn model_upsell(props: ModelUpsellProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let models = Computed::new(move || crate::read(&props.models));
        let providers = Computed::new(move || crate::read(&props.providers));
        let value = Computed::new(move || crate::read(&props.value));
        let default_value = props.default_value;
        let inline = Computed::new(move || crate::read(&props.inline));
        let open = Computed::new(move || crate::read(&props.open));
        let default_open = props.default_open;
        let loading = Computed::new(move || crate::read(&props.loading));
        let disabled = Computed::new(move || crate::read(&props.disabled));
        let status = Computed::new(move || crate::read(&props.status));
        let error = Computed::new(move || crate::read(&props.error));
        let on_open_change = props.on_open_change;
        let on_value_change = props.on_value_change;
        let on_upgrade = props.on_upgrade;
        let selected = Signal::new(default_value);
        let local_open = Signal::new(default_open);
        let query = TextField::new(String::new());
        let active = Signal::new(None::<String>);
        let pending = crate::evals::scores_parts::OnePress::new(move || status.get());
        let enabled =
            move || !disabled.get() && !loading.get() && status.get() != BillingStatus::Processing && !pending.held();
        let shown = move || open.get().unwrap_or_else(|| local_open.get());
        let toggle = Rc::new(move |next| {
            if open.get().is_none() {
                local_open.set(next);
            }
            if let Some(callback) = &on_open_change {
                callback(next);
            }
        });
        let list = gui::list::ListState::new(36.0);
        let found = Computed::new(move || {
            let needle = query.text().trim().to_lowercase();
            models.with(|models| {
                let mut matching = models
                    .iter()
                    .filter(|model| {
                        let provider = providers.with(|all| {
                            all.iter()
                                .find(|provider| provider.id == model.provider)
                                .map_or_else(String::new, |provider| provider.name.clone())
                        });
                        format!(
                            "{} {} {} {} {} {}",
                            model.name,
                            model.provider,
                            provider,
                            model.plan.as_deref().unwrap_or_default(),
                            model.unlocks,
                            model.highlights.join(" ")
                        )
                        .to_lowercase()
                        .contains(&needle)
                    })
                    .collect::<Vec<_>>();
                providers.with(|providers| {
                    matching.sort_by(|a, b| {
                        let order = |id: &str| {
                            providers
                                .iter()
                                .position(|provider| provider.id == id)
                                .unwrap_or(usize::MAX)
                        };
                        order(&a.provider)
                            .cmp(&order(&b.provider))
                            .then_with(|| a.provider.cmp(&b.provider))
                    });
                });
                ordered_ids(matching.into_iter().map(|model| model.id.clone()))
            })
        });
        let focused = move || {
            active
                .get()
                .filter(|id| found.with(|ids| ids.contains(id)))
                .or_else(|| found.with(|ids| ids.first().cloned()))
        };
        let choose = Rc::new(move |id: String| {
            if !enabled() {
                return;
            }
            let model = models.with(|all| all.iter().find(|model| model.id == id && !model.disabled).cloned());
            if let Some(model) = model {
                if model.plan.is_some() {
                    active.set(Some(id));
                } else {
                    if value.get().is_none() {
                        selected.set(id.clone());
                    }
                    if let Some(callback) = &on_value_change {
                        callback(id);
                    }
                }
            }
        });
        let upgrade = Rc::new(move |id: String| {
            if !enabled() {
                return;
            }
            let model = models.with(|all| {
                all.iter()
                    .find(|item| item.id == id && item.plan.is_some() && !item.disabled)
                    .cloned()
            });
            if let (Some(model), Some(callback)) = (model, &on_upgrade)
                && pending.take()
            {
                callback(model);
            }
        });

        let provider_mark = props.provider_mark;
        let upgrade_label = props.upgrade_label;
        let close_picker = toggle.clone();
        let panel = move || {
            let provider_mark = provider_mark.clone();
            let upgrade_label = upgrade_label.clone();
            let choose_key = choose.clone();
            let upgrade_key = upgrade.clone();
            let choose_row = choose.clone();
            let upgrade_button = upgrade.clone();
            let close = close_picker.clone();
            let details = move || {
                let id = focused()?;
                models.with(|all| all.iter().find(|item| item.id == id && item.plan.is_some()).cloned())
            };
            crate::observability::parts::col(6.0)
                .on_key_down(move |event| {
                    if event.is(NamedKey::Escape) && !inline.get() {
                        close(false);
                        return true;
                    }
                    if !event.is(NamedKey::ArrowUp) && !event.is(NamedKey::ArrowDown) {
                        return false;
                    }
                    let current = focused();
                    if let Some(index) = found.with(|ids| ids.iter().position(|id| Some(id) == current.as_ref())) {
                        let next = if event.is(NamedKey::ArrowUp) {
                            index.saturating_sub(1)
                        } else {
                            index.saturating_add(1).min(found.with(Vec::len).saturating_sub(1))
                        };
                        active.set(found.with(|ids| ids.get(next).cloned()));
                        if let Ok(next) = u64::try_from(next) {
                            list.scroll_into_view(next);
                        }
                    }
                    true
                })
                .child(
                    shadcn::input()
                        .field(query)
                        .disabled(move || disabled.get())
                        .map(move |view| {
                            let choose = choose_key.clone();
                            let upgrade = upgrade_key.clone();
                            view.aria_label(Some(words.label("Filter models")))
                                .on_key_down(move |event| {
                                    if !event.is(NamedKey::Enter)
                                        || !query.edit.with_untracked(|edit| edit.preedit().is_none())
                                    {
                                        return false;
                                    }
                                    if let Some(id) = focused() {
                                        if models
                                            .with(|all| all.iter().any(|item| item.id == id && item.plan.is_some()))
                                        {
                                            upgrade(id);
                                        } else {
                                            choose(id);
                                        }
                                    }
                                    true
                                })
                        }),
                )
                .child(show(
                    move || loading.get(),
                    || status_line(|| "Loading models…".to_owned()),
                ))
                .child(
                    div()
                        .role(Role::ListBox)
                        .aria_label(Some(words.label("Models")))
                        .child(billing_rows_with(
                            &list,
                            move || found.get(),
                            move |id| {
                                let tap = id.clone();
                                let mark = provider_mark.clone();
                                let choose = choose_row.clone();
                                let item = Computed::new(move || {
                                    models.with(|all| {
                                        all.iter().find(|model| model.id == id).cloned().unwrap_or_default()
                                    })
                                });
                                let provider = move || item.with(|item| item.provider.clone());
                                let header = move || {
                                    found.with(|ids| {
                                        let provider = provider();
                                        models.with(|models| {
                                            ids.iter()
                                                .find(|id| {
                                                    models
                                                        .iter()
                                                        .any(|model| &model.id == *id && model.provider == provider)
                                                })
                                                .is_some_and(|id| item.with(|item| &item.id == id))
                                        })
                                    })
                                };
                                let title = move || {
                                    providers.with(|all| {
                                        all.iter()
                                            .find(|entry| entry.id == provider())
                                            .map_or_else(provider, |entry| entry.name.clone())
                                    })
                                };
                                crate::observability::parts::col(3.0)
                                    .child(show(header, move || {
                                        let mark = mark.clone();
                                        div()
                                            .child(gui::component::dynamic_view(provider, move |id| {
                                                mark.as_ref().map(|render| render(id))
                                            }))
                                            .child(reading(title).font_weight(600))
                                    }))
                                    .child(
                                        shadcn::button(
                                            move || {
                                                if focused().as_ref() == Some(&item.get().id) {
                                                    shadcn::ButtonVariant::Default
                                                } else {
                                                    shadcn::ButtonVariant::Ghost
                                                }
                                            },
                                            shadcn::ButtonSize::Sm,
                                        )
                                        .into_div()
                                        .role(Role::ListBoxOption)
                                        .aria_selected(move || {
                                            Some(value.get().unwrap_or_else(|| selected.get()) == item.get().id)
                                        })
                                        .aria_description(move || {
                                            item.get().plan.map_or_else(String::new, |plan| {
                                                words.message("Requires {plan}", &[("plan", plan)])
                                            })
                                        })
                                        .named("model-upsell-option")
                                        .disabled(move || !enabled() || item.get().disabled)
                                        .on_click(move |_| choose(tap.clone()))
                                        .child(reading(move || {
                                            item.with(|model| {
                                                model.plan.as_ref().map_or_else(
                                                    || model.name.clone(),
                                                    |plan| {
                                                        words.message(
                                                            "{0} · Requires {plan}",
                                                            &[
                                                                ("0", model.name.to_string()),
                                                                ("plan", plan.to_string()),
                                                            ],
                                                        )
                                                    },
                                                )
                                            })
                                        })),
                                    )
                            },
                        )),
                )
                .child(show(
                    move || details().is_some(),
                    move || {
                        let upgrade = upgrade_button.clone();
                        let upgrade_label = upgrade_label.clone();
                        div()
                            .role(Role::Status)
                            .aria_live(gui::Live::Polite)
                            .child(reading(move || {
                                details().map_or_else(String::new, |item| {
                                    words.message(
                                        "{0} · {1}",
                                        &[("0", item.unlocks.to_string()), ("1", item.highlights.join(", "))],
                                    )
                                })
                            }))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("model-upsell-upgrade")
                                    .disabled(move || !enabled())
                                    .on_click(move |_| {
                                        if let Some(item) = details() {
                                            upgrade(item.id);
                                        }
                                    })
                                    .child(reading(move || {
                                        let name = details().and_then(|item| item.plan).unwrap_or_default();
                                        upgrade_label.as_ref().map_or_else(
                                            || words.message("Upgrade to {name}", &[("name", name.to_string())]),
                                            |label| label(&name),
                                        )
                                    })),
                            )
                    },
                ))
                .child(show(
                    move || status.get() == BillingStatus::Failed,
                    move || reading(move || error.get()).role(Role::Alert),
                ))
        };
        let panel_open = Signal::new(gui::untrack(shown));
        let _sync_open = gui::watch(shown, move |next, _| panel_open.set(*next));
        let _clear_search = gui::watch(shown, move |shown, _| {
            if !*shown {
                query.set_text(String::new());
                active.set(None);
            }
        });
        let panel_inline = panel.clone();
        card("model-upsell")
            .child(show(move || inline.get(), panel_inline))
            .child(show(
                move || !inline.get(),
                move || {
                    let panel = panel.clone();
                    let toggle = toggle.clone();
                    let trigger = shadcn::button(shadcn::ButtonVariant::Outline, props.size)
                        .named("model-upsell-trigger")
                        .disabled(move || disabled.get())
                        .child(reading(move || {
                            let id = value.get().unwrap_or_else(|| selected.get());
                            models.with(|all| {
                                all.iter()
                                    .find(|item| item.id == id)
                                    .map_or_else(|| "Choose model".to_owned(), |item| item.name.clone())
                            })
                        }))
                        .into_div();
                    shadcn::popover(trigger, move |view| {
                        view.side(props.side).align(props.align).child(panel())
                    })
                    .open(gui::Model::bind(panel_open).on_change(move |next| {
                        toggle(next);
                        panel_open.set(shown());
                    }))
                },
            ))
    })
    .into_element()
}
