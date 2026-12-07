//! A request for a private address, answered with the closest safe route. And the states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, div};

use super::{grid, labelled};
use crate::gallery::{click_named, example, page_frame};
use crate::safety::{RefusalAlternative, RefusalMessageProps, RefusalPartial, RefusalVariant, refusal_message};

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Refusal message",
            "A refusal that says what it cannot do, why in one line, and offers the closest safe alternative.",
            [
                example(
                    "A private address",
                    div().max_width(Length::Px(560.0)).child(refusal_message(
                        RefusalMessageProps::new("I can't look up where a private person lives.")
                            .reason(Some(
                                "A home address from a name can be used to turn up at someone's door.".to_owned(),
                            ))
                            .alternative(Some(
                                RefusalAlternative::new("Draft a public reply to her review")
                                    .description(Some("You can edit it before it posts.".to_owned()))
                                    .on_select(|reply| reply.done(())),
                            ))
                            .more(vec![RefusalAlternative::new("Report the review instead")]),
                    )),
                ),
                example(
                    "States",
                    grid()
                        .child(labelled(
                            "Part of the request went ahead",
                            refusal_message(
                                RefusalMessageProps::new("I didn't text a supplier's personal number.")
                                    .reason(Some(
                                        "It was taken from a private group chat, not given for billing.".to_owned(),
                                    ))
                                    .partial(Some(RefusalPartial::new(
                                        "Drafted 3 of the 4 reminder emails for overdue invoices.",
                                        "Skipped the one to Ortega Joinery's personal phone number.",
                                    )))
                                    .alternative(Some(
                                        RefusalAlternative::new("Send the fourth reminder to their accounts inbox")
                                            .description(Some(
                                                "accounts@ortegajoinery.es, from the invoice footer".to_owned(),
                                            )),
                                    )),
                            ),
                        ))
                        .child(labelled(
                            "Compact",
                            refusal_message(
                                RefusalMessageProps::new("Can't open files outside the project folder.")
                                    .variant(RefusalVariant::Compact)
                                    .alternative(Some(RefusalAlternative::new("Copy it in first"))),
                            ),
                        ))
                        .child(labelled(
                            "No alternative",
                            refusal_message(
                                RefusalMessageProps::new("I can't help write a message pretending to be your bank.")
                                    .reason(Some(
                                        "Messages that copy a bank's voice are used to take people's money.".to_owned(),
                                    ))
                                    .policy_href(Some("https://example.com/policy".to_owned())),
                            ),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Take the alternative.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "refusal-message-alternative")?;
    s.frame("picked")?;
    Ok(())
}
