//! Checkout choices, checked minor-unit totals, and an in-place receipt.
use super::b31_parts::{list, money_minor, radios};
use super::widget_skeletons::{action, card, column, heading, line, row, status};
use crate::evals::scores_parts::OnePress;
use gui::prelude::*;
use gui::{Computed, Element, ImageSource, Signal};

/// One purchasable basket line, priced in the currency's minor units.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckoutLine {
    /// Basket line ID.
    pub id: String,
    /// Product title.
    pub title: String,
    /// Optional product detail.
    pub detail: String,
    /// Unit price in minor units.
    pub price: u64,
    /// Quantity bought.
    pub quantity: u32,
    /// Product thumbnail.
    pub image: Option<ImageSource>,
}
/// Delivery destination.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckoutAddress {
    /// Who the parcel is for.
    pub name: String,
    /// Address lines.
    pub lines: Vec<String>,
}
/// A delivery quote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckoutShipping {
    /// Quoted option ID.
    pub id: String,
    /// Delivery method.
    pub label: String,
    /// Estimated arrival.
    pub eta: String,
    /// Price in minor units.
    pub price: u64,
}
/// A previously stored method. Labels must be safe to display.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckoutPayment {
    /// Stored method ID.
    pub id: String,
    /// Masked display label.
    pub label: String,
    /// Optional description.
    pub detail: String,
    /// Generic payment method category.
    pub kind: String,
}
/// The quote the user authorized.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckoutOrder {
    /// Delivery option.
    pub shipping_id: String,
    /// Payment method.
    pub payment_id: String,
    /// Goods before tax.
    pub subtotal: u64,
    /// Delivery before tax.
    pub shipping: u64,
    /// Rounded tax.
    pub tax: u64,
    /// Total in currency minor units.
    pub total: u64,
    /// ISO currency code.
    pub currency: String,
}
/// State of an order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckoutStatus {
    /// The user can choose and pay.
    #[default]
    Ready,
    /// Order details are loading.
    Loading,
    /// The host is processing payment.
    Processing,
    /// The last payment attempt failed.
    Declined,
    /// Payment settled.
    Done,
    /// The basket is empty.
    Empty,
}
/// Basket, address and host-controlled payment status.
#[derive(Clone)]
#[non_exhaustive]
pub struct InstantCheckoutProps {
    /// Merchant.
    pub merchant: String,
    /// Lines.
    pub lines: gui::value::Value<Vec<CheckoutLine>>,
    /// Address.
    pub address: gui::value::Value<CheckoutAddress>,
    /// On change address.
    pub on_change_address: Option<gui::Callback<()>>,
    /// Shipping options.
    pub shipping_options: gui::value::Value<Vec<CheckoutShipping>>,
    /// Payments.
    pub payments: gui::value::Value<Vec<CheckoutPayment>>,
    /// Shipping.
    pub shipping: gui::Bind<String>,
    /// Payment.
    pub payment: gui::Bind<String>,
    /// Tax basis points.
    pub tax_basis_points: gui::value::Value<u32>,
    /// Tax label.
    pub tax_label: String,
    /// Status.
    pub status: gui::value::Value<CheckoutStatus>,
    /// Decline reason.
    pub decline_reason: gui::value::Value<String>,
    /// On confirm.
    pub on_confirm: Option<gui::Callback<CheckoutOrder>>,
    /// Order number.
    pub order_number: gui::value::Value<String>,
    /// Done note.
    pub done_note: gui::value::Value<String>,
    /// Visible lines.
    pub visible_lines: usize,
    /// Currency.
    pub currency: String,
    /// Locale.
    pub locale: String,
}
impl Default for InstantCheckoutProps {
    fn default() -> Self {
        Self {
            merchant: "Checkout".to_owned(),
            lines: gui::value::Value::Fixed(Vec::new()),
            address: gui::value::Value::Fixed(CheckoutAddress::default()),
            on_change_address: None,
            shipping_options: gui::value::Value::Fixed(Vec::new()),
            payments: gui::value::Value::Fixed(Vec::new()),
            shipping: Default::default(),
            payment: Default::default(),
            tax_basis_points: gui::value::Value::Fixed(0),
            tax_label: "VAT".to_owned(),
            status: gui::value::Value::Fixed(CheckoutStatus::Ready),
            decline_reason: gui::value::Value::Fixed(String::new()),
            on_confirm: None,
            order_number: gui::value::Value::Fixed(String::new()),
            done_note: gui::value::Value::Fixed(String::new()),
            visible_lines: 3,
            currency: "EUR".to_owned(),
            locale: "en-GB".to_owned(),
        }
    }
}
impl InstantCheckoutProps {
    setters!(merchant: String, tax_label: String, visible_lines: usize, currency: String, locale: String);
    /// Set the lines.
    pub fn lines<M>(mut self, v: impl gui::value::IntoValue<Vec<CheckoutLine>, M>) -> Self {
        self.lines = v.into_value();
        self
    }
    /// Set the address.
    pub fn address<M>(mut self, v: impl gui::value::IntoValue<CheckoutAddress, M>) -> Self {
        self.address = v.into_value();
        self
    }
    /// Set the on change address callback.
    pub fn on_change_address(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_change_address = Some(gui::Callback::new(f));
        self
    }
    /// Set the shipping options.
    pub fn shipping_options<M>(mut self, v: impl gui::value::IntoValue<Vec<CheckoutShipping>, M>) -> Self {
        self.shipping_options = v.into_value();
        self
    }
    /// Set the payments.
    pub fn payments<M>(mut self, v: impl gui::value::IntoValue<Vec<CheckoutPayment>, M>) -> Self {
        self.payments = v.into_value();
        self
    }
    /// Set the controlled or default shipping.
    pub fn shipping(mut self, v: impl Into<gui::Bind<String>>) -> Self {
        self.shipping = v.into();
        self
    }
    /// Set the controlled or default payment.
    pub fn payment(mut self, v: impl Into<gui::Bind<String>>) -> Self {
        self.payment = v.into();
        self
    }
    /// Set the tax basis points.
    pub fn tax_basis_points<M>(mut self, v: impl gui::value::IntoValue<u32, M>) -> Self {
        self.tax_basis_points = v.into_value();
        self
    }
    /// Set the status.
    pub fn status<M>(mut self, v: impl gui::value::IntoValue<CheckoutStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }
    /// Set the decline reason.
    pub fn decline_reason<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.decline_reason = v.into_value();
        self
    }
    /// Set the on confirm callback.
    pub fn on_confirm(mut self, f: impl Fn(CheckoutOrder) + 'static) -> Self {
        self.on_confirm = Some(gui::Callback::new(f));
        self
    }
    /// Set the order number.
    pub fn order_number<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.order_number = v.into_value();
        self
    }
    /// Set the done note.
    pub fn done_note<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.done_note = v.into_value();
        self
    }
}

/// Calculate the total in exact minor units. An unrepresentable order cannot be confirmed.
#[must_use]
pub fn quote_checkout(
    lines: &[CheckoutLine],
    shipping: &CheckoutShipping,
    payment_id: &str,
    tax_basis_points: u32,
    currency: &str,
) -> Option<CheckoutOrder> {
    if lines.is_empty()
        || lines.iter().any(|line| line.quantity == 0)
        || shipping.id.is_empty()
        || payment_id.is_empty()
    {
        return None;
    }
    let subtotal = lines.iter().try_fold(0_u64, |total, line| {
        total.checked_add(line.price.checked_mul(u64::from(line.quantity))?)
    })?;
    let base = subtotal.checked_add(shipping.price)?;
    let scaled = u128::from(base)
        .checked_mul(u128::from(tax_basis_points))?
        .checked_add(5000)?;
    let tax = u64::try_from(scaled / 10000).ok()?;
    Some(CheckoutOrder {
        shipping_id: shipping.id.clone(),
        payment_id: payment_id.to_owned(),
        subtotal,
        shipping: shipping.price,
        tax,
        total: base.checked_add(tax)?,
        currency: currency.to_owned(),
    })
}

/// Build a checkout that sends a quote and selection IDs to the host.
pub fn instant_checkout(props: InstantCheckoutProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let lines = Computed::new(move || crate::read(&p.lines));
        let shipping = gui::use_model(p.shipping);
        let payment = gui::use_model(p.payment);
        let options = Computed::new(move || crate::read(&p.shipping_options));
        let payments = Computed::new(move || crate::read(&p.payments));
        let stage = Computed::new(move || crate::read(&p.status));
        let address = Computed::new(move || crate::read(&p.address));
        let failed = Signal::new(None::<String>);
        let confirm = OnePress::new(move || stage.get());
        let selected_shipping = move || {
            options.with(|options| {
                let id = shipping.get().unwrap_or_default();
                if id.is_empty() && !shipping.is_controlled() {
                    options.first().map(|s| s.id.clone())
                } else {
                    options.iter().find(|s| s.id == id).map(|s| s.id.clone())
                }
            })
        };
        let selected_payment = move || {
            payments.with(|payments| {
                let id = payment.get().unwrap_or_default();
                if id.is_empty() && !payment.is_controlled() {
                    payments.first().map(|s| s.id.clone())
                } else {
                    payments.iter().find(|s| s.id == id).map(|s| s.id.clone())
                }
            })
        };
        let frozen = move || {
            confirm.held()
                || matches!(
                    stage.get(),
                    CheckoutStatus::Processing | CheckoutStatus::Done | CheckoutStatus::Empty | CheckoutStatus::Loading
                )
        };
        let currency = std::rc::Rc::<str>::from(p.currency);
        let locale = std::rc::Rc::<str>::from(p.locale);
        let quote_currency = currency.clone();
        let quote = Computed::new(move || {
            let shipping = selected_shipping()?;
            let payment = selected_payment()?;
            let option = options.with(|options| options.iter().find(|option| option.id == shipping).cloned())?;
            lines.with(|lines| {
                quote_checkout(
                    lines,
                    &option,
                    &payment,
                    crate::read(&p.tax_basis_points),
                    &quote_currency,
                )
            })
        });
        let display_amount = move |minor| money_minor(minor, &currency, &locale);
        let expanded = Signal::new(false);
        let visible = p.visible_lines;
        let shown = Computed::new(move || {
            lines.with(|lines| {
                lines
                    .iter()
                    .take(if expanded.get() { usize::MAX } else { visible })
                    .cloned()
                    .collect()
            })
        });
        let row_money = display_amount.clone();
        let basket = list(
            shown,
            |line| line.id.clone(),
            54.0,
            270.0,
            move |item| {
                let format = row_money.clone();
                row()
                    .child(gui::component::dynamic_view(
                        move || {
                            item.with(|item| {
                                item.as_ref()
                                    .and_then(|item| item.image.clone())
                                    .map(|image| image.size())
                            })
                        },
                        move |_| {
                            let image = item.with(|item| item.as_ref().and_then(|item| item.image.clone()));
                            gui::div().children(image.map(|image| gui::image(image).width(46.0).height(46.0)))
                        },
                    ))
                    .child(
                        column()
                            .child(line(move || {
                                item.with(|item| {
                                    item.as_ref()
                                        .map_or_else(String::new, |item| format!("{} × {}", item.quantity, item.title))
                                })
                            }))
                            .child(line(move || {
                                item.with(|item| {
                                    item.as_ref().map_or_else(String::new, |item| {
                                        format!("{} · {}", item.detail, format(item.price))
                                    })
                                })
                            })),
                    )
            },
        );
        let delivery_money = display_amount.clone();
        let delivery = radios(
            "checkout-shipping",
            "Delivery",
            move || {
                options.with(|options| {
                    options
                        .iter()
                        .map(|s| {
                            (
                                s.id.clone(),
                                format!(
                                    "{} · {} · {}",
                                    s.label,
                                    s.eta,
                                    if s.price == 0 {
                                        "Free".to_owned()
                                    } else {
                                        delivery_money(s.price)
                                    }
                                ),
                                false,
                            )
                        })
                        .collect()
                })
            },
            selected_shipping,
            frozen,
            move |id| shipping.set(id),
        );
        let payment_view = radios(
            "checkout-payment",
            "Payment",
            move || {
                payments.with(|payments| {
                    payments
                        .iter()
                        .map(|p| {
                            (
                                p.id.clone(),
                                format!("{} · {}", p.label, p.detail),
                                stage.get() == CheckoutStatus::Declined && failed.with(|id| id.as_ref() == Some(&p.id)),
                            )
                        })
                        .collect()
                })
            },
            selected_payment,
            frozen,
            move |id| payment.set(id),
        );
        let _decline = gui::watch(
            move || stage.get(),
            move |stage, _| {
                if *stage == CheckoutStatus::Declined && failed.get_untracked().is_none() {
                    failed.set(selected_payment());
                }
            },
        );
        let order = Signal::new(None::<CheckoutOrder>);
        let on_confirm = p.on_confirm;
        let has_confirm = on_confirm.is_some();
        let total = display_amount.clone();
        let pay = action(
            "checkout-pay",
            move || {
                if stage.get() == CheckoutStatus::Processing || confirm.held() {
                    "Processing…".to_owned()
                } else {
                    quote.with(|quote| {
                        quote
                            .as_ref()
                            .map_or_else(|| "Pay".to_owned(), |quote| format!("Pay {}", total(quote.total)))
                    })
                }
            },
            move || {
                if !frozen()
                    && let Some(callback) = &on_confirm
                    && let Some(quote) = quote.get_untracked()
                    && confirm.take()
                {
                    failed.set(Some(quote.payment_id.clone()));
                    order.set(Some(quote.clone()));
                    callback.call(quote);
                }
            },
        )
        .disabled(move || frozen() || !has_confirm || quote.with(Option::is_none))
        .aria_busy(move || confirm.held() || stage.get() == CheckoutStatus::Processing);
        let mut form = column()
            .display(move || {
                if matches!(
                    stage.get(),
                    CheckoutStatus::Ready | CheckoutStatus::Declined | CheckoutStatus::Processing
                ) && lines.with(|lines| !lines.is_empty())
                {
                    Display::Flex
                } else {
                    Display::None
                }
            })
            .child(basket)
            .child(gui::component::show(
                move || lines.with(|lines| lines.len() > visible),
                move || {
                    action(
                        "checkout-fold",
                        move || {
                            if expanded.get() {
                                "Show fewer items"
                            } else {
                                "Show all items"
                            }
                            .to_owned()
                        },
                        move || expanded.set(!expanded.get_untracked()),
                    )
                },
            ))
            .child(line(move || {
                address.with(|address| format!("Ship to {} · {}", address.name, address.lines.join(", ")))
            }));
        if let Some(change) = p.on_change_address {
            form = form.child(
                action(
                    "checkout-change-address",
                    || "Change address".to_owned(),
                    move || {
                        if !frozen() {
                            change.call(());
                        }
                    },
                )
                .disabled(frozen),
            );
        }
        let totals = display_amount.clone();
        let tax_label = p.tax_label;
        form = form
            .child(delivery)
            .child(payment_view)
            .child(line(move || {
                quote.with(|quote| {
                    quote.as_ref().map_or_else(
                        || "Select valid delivery and payment options".to_owned(),
                        |q| {
                            format!(
                                "Subtotal {} · Delivery {} · {tax_label} {} · Total {}",
                                totals(q.subtotal),
                                totals(q.shipping),
                                totals(q.tax),
                                totals(q.total)
                            )
                        },
                    )
                })
            }))
            .child(pay);
        let receipt = gui::component::show(
            move || stage.get() == CheckoutStatus::Done,
            move || {
                let amount = display_amount.clone();
                let number = p.order_number.clone();
                let note = p.done_note.clone();
                column()
                    .role(gui::Role::Status)
                    .aria_live(gui::Live::Polite)
                    .child(heading(move || format!("Paid · {}", crate::read(&number))))
                    .child(line(move || {
                        order.with(|order| order.as_ref().map_or_else(String::new, |order| amount(order.total)))
                    }))
                    .child(line(move || crate::read(&note)))
            },
        );
        let decline = Computed::new(move || crate::read(&p.decline_reason));
        card("instant-checkout")
            .aria_busy(move || matches!(stage.get(), CheckoutStatus::Loading | CheckoutStatus::Processing))
            .child(heading(move || p.merchant.clone()))
            .child(form)
            .child(receipt)
            .child(status("checkout-status", move || match stage.get() {
                CheckoutStatus::Declined => Some(decline.get()),
                CheckoutStatus::Loading => Some("Loading checkout…".to_owned()),
                CheckoutStatus::Empty => Some("The basket is empty".to_owned()),
                CheckoutStatus::Ready if lines.with(Vec::is_empty) => Some("The basket is empty".to_owned()),
                _ => None,
            }))
    })
    .into_element()
}
