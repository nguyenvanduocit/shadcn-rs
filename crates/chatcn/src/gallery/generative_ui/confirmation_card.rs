//! Confirmation card: a flight to book, and every state it can stand in.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::gallery::{example, page_frame};
use crate::generative_ui::{
    ConfirmationCardProps, ConfirmationDetail, ConfirmationLine, ConfirmationStatus, confirmation_card,
};

/// The flight.
#[must_use]
pub fn flight() -> ConfirmationCardProps {
    ConfirmationCardProps::new("Book this flight?")
        .source(Some("Requested by the travel agent".to_owned()))
        .details(vec![
            ConfirmationDetail::new("Flight", "UA 1532, SFO to JFK")
                .detail(Some("Fri, May 8 \u{b7} 08:40 to 17:15".to_owned())),
            ConfirmationDetail::new("Passenger", "Ada Lovelace"),
            ConfirmationDetail::new("Seat", "14C, aisle"),
        ])
        .line_items(vec![
            ConfirmationLine::new("Fare", 412.0),
            ConfirmationLine::new("Taxes and fees", 43.81),
        ])
        .total(Some(455.81))
        .note(Some("Free cancellation within 24 hours.".to_owned()))
        .confirm_label("Book flight".to_owned())
        .on_confirm(|reply| reply.done(Some("PNR K7Q2ZD".to_owned())))
}

/// The page.
#[must_use]
pub fn render() -> Element {
    let restored = |s: ConfirmationStatus| flight().status(Some(s));
    page_frame(
        "Confirmation card",
        "What an agent wants to do and what it costs, with one confirm the user presses.",
        [
            example("Book a flight", confirmation_card(flight())),
            example(
                "Every state",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(confirmation_card(
                        flight().streaming(true).line_items(Vec::new()).total(None),
                    ))
                    .child(confirmation_card(
                        restored(ConfirmationStatus::Confirmed).reference(Some("PNR K7Q2ZD".to_owned())),
                    ))
                    .child(confirmation_card(restored(ConfirmationStatus::Failed).error(Some(
                        "The fare changed before booking. Nothing was charged.".to_owned(),
                    ))))
                    .child(confirmation_card(restored(ConfirmationStatus::Expired)))
                    .child(confirmation_card(restored(ConfirmationStatus::Cancelled))),
            ),
        ],
    )
    .into_element()
}

/// Waits for confirm to arm.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(std::time::Duration::from_millis(700));
    s.settle()?;
    s.frame("armed")?;
    Ok(())
}
