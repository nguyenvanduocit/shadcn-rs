//! Order summary: hold to pay, the confirm step with the items folded, and every state.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::gallery::content::picture;
use crate::gallery::{example, page_frame};
use crate::generative_ui::{
    ConfirmMode, OrderItem, OrderLayout, OrderStatus, OrderSummaryProps, PaymentMethod, ShippingAddress, order_summary,
};

/// A brogue and socks from Lisbon, paid by Visa.
#[must_use]
pub fn checkout() -> OrderSummaryProps {
    OrderSummaryProps::new(vec![
        OrderItem::new("brogue", "Harlow suede brogue, Goodyear welted", 1, 112.0)
            .detail(Some("EU 42, Moss".to_owned()))
            .image(picture(80, 80, [92, 160, 140], [40, 72, 64])),
        OrderItem::new("socks", "Merino dress socks, 3 pack", 2, 24.0).detail(Some("Size M".to_owned())),
    ])
    .merchant(Some("Fieldhouse Running".to_owned()))
    .currency("EUR".to_owned())
    .shipping(Some(0.0))
    .shipping_label(Some("Arrives Thu, Oct 29".to_owned()))
    .tax(Some(36.8))
    .payment(Some(PaymentMethod {
        brand: "Visa".to_owned(),
        last4: "4242".to_owned(),
        expiry: Some("08/28".to_owned()),
    }))
    .shipping_address(Some(ShippingAddress {
        name: "Rosa Delgado".to_owned(),
        lines: vec![
            "Rua da Rosa 112, 2\u{ba} Esq".to_owned(),
            "1200-389 Lisboa, Portugal".to_owned(),
        ],
    }))
    .on_change_payment(|| {})
    .on_change_address(|| {})
    .on_cancel(|| {})
    .on_confirm(|reply| reply.done(Some("FR-20931".to_owned())))
}

fn column() -> gui::Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Order summary",
        "The last step of checkout: every line and charge in tabular figures, then a purchase that cannot happen by accident.",
        [
            example("Hold to pay", order_summary(checkout())),
            example(
                "Confirm step, compact",
                order_summary(
                    checkout()
                        .confirm_mode(ConfirmMode::Step)
                        .layout(OrderLayout::Compact)
                        .on_confirm(|reply| reply.failed("Your bank declined the payment. Nothing was charged. Use another card.")),
                ),
            ),
            example(
                "States",
                column()
                    .child(order_summary(OrderSummaryProps::default().loading(true)))
                    .child(order_summary(checkout().streaming(true)))
                    .child(order_summary(checkout().status(Some(OrderStatus::Processing))))
                    .child(order_summary(
                        checkout()
                            .status(Some(OrderStatus::Success))
                            .order_number(Some("FR-20931".to_owned()))
                            .receipt_note(Some("A receipt is on its way to rosa@example.com.".to_owned())),
                    ))
                    .child(order_summary(checkout().status(Some(OrderStatus::Failed))))
                    .child(order_summary(OrderSummaryProps::default())),
            ),
        ],
    )
    .into_element()
}

/// The summary at rest.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
