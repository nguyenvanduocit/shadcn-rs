//! A draft about a deposit with an address, phone, email and bank account found. And every status and kind.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, div, text};

use super::{grid, labelled};
use crate::gallery::{click_named, example, page_frame};
use crate::safety::{
    PiiChipProps, PiiItem, PiiKind, PiiProviderProps, PiiStatus, PiiSummaryProps, pii_chip, pii_provider, pii_summary,
};

fn found() -> [PiiItem; 4] {
    [
        PiiItem::new("home", PiiKind::Address, "14 Ashgrove Road, Flat 3"),
        PiiItem::new("phone", PiiKind::Phone, "+44 7700 900412"),
        PiiItem::new("mail", PiiKind::Email, "ines.okafor@fastpost.net"),
        PiiItem::new("bank", PiiKind::Iban, "GB29 NWBK 6016 1331 9268 19"),
    ]
}

fn chip(item: &PiiItem) -> crate::safety::PiiChip {
    pii_chip(PiiChipProps::new(item.id.clone(), item.kind, item.value.clone()))
}

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        let [home, phone, mail, bank] = &found();
        let draft = text("Write to my landlord that I am moving out of ")
            .child(chip(home))
            .span(" on the 30th. They can reach me on ")
            .child(chip(phone))
            .span(" or ")
            .child(chip(mail))
            .span(", and the deposit should go back to ")
            .child(chip(bank))
            .span(".")
            .text_size(14.0)
            .line_height(gui::LineHeight::Relative(1.9));
        page_frame(
            "PII chip",
            "Detected personal data inline with redact and keep, and a summary with Redact all.",
            [
                example(
                    "A draft about a deposit",
                    div().max_width(Length::Px(580.0)).child(
                        pii_provider(PiiProviderProps::new(found().to_vec()))
                            .child(pii_summary(PiiSummaryProps::default()))
                            .child(draft),
                    ),
                ),
                example(
                    "States",
                    grid()
                        .child(labelled(
                            "Detected, redacted, kept",
                            text("Book it under ")
                                .child(pii_chip(PiiChipProps::new("n", PiiKind::Name, "Tomasz Wierzbicki")))
                                .span(", card ")
                                .child(
                                    pii_chip(PiiChipProps::new("c", PiiKind::Card, "4929 1840 2231 0042"))
                                        .default_status(PiiStatus::Redacted),
                                )
                                .span(", passport ")
                                .child(
                                    pii_chip(PiiChipProps::new("i", PiiKind::Id, "533 401 278"))
                                        .default_status(PiiStatus::Kept),
                                )
                                .span("."),
                        ))
                        .child(labelled(
                            "Every kind",
                            div()
                                .display(Display::Flex)
                                .flex_wrap(true)
                                .gap(8.0)
                                .child(pii_chip(PiiChipProps::new("e", PiiKind::Email, "r.osei@kilnmail.org")))
                                .child(pii_chip(PiiChipProps::new("p", PiiKind::Phone, "+1 415 555 0132")))
                                .child(pii_chip(PiiChipProps::new("a", PiiKind::Address, "88 Calle Mayor")))
                                .child(pii_chip(PiiChipProps::new("b", PiiKind::Iban, "DE89 3704 0044")))
                                .child(pii_chip(PiiChipProps::new("d", PiiKind::Birthdate, "02/07/1988"))),
                        ))
                        .child(labelled(
                            "Nothing found",
                            pii_provider(PiiProviderProps::new(Vec::new()))
                                .child(pii_summary(PiiSummaryProps::default().place("in this file".to_owned()))),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Redact all.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "pii-summary-redact-all")?;
    s.frame("redacted")?;
    Ok(())
}
