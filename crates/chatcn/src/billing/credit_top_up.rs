//! Credit top up.

use super::capability_card::{
    BillingLabels, BillingLocale, action, billing_error, billing_rows, card, choice_card, ordered_ids,
    provide_billing_text, radio_dot, radio_group, radio_item, reading, status_line,
};
use super::mobile_paywall::BillingStatus;
use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Signal, TextField, div};
use std::rc::Rc;
/// A fixed quantity of credits offered at a set price.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreditPack {
    /// Credit pack identifier.
    pub id: String,
    /// Number of credits in the pack.
    pub credits: u32,
    /// Price of the pack in the configured currency.
    pub price: f64,
    /// Display label for the pack.
    pub label: String,
}
/// Limits and pricing for a custom credit purchase.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CustomCredits {
    /// Minimum number of credits that can be purchased.
    pub min: u32,
    /// Maximum number of credits that can be purchased.
    pub max: u32,
    /// Price of one custom credit in the configured currency.
    pub price_per_credit: f64,
}
/// Automatic credit top-up settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AutoTopUp {
    /// Whether automatic top-up is enabled.
    pub enabled: bool,
    /// Credit balance threshold for automatic top-up.
    pub threshold: u32,
}
/// Receipt details shown after a credit purchase.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreditReceipt {
    /// Identifier of the receipt.
    pub receipt_id: String,
    /// Credit balance after the purchase.
    pub balance: f64,
    /// Display text for when payment was made.
    pub paid_at: String,
}
/// A credit purchase request sent to the application.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreditPurchase {
    /// Selected pack identifier, absent for a custom quantity.
    pub pack_id: Option<String>,
    /// Number of credits to purchase.
    pub credits: u32,
    /// Total purchase price in the configured currency.
    pub total: f64,
    /// Automatic top-up settings submitted with the purchase.
    pub auto_top_up: AutoTopUp,
}

/// Inputs and application actions for credit top up.
#[non_exhaustive]
#[derive(Clone)]
pub struct CreditTopUpProps {
    labels: BillingLabels,
    locale: BillingLocale,
    packs: Value<Vec<CreditPack>>,
    value: Value<Option<String>>,
    default_value: String,
    custom: Value<Option<CustomCredits>>,
    best_value: Value<Option<String>>,
    auto_top_up: Value<Option<AutoTopUp>>,
    default_auto_top_up: AutoTopUp,
    thresholds: Value<Vec<u32>>,
    balance: Value<f64>,
    unit: Value<String>,
    payment_method: Value<String>,
    status: Value<BillingStatus>,
    error: Value<String>,
    receipt: Value<Option<CreditReceipt>>,
    currency: Value<String>,
    on_value_change: Option<Rc<dyn Fn(String)>>,
    on_auto_top_up_change: Option<Rc<dyn Fn(AutoTopUp)>>,
    on_purchase: Option<Rc<dyn Fn(CreditPurchase)>>,
    on_done: Option<Rc<dyn Fn()>>,
    on_download_receipt: Option<Rc<dyn Fn(CreditReceipt)>>,
}

impl Default for CreditTopUpProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            packs: Value::Fixed(Vec::new()),
            value: Value::Fixed(None),
            default_value: String::new(),
            custom: Value::Fixed(None),
            best_value: Value::Fixed(None),
            auto_top_up: Value::Fixed(None),
            default_auto_top_up: AutoTopUp::default(),
            thresholds: Value::Fixed(vec![100, 250, 500]),
            balance: Value::Fixed(0.0),
            unit: Value::Fixed("credits".to_owned()),
            payment_method: Value::Fixed("".to_owned()),
            status: Value::Fixed(BillingStatus::Idle),
            error: Value::Fixed("Payment failed".to_owned()),
            receipt: Value::Fixed(None),
            currency: Value::Fixed("USD".to_owned()),
            on_value_change: None,
            on_auto_top_up_change: None,
            on_purchase: None,
            on_done: None,
            on_download_receipt: None,
        }
    }
}

impl CreditTopUpProps {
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

    /// Sets the packs.
    #[must_use]
    pub fn packs<M>(mut self, value: impl IntoValue<Vec<CreditPack>, M>) -> Self {
        self.packs = value.into_value();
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

    /// Sets the custom.
    #[must_use]
    pub fn custom<M>(mut self, value: impl IntoValue<Option<CustomCredits>, M>) -> Self {
        self.custom = value.into_value();
        self
    }

    /// Sets the best value.
    #[must_use]
    pub fn best_value<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.best_value = value.into_value();
        self
    }

    /// Sets the auto top up.
    #[must_use]
    pub fn auto_top_up<M>(mut self, value: impl IntoValue<Option<AutoTopUp>, M>) -> Self {
        self.auto_top_up = value.into_value();
        self
    }

    /// Sets the default auto top up.
    #[must_use]
    pub fn default_auto_top_up(mut self, value: AutoTopUp) -> Self {
        self.default_auto_top_up = value;
        self
    }

    /// Sets the thresholds.
    #[must_use]
    pub fn thresholds<M>(mut self, value: impl IntoValue<Vec<u32>, M>) -> Self {
        self.thresholds = value.into_value();
        self
    }

    /// Sets the balance.
    #[must_use]
    pub fn balance<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.balance = value.into_value();
        self
    }

    /// Sets the unit.
    #[must_use]
    pub fn unit<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.unit = value.into_value();
        self
    }

    /// Sets the payment method.
    #[must_use]
    pub fn payment_method<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.payment_method = value.into_value();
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

    /// Sets the receipt.
    #[must_use]
    pub fn receipt<M>(mut self, value: impl IntoValue<Option<CreditReceipt>, M>) -> Self {
        self.receipt = value.into_value();
        self
    }

    /// Sets the currency.
    #[must_use]
    pub fn currency<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.currency = value.into_value();
        self
    }

    /// Registers the on value change handler.
    #[must_use]
    pub fn on_value_change(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on auto top up change handler.
    #[must_use]
    pub fn on_auto_top_up_change(mut self, handler: impl Fn(AutoTopUp) + 'static) -> Self {
        self.on_auto_top_up_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on purchase handler.
    #[must_use]
    pub fn on_purchase(mut self, handler: impl Fn(CreditPurchase) + 'static) -> Self {
        self.on_purchase = Some(Rc::new(handler));
        self
    }

    /// Registers the on done handler.
    #[must_use]
    pub fn on_done(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_done = Some(Rc::new(handler));
        self
    }

    /// Registers the on download receipt handler.
    #[must_use]
    pub fn on_download_receipt(mut self, handler: impl Fn(CreditReceipt) + 'static) -> Self {
        self.on_download_receipt = Some(Rc::new(handler));
        self
    }
}

/// Mounts credit top up.
#[must_use]
pub fn credit_top_up(props: CreditTopUpProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let packs = Computed::new(move || crate::read(&props.packs));
        let value = Computed::new(move || crate::read(&props.value));
        let default_value = props.default_value;
        let custom = Computed::new(move || crate::read(&props.custom));
        let best_value = Computed::new(move || crate::read(&props.best_value));
        let auto_top_up = Computed::new(move || crate::read(&props.auto_top_up));
        let default_auto_top_up = props.default_auto_top_up;
        let thresholds = Computed::new(move || crate::read(&props.thresholds));
        let balance = Computed::new(move || crate::read(&props.balance));
        let unit = Computed::new(move || crate::read(&props.unit));
        let payment_method = Computed::new(move || crate::read(&props.payment_method));
        let status = Computed::new(move || crate::read(&props.status));
        let error = Computed::new(move || crate::read(&props.error));
        let receipt = Computed::new(move || crate::read(&props.receipt));
        let currency = Computed::new(move || crate::read(&props.currency));
        let on_value_change = props.on_value_change;
        let on_auto_top_up_change = props.on_auto_top_up_change;
        let on_purchase = props.on_purchase;
        let on_done = props.on_done;
        let on_download_receipt = props.on_download_receipt;
        let picked = Signal::new(default_value);
        let amount = TextField::new(String::new());
        let auto = Signal::new(default_auto_top_up);
        let current = move || value.get().unwrap_or_else(|| picked.get());
        let settings = move || auto_top_up.get().unwrap_or_else(|| auto.get());
        let set_auto = Rc::new(move |next: AutoTopUp| {
            if auto_top_up.get().is_none() {
                auto.set(next.clone());
            }
            if let Some(callback) = &on_auto_top_up_change {
                callback(next);
            }
        });
        let select = Rc::new(move |id: String| {
            if value.get().is_none() {
                picked.set(id.clone());
            }
            if let Some(callback) = &on_value_change {
                callback(id);
            }
        });

        let purchase = move || {
            let id = current();
            let (pack_id, credits, total) = if id == "custom" {
                let custom = custom.get()?;
                let credits = amount
                    .text()
                    .parse::<u32>()
                    .ok()
                    .filter(|credits| *credits >= custom.min && *credits <= custom.max)?;
                (None, credits, f64::from(credits) * custom.price_per_credit)
            } else {
                let pack = packs.with(|items| {
                    items
                        .iter()
                        .find(|pack| pack.id == id)
                        .or_else(|| items.first().filter(|_| id.is_empty()))
                        .cloned()
                })?;
                (Some(pack.id), pack.credits, pack.price)
            };
            let auto_top_up = settings();
            if credits == 0
                || !total.is_finite()
                || total < 0.0
                || (auto_top_up.enabled && !thresholds.with(|items| items.contains(&auto_top_up.threshold)))
            {
                return None;
            }
            let digits = crate::generative_ui::parts::minor_digits(&currency.get());
            let total = format!("{total:.digits$}").parse::<f64>().ok()?;
            Some(CreditPurchase {
                pack_id,
                credits,
                total,
                auto_top_up,
            })
        };
        let best = move || {
            best_value.get().or_else(|| {
                packs.with(|all| {
                    all.iter()
                        .filter(|item| item.credits > 0 && item.price.is_finite() && item.price >= 0.0)
                        .min_by(|a, b| (a.price / f64::from(a.credits)).total_cmp(&(b.price / f64::from(b.credits))))
                        .map(|item| item.id.clone())
                })
            })
        };
        let pending = crate::evals::scores_parts::OnePress::new(move || status.get());
        let busy = move || status.get() == BillingStatus::Processing || pending.held();
        let complete = move || status.get() == BillingStatus::Success && receipt.get().is_some();
        let can_purchase = on_purchase.is_some();
        let available_packs = move || {
            packs.with(|all| {
                ordered_ids(
                    all.iter()
                        .filter(|pack| pack.id != "custom")
                        .map(|pack| pack.id.clone()),
                )
            })
        };

        card("credit-top-up")
            .max_width(512.0)
            .gap(14.0)
            .child(
                reading(move || {
                    words.message(
                        "Top up · {0} {1} available",
                        &[("0", format!("{}", balance.get())), ("1", unit.get())],
                    )
                })
                .font_weight(600),
            )
            .child(show(complete, move || {
                let download = on_download_receipt.clone().map(|callback| -> Rc<dyn Fn()> {
                    Rc::new(move || {
                        if let Some(receipt) = receipt.get() {
                            callback(receipt);
                        }
                    })
                });
                div()
                    .animation(crate::motion::enter(0.2))
                    .child(status_line(move || {
                        receipt.get().map_or_else(String::new, |receipt| {
                            words.message(
                                "Payment complete · {0} {1}",
                                &[("0", receipt.balance.to_string()), ("1", unit.get())],
                            )
                        })
                    }))
                    .child(reading(move || {
                        receipt.get().map_or_else(String::new, |receipt| {
                            words.message(
                                "Receipt {0} · {1} · {2}",
                                &[
                                    ("0", receipt.receipt_id.to_string()),
                                    ("1", receipt.paid_at),
                                    ("2", payment_method.get()),
                                ],
                            )
                        })
                    }))
                    .child(
                        download
                            .is_some()
                            .then(|| action("credit-top-up-receipt", "Download receipt", download, || true)),
                    )
                    .child(action("credit-top-up-done", "Done", on_done.clone(), || true))
            }))
            .child(show(
                move || !complete(),
                move || {
                    let select = select.clone();
                    let packs_radio = radio_group(
                        move || {
                            let id = current();
                            if id.is_empty() {
                                available_packs().first().cloned()
                            } else {
                                Some(id)
                            }
                        },
                        move |id| {
                            if !busy() {
                                select(id);
                            }
                        },
                    );
                    let toggle = set_auto.clone();
                    let threshold = set_auto.clone();
                    let submit = on_purchase.clone();

                    crate::observability::parts::col(8.0)
                        .child(
                            packs_radio
                                .root(div(), None, false)
                                .aria_label(Some(words.label("Credit packs")))
                                .child(billing_rows(available_packs, move |id| {
                                    let tap = id.clone();
                                    let pack = Computed::new(move || {
                                        packs.with(|all| {
                                            all.iter().find(|row| row.id == id).cloned().unwrap_or_default()
                                        })
                                    });
                                    let selected =
                                        move || purchase().and_then(|p| p.pack_id).as_ref() == Some(&pack.get().id);
                                    radio_item(
                                        packs_radio,
                                        choice_card(selected)
                                            .named("credit-top-up-pack")
                                            .child(radio_dot(selected))
                                            .disabled(busy)
                                            .child(reading(move || {
                                                pack.with(|pack| {
                                                    let label = if pack.label.is_empty() {
                                                        unit.get()
                                                    } else {
                                                        pack.label.clone()
                                                    };
                                                    let title = words.message(
                                                        "{count} {unit} · {price}",
                                                        &[
                                                            ("count", words.number(f64::from(pack.credits), 0)),
                                                            ("unit", label),
                                                            ("price", words.money(pack.price, &currency.get())),
                                                        ],
                                                    );
                                                    if best().as_ref() == Some(&pack.id) {
                                                        words.message("{pack} · Best value", &[("pack", title)])
                                                    } else {
                                                        title
                                                    }
                                                })
                                            }))
                                            .child(reading(move || {
                                                pack.with(|pack| {
                                                    if pack.credits == 0 || !pack.price.is_finite() || pack.price < 0.0
                                                    {
                                                        return String::new();
                                                    }
                                                    let cents = pack.price / f64::from(pack.credits);
                                                    if cents == 0.0 {
                                                        return words
                                                            .message("0 {0} per credit", &[("0", currency.get())]);
                                                    }
                                                    let places = 2.0 - cents.log10().floor();
                                                    let digits = format!("{:.0}", places.clamp(0.0, 12.0))
                                                        .parse::<usize>()
                                                        .unwrap_or_default();
                                                    words.message(
                                                        "{cents} {0} per credit",
                                                        &[
                                                            ("cents", format!("{:.digits$}", cents)),
                                                            ("0", currency.get()),
                                                        ],
                                                    )
                                                })
                                            })),
                                        tap,
                                        busy,
                                    )
                                }))
                                .child(show(
                                    move || custom.get().is_some(),
                                    move || {
                                        div()
                                            .child(radio_item(
                                                packs_radio,
                                                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                                    .disabled(busy)
                                                    .child(reading(|| "Custom amount".to_owned())),
                                                "custom".to_owned(),
                                                busy,
                                            ))
                                            .child(show(
                                                move || current() == "custom",
                                                move || {
                                                    shadcn::input().field(amount).disabled(busy).map(move |view| {
                                                        view.aria_label(Some(words.label("Custom credits")))
                                                    })
                                                },
                                            ))
                                    },
                                )),
                        )
                        .child(
                            shadcn::switch()
                                .checked(move || settings().enabled)
                                .disabled(busy)
                                .class(move |view| view.aria_label(Some(words.label("Auto top up"))))
                                .on_change(move |enabled| {
                                    let mut next = settings();
                                    next.enabled = enabled;
                                    if !thresholds.with(|all| all.contains(&next.threshold)) {
                                        next.threshold =
                                            thresholds.with(|all| all.first().copied()).unwrap_or_default();
                                    }
                                    toggle(next);
                                }),
                        )
                        .child(show(
                            move || settings().enabled,
                            move || {
                                let threshold = threshold.clone();
                                each(
                                    move || {
                                        thresholds
                                            .get()
                                            .into_iter()
                                            .collect::<std::collections::BTreeSet<_>>()
                                            .into_iter()
                                            .collect()
                                    },
                                    |value: &u32| *value,
                                    move |row| {
                                        let value = row.key();
                                        let set = threshold.clone();
                                        shadcn::button(
                                            move || {
                                                if settings().threshold == value {
                                                    shadcn::ButtonVariant::Default
                                                } else {
                                                    shadcn::ButtonVariant::Outline
                                                }
                                            },
                                            shadcn::ButtonSize::Sm,
                                        )
                                        .disabled(busy)
                                        .on_click(move |_| {
                                            set(AutoTopUp {
                                                enabled: true,
                                                threshold: value,
                                            })
                                        })
                                        .child(reading(move || {
                                            words.message(
                                                "Below {value} {0}",
                                                &[("value", value.to_string()), ("0", unit.get())],
                                            )
                                        }))
                                    },
                                )
                            },
                        ))
                        .child(reading(move || payment_method.get()))
                        .child(show(
                            move || status.get() == BillingStatus::Failed,
                            move || billing_error(move || error.get()),
                        ))
                        .child(
                            shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Sm)
                                .named("credit-top-up-buy")
                                .width(pct(100.0))
                                .height(36.0)
                                .disabled(move || busy() || !can_purchase || purchase().is_none())
                                .on_click(move |_| {
                                    if let (Some(order), Some(callback)) = (purchase(), &submit)
                                        && !busy()
                                        && pending.take()
                                    {
                                        callback(order);
                                    }
                                })
                                .child(status_line(move || {
                                    if busy() {
                                        "Processing purchase…".to_owned()
                                    } else if let Some(order) = purchase() {
                                        words
                                            .message("Buy for {0}", &[("0", words.money(order.total, &currency.get()))])
                                    } else {
                                        "Choose an amount".to_owned()
                                    }
                                })),
                        )
                },
            ))
    })
    .into_element()
}
