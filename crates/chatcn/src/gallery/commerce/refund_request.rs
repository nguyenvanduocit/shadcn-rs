//! Refund request page: the form, and the tracker on its way back, refunded and declined.

use std::collections::BTreeMap;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{RefundItem, RefundRequestProps, RefundStatus, RefundStep, refund_request};
use crate::gallery::{click_named, example, page_frame};

/// The order's items.
#[must_use]
pub fn items() -> Vec<RefundItem> {
    vec![
        RefundItem::new("tarn", "Tarn 22 L daypack", 138.0, 1).detail(Some("Navy".to_owned())),
        RefundItem::new("socks", "Merino hiking socks", 11.0, 3).detail(Some("M".to_owned())),
        RefundItem::new("gift", "Gift card", 50.0, 1).locked(Some("Gift cards can't be returned.".to_owned())),
    ]
}

fn base() -> RefundRequestProps {
    RefundRequestProps::new("NF-20418", items())
        .deadline(Some("2 Dec".to_owned()))
        .return_postage(6.95)
}

/// The page.
#[must_use]
pub fn render() -> Element {
    let guess: BTreeMap<String, u32> = [("tarn".to_owned(), 1)].into_iter().collect();
    page_frame(
        "Refund request",
        "Tick what goes back, say why in one tap, pick where the money goes; then follow it home.",
        [
            example(
                "Refund request",
                refund_request(
                    base()
                        .default_quantities(guess)
                        .default_reason(Some("too-small".to_owned()))
                        .on_submit(|_, reply| reply.done(None)),
                ),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(refund_request(base().amount(Some(131.05)).steps(vec![
                        RefundStep::new(RefundStatus::Requested).date(Some("2026-11-20".to_owned())),
                        RefundStep::new(RefundStatus::Approved).date(Some("2026-11-21".to_owned())),
                        RefundStep::new(RefundStatus::InTransit).note(Some("Drop-off scanned in Portland".to_owned())),
                    ])))
                    .child(refund_request(base().amount(Some(131.05)).steps(vec![
                        RefundStep::new(RefundStatus::Requested).date(Some("2026-11-20".to_owned())),
                        RefundStep::new(RefundStatus::Declined)
                            .date(Some("2026-11-22".to_owned()))
                            .note(Some("Worn outdoors. Reply to ask for a review.".to_owned())),
                    ])))
                    .child(refund_request(
                        base()
                            .default_reason(Some("damaged".to_owned()))
                            .on_submit(|_, reply| reply.failed("We couldn't reach the store. Nothing was sent.")),
                    ))
                    .child(refund_request(base().disabled(true))),
            ),
        ],
    )
    .into_element()
}

/// Send the guessed request.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "refund-request-submit")?;
    s.frame("sent")?;
    Ok(())
}
