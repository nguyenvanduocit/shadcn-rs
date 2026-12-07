//! Order receipt: two items with a welcome code, totals on leaders and the return window running; the states.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{OrderReceiptProps, ReceiptLine, ReceiptStatus, ReturnWindow, order_receipt};
use crate::gallery::content::picture;
use crate::gallery::{click_named, example, page_frame};

/// The order.
#[must_use]
pub fn order() -> OrderReceiptProps {
    OrderReceiptProps::new(
        "Northfold Supply",
        vec![
            ReceiptLine::new("tarn", "Tarn 22 L daypack", 138.0)
                .detail(Some("Navy".to_owned()))
                .image(picture(36, 36, [200, 210, 220], [30, 36, 52])),
            ReceiptLine::new("flask", "Steel flask 750 ml", 24.0).quantity(2),
        ],
    )
    .order_id(Some("NF-20481".to_owned()))
    .placed_at(Some("4 Nov".to_owned()))
    .shipping(Some(0.0))
    .discount(Some(18.6))
    .discount_label(Some("Welcome code".to_owned()))
    .tax(Some(24.36))
    .paid_with(Some("Card ending 4417".to_owned()))
    .return_window(Some(ReturnWindow::new(30, 27, "3 Dec")))
    .email(Some("help@northfold.example".to_owned()))
    .on_start_return(|| {})
    .on_open_url(|_| {})
}

/// The page.
#[must_use]
pub fn render() -> Element {
    let many: Vec<ReceiptLine> = (1..=6)
        .map(|i| ReceiptLine::new(format!("l{i}"), format!("Item {i}"), 12.0 * f64::from(i)).refunded(i == 2))
        .collect();
    page_frame(
        "Order receipt",
        "The receipt after a purchase: lines, totals on leaders, refunds, payment and a return window that drains.",
        [
            example("Order receipt", order_receipt(order())),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(order_receipt(
                        order()
                            .lines(many)
                            .status(ReceiptStatus::PartiallyRefunded)
                            .refunded_amount(Some(24.0))
                            .return_window(Some(ReturnWindow::new(30, 4, "9 Nov"))),
                    ))
                    .child(order_receipt(
                        order()
                            .status(ReceiptStatus::Refunded)
                            .refunded_amount(Some(167.76))
                            .return_window(Some(ReturnWindow::new(30, 0, "3 Dec"))),
                    ))
                    .child(order_receipt(OrderReceiptProps::default().loading(true)))
                    .child(order_receipt(
                        OrderReceiptProps::default()
                            .error(Some("The order service is down.".to_owned()))
                            .on_retry(|| {}),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Opens the folded lines.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "order-receipt-fold")?;
    s.frame("unfolded")?;
    Ok(())
}
