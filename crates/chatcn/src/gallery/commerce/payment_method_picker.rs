//! Payment method picker page: saved methods, a card expiring soon, an expired card, the card form, Pay.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{MethodKind, PaymentMethod, PaymentMethodPickerProps, payment_method_picker};
use crate::gallery::{click_named, example, page_frame};

/// The wallet, judged on 19 Nov 2026.
#[must_use]
pub fn wallet() -> Vec<PaymentMethod> {
    vec![
        PaymentMethod::new("visa", MethodKind::Card, "Visa")
            .last4(Some("4242".to_owned()))
            .expiry(Some("08/29".to_owned())),
        PaymentMethod::new("amex", MethodKind::Card, "Amex")
            .last4(Some("0005".to_owned()))
            .expiry(Some("12/26".to_owned())),
        PaymentMethod::new("old", MethodKind::Card, "Mastercard")
            .last4(Some("4444".to_owned()))
            .expiry(Some("09/26".to_owned())),
        PaymentMethod::new("apple", MethodKind::Wallet, "Apple Pay"),
        PaymentMethod::new("bank", MethodKind::Bank, "Everyday account")
            .last4(Some("8812".to_owned()))
            .unavailable(Some("Bank transfers take 2 days; this order ships today.".to_owned())),
    ]
}

fn props() -> PaymentMethodPickerProps {
    PaymentMethodPickerProps::new(wallet(), 164.5).today(Some("2026-11-19".to_owned()))
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Payment method picker",
        "Saved methods drawn as small cards, expiry in words, a card-shaped form, and Pay naming the amount.",
        [
            example(
                "Payment method picker",
                payment_method_picker(props().on_pay(|_, reply| reply.done(None)).on_add_card(|card, answer| {
                    let last4: String = card
                        .number
                        .chars()
                        .rev()
                        .take(4)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect();
                    answer.done(Some(
                        PaymentMethod::new(format!("new-{last4}"), MethodKind::Card, "Card")
                            .last4(Some(last4))
                            .expiry(Some(card.expiry)),
                    ));
                })),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(payment_method_picker(
                        props().on_pay(|_, reply| reply.failed("Your bank declined the payment.")),
                    ))
                    .child(payment_method_picker(
                        PaymentMethodPickerProps::new(Vec::new(), 164.5).on_add_card(|_, _| {}),
                    ))
                    .child(payment_method_picker(PaymentMethodPickerProps::default().loading(true)))
                    .child(payment_method_picker(props().disabled(true))),
            ),
        ],
    )
    .into_element()
}

/// Pay with the default method.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "payment-method-picker-pay")?;
    s.frame("paid")?;
    Ok(())
}
