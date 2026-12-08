//! Credit balance.

use super::capability_card::{
    BillingLabels, BillingLocale, action, billing_rows, card, ordered_ids, provide_billing_text, reading, status_line,
};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Role, Signal, div};
use std::rc::Rc;
/// Display size of the credit balance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CreditBalanceSize {
    /// Use the medium display.
    #[default]
    Md,
    /// Use the small display.
    Sm,
}
/// An entry in the recent credit spending history.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreditSpend {
    /// Spending entry identifier.
    pub id: String,
    /// Name of the action that used credits.
    pub action: String,
    /// Number of credits spent.
    pub credits: f64,
    /// Display text for when the credits were spent.
    pub at: String,
    /// Additional information about the spending entry.
    pub detail: String,
}
/// Details of the next credit renewal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreditRenewal {
    /// Number of credits added at renewal.
    pub amount: f64,
    /// Display text for when the renewal occurs.
    pub at: String,
}

/// Inputs and application actions for credit balance.
#[non_exhaustive]
#[derive(Clone)]
pub struct CreditBalanceProps {
    labels: BillingLabels,
    locale: BillingLocale,
    balance: Value<f64>,
    unit: Value<String>,
    low_at: Value<f64>,
    spend: Value<Vec<CreditSpend>>,
    period_label: Value<String>,
    forecast: Option<Element>,
    renewal: Value<Option<CreditRenewal>>,
    top_up_label: Value<String>,
    loading: Value<bool>,
    error: Value<Option<String>>,
    size: Value<CreditBalanceSize>,
    show_delta: Value<bool>,
    open: Value<Option<bool>>,
    default_open: bool,
    on_top_up: Option<Rc<dyn Fn()>>,
    on_view_usage: Option<Rc<dyn Fn()>>,
    on_retry: Option<Rc<dyn Fn()>>,
    on_open_change: Option<Rc<dyn Fn(bool)>>,
}

impl Default for CreditBalanceProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            balance: Value::Fixed(0.0),
            unit: Value::Fixed("credits".to_owned()),
            low_at: Value::Fixed(100.0),
            spend: Value::Fixed(Vec::new()),
            period_label: Value::Fixed("Last 7 days".to_owned()),
            forecast: None,
            renewal: Value::Fixed(None),
            top_up_label: Value::Fixed("Top up".to_owned()),
            loading: Value::Fixed(false),
            error: Value::Fixed(None),
            size: Value::Fixed(CreditBalanceSize::Md),
            show_delta: Value::Fixed(true),
            open: Value::Fixed(None),
            default_open: false,
            on_top_up: None,
            on_view_usage: None,
            on_retry: None,
            on_open_change: None,
        }
    }
}

impl CreditBalanceProps {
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

    /// Sets the low at.
    #[must_use]
    pub fn low_at<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.low_at = value.into_value();
        self
    }

    /// Sets the spend.
    #[must_use]
    pub fn spend<M>(mut self, value: impl IntoValue<Vec<CreditSpend>, M>) -> Self {
        self.spend = value.into_value();
        self
    }

    /// Sets the period label.
    #[must_use]
    pub fn period_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.period_label = value.into_value();
        self
    }

    /// Sets the forecast.
    #[must_use]
    pub fn forecast(mut self, value: Option<Element>) -> Self {
        self.forecast = value;
        self
    }

    /// Sets the renewal.
    #[must_use]
    pub fn renewal<M>(mut self, value: impl IntoValue<Option<CreditRenewal>, M>) -> Self {
        self.renewal = value.into_value();
        self
    }

    /// Sets the top up label.
    #[must_use]
    pub fn top_up_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.top_up_label = value.into_value();
        self
    }

    /// Sets the loading.
    #[must_use]
    pub fn loading<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.loading = value.into_value();
        self
    }

    /// Sets the error.
    #[must_use]
    pub fn error<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.error = value.into_value();
        self
    }

    /// Sets the size.
    #[must_use]
    pub fn size<M>(mut self, value: impl IntoValue<CreditBalanceSize, M>) -> Self {
        self.size = value.into_value();
        self
    }

    /// Sets the show delta.
    #[must_use]
    pub fn show_delta<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.show_delta = value.into_value();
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

    /// Registers the on top up handler.
    #[must_use]
    pub fn on_top_up(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_top_up = Some(Rc::new(handler));
        self
    }

    /// Registers the on view usage handler.
    #[must_use]
    pub fn on_view_usage(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_view_usage = Some(Rc::new(handler));
        self
    }

    /// Registers the on retry handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }

    /// Registers the on open change handler.
    #[must_use]
    pub fn on_open_change(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

/// Mounts credit balance.
#[must_use]
pub fn credit_balance(props: CreditBalanceProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let balance = Computed::new(move || crate::read(&props.balance));
        let unit = Computed::new(move || crate::read(&props.unit));
        let low_at = Computed::new(move || crate::read(&props.low_at));
        let spend = Computed::new(move || crate::read(&props.spend));
        let period_label = Computed::new(move || crate::read(&props.period_label));
        let forecast = props.forecast;
        let renewal = Computed::new(move || crate::read(&props.renewal));
        let top_up_label = Computed::new(move || crate::read(&props.top_up_label));
        let loading = Computed::new(move || crate::read(&props.loading));
        let error = Computed::new(move || crate::read(&props.error));
        let size = Computed::new(move || crate::read(&props.size));
        let show_delta = Computed::new(move || crate::read(&props.show_delta));
        let open = Computed::new(move || crate::read(&props.open));
        let default_open = props.default_open;
        let on_top_up = props.on_top_up;
        let on_view_usage = props.on_view_usage;
        let on_retry = props.on_retry;
        let on_open_change = props.on_open_change;
        let local = Signal::new(default_open);
        let delta = Signal::new(0.0);
        let hide_delta = Signal::new(None::<gui::clock::TimerId>);
        let _delta = gui::watch(
            move || balance.get(),
            move |next, previous| {
                if let Some(timer) = hide_delta.get_untracked() {
                    gui::clock::cancel(timer);
                }
                let change = if next.is_finite() && previous.is_finite() {
                    *next - *previous
                } else {
                    0.0
                };
                delta.set(change);
                hide_delta.set((change != 0.0).then(|| {
                    gui::clock::after(std::time::Duration::from_millis(1260), move || {
                        delta.set(0.0);
                        hide_delta.set(None);
                    })
                }));
            },
        );
        let visible = move || open.get().unwrap_or_else(|| local.get());
        let panel_open = Signal::new(gui::untrack(visible));
        let _sync_open = gui::watch(visible, move |next, _| panel_open.set(*next));
        let change = Rc::new(move |next| {
            if open.get().is_none() {
                local.set(next);
            }
            if let Some(handler) = &on_open_change {
                handler(next);
            }
            panel_open.set(visible());
        });
        let theme = crate::theme::use_chatcn();
        let amount = move || {
            let amount = balance.get();
            if amount.is_finite() {
                words.decimal(amount)
            } else {
                "—".to_owned()
            }
        };
        let flag = move || {
            if !balance.get().is_finite() {
                "Unavailable"
            } else if balance.get() <= 0.0 {
                "Empty"
            } else if balance.get() <= low_at.get() {
                "Low"
            } else {
                ""
            }
        };
        let trigger = div()
            .named("credit-balance-trigger")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(5.0)
            .position(Position::Relative)
            .padding_x(8.0)
            .radius(999.0)
            .border(1.0)
            .border_color(move || theme.get().border)
            .aria_label(move || {
                Some(words.message(
                    "{0} {1} {2}. Show credit details",
                    &[("0", amount()), ("1", unit.get()), ("2", flag().to_string())],
                ))
            })
            .height(move || {
                if size.get() == CreditBalanceSize::Sm {
                    28.0
                } else {
                    32.0
                }
            })
            .child(crate::commerce::parts::rolling("credit-balance-amount", amount))
            .child(reading(move || unit.get()).aria_hidden(true))
            .child(
                reading(move || flag().to_owned())
                    .aria_hidden(true)
                    .text_color(move || {
                        if balance.get() <= 0.0 {
                            theme.get().status.red.fg
                        } else if balance.get() <= low_at.get() {
                            theme.get().status.amber.fg
                        } else {
                            theme.get().fg
                        }
                    }),
            )
            .child(show(
                move || show_delta.get() && !crate::motion::reduced() && delta.get() != 0.0,
                move || {
                    reading(move || format!("{:+} {}", delta.get(), unit.get()))
                        .named("credit-balance-delta")
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .bottom(25.0)
                        .right(0.0)
                        .animation(crate::motion::fade_in(0.14))
                        .exit_animation(crate::motion::exit(0.14))
                },
            ));
        shadcn::popover(trigger, move |panel| {
            panel.child(
                card("credit-balance-details")
                    .child(reading(move || period_label.get()).font_weight(600))
                    .child(forecast)
                    .child(show(
                        move || loading.get(),
                        || status_line(|| "Loading usage…".to_owned()),
                    ))
                    .child(show(
                        move || error.get().is_some(),
                        move || {
                            div()
                                .child(
                                    reading(move || {
                                        let total = spend.with(|rows| {
                                            rows.iter()
                                                .filter(|row| row.credits.is_finite())
                                                .map(|row| row.credits)
                                                .sum::<f64>()
                                        });
                                        words.message(
                                            "{total} {0} spent",
                                            &[("total", words.decimal(total)), ("0", unit.get())],
                                        )
                                    })
                                    .font_weight(600),
                                )
                                .child(reading(move || error.get().unwrap_or_default()).role(Role::Alert))
                                .child(action("credit-balance-retry", "Try again", on_retry.clone(), || true))
                        },
                    ))
                    .child(show(
                        move || !loading.get() && error.get().is_none(),
                        move || {
                            div()
                                .child(billing_rows(
                                    move || ordered_ids(spend.get().into_iter().map(|item| item.id)),
                                    move |id| {
                                        reading(move || {
                                            spend.with(|all| {
                                                all.iter().find(|item| item.id == id).map_or_else(String::new, |item| {
                                                    words.message(
                                                        "{0} · {1} {2} · {3} {4}",
                                                        &[
                                                            ("0", item.action.to_string()),
                                                            ("1", words.decimal(item.credits)),
                                                            ("2", unit.get()),
                                                            ("3", item.at.to_string()),
                                                            ("4", item.detail.to_string()),
                                                        ],
                                                    )
                                                })
                                            })
                                        })
                                    },
                                ))
                                .child(reading(move || {
                                    renewal.with(|renewal| {
                                        renewal.as_ref().map_or_else(String::new, |item| {
                                            words.message(
                                                "Renews with {0} {1} on {2}",
                                                &[
                                                    ("0", words.decimal(item.amount)),
                                                    ("1", unit.get()),
                                                    ("2", item.at.to_string()),
                                                ],
                                            )
                                        })
                                    })
                                }))
                        },
                    ))
                    .child(
                        on_view_usage
                            .is_some()
                            .then(|| action("credit-balance-usage", "View usage", on_view_usage, || true)),
                    )
                    .child(on_top_up.is_some().then(|| {
                        shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Sm)
                            .named("credit-balance-top-up")
                            .on_click(move |_| {
                                if let Some(callback) = &on_top_up {
                                    callback();
                                }
                            })
                            .child(reading(move || top_up_label.get()))
                    })),
            )
        })
        .open(gui::Model::bind(panel_open).on_change(move |next| change(next)))
    })
    .into_element()
}
