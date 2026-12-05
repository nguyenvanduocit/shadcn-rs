//! An expense the agent filled, reviewed before submit, and the review's states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal, div};

use super::labelled;
use crate::computer_use::{
    Confidence, FieldSource, FieldStatus, FilledField, FormFillReviewProps, ReviewStatus, SourceKind, form_fill_review,
};
use crate::gallery::{click_named, example, page_frame};

fn receipt(label: &str) -> Option<FieldSource> {
    Some(FieldSource {
        kind: SourceKind::Email,
        label: label.to_owned(),
        quote: Some("Order 4471 from Northtrail Running: one pair, $124.60 USD, paid Oct 28, 2026.".to_owned()),
        highlight: Some("Northtrail Running".to_owned()),
    })
}

fn fields() -> Vec<FilledField> {
    vec![
        FilledField {
            group: Some("Purchase".to_owned()),
            source: receipt("Receipt email, Oct 28"),
            confidence: Some(Confidence::High),
            ..FilledField::new("merchant", "Merchant", "Northtrail Running")
        },
        FilledField {
            group: Some("Purchase".to_owned()),
            source: receipt("Receipt email, Oct 28"),
            confidence: Some(Confidence::High),
            mono: true,
            ..FilledField::new("amount", "Amount", "124.60 USD")
        },
        FilledField {
            group: Some("Purchase".to_owned()),
            source: Some(FieldSource {
                kind: SourceKind::Inferred,
                label: "Closest match in the list".to_owned(),
                quote: None,
                highlight: None,
            }),
            confidence: Some(Confidence::Low),
            note: Some("Your policy says \"wellness stipend\"; the form only offers Wellness and Health.".to_owned()),
            ..FilledField::new("category", "Category", "Wellness")
        },
        FilledField {
            group: Some("Coding".to_owned()),
            source: Some(FieldSource {
                kind: SourceKind::Page,
                label: "Timesheet, week of Oct 26".to_owned(),
                quote: Some("WS-118 · 22 h    WS-131 · 6 h".to_owned()),
                highlight: Some("WS-118".to_owned()),
            }),
            confidence: Some(Confidence::Low),
            note: Some("Two projects were active that day; WS-118 had more hours.".to_owned()),
            mono: true,
            ..FilledField::new("code", "Project code", "WS-118")
        },
        FilledField {
            group: Some("Coding".to_owned()),
            source: Some(FieldSource {
                kind: SourceKind::Profile,
                label: "Your saved cards".to_owned(),
                quote: None,
                highlight: None,
            }),
            confidence: Some(Confidence::High),
            secret: true,
            ..FilledField::new("card", "Paid with", "4111 1111 1111 4417")
        },
    ]
}

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        let status = Signal::new(ReviewStatus::Review);
        let mut filling = fields();
        filling.truncate(3);
        if let Some(last) = filling.last_mut() {
            last.status = FieldStatus::Filling;
            last.value = "Well".to_owned();
        }
        page_frame(
            "Form fill review",
            "Every field the agent filled, with its source and an edit, before submit.",
            [
                example(
                    "An expense to review",
                    div().max_width(Length::Px(820.0)).child(form_fill_review(move || {
                        FormFillReviewProps::default()
                            .fields(fields())
                            .status(status.get())
                            .url(Some("https://app.ledgerly.example/expenses/new".to_owned()))
                            .submit_label("Submit expense".to_owned())
                            .submitted_note(Some("Expense EX-2093 is with your manager.".to_owned()))
                            .on_submit(move |_| status.set(ReviewStatus::Submitted))
                    })),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .max_width(Length::Px(820.0))
                        .child(labelled(
                            "Filling",
                            form_fill_review(
                                FormFillReviewProps::default()
                                    .fields(filling)
                                    .status(ReviewStatus::Filling),
                            ),
                        ))
                        .child(labelled(
                            "Rejected by the site",
                            form_fill_review(
                                FormFillReviewProps::default()
                                    .fields(vec![FilledField {
                                        error: Some("Amounts over $100 need a receipt attached.".to_owned()),
                                        status: FieldStatus::Error,
                                        mono: true,
                                        ..FilledField::new("amount", "Amount", "124.60 USD")
                                    }])
                                    .status(ReviewStatus::Error)
                                    .error(Some("The site did not accept the form.".to_owned())),
                            ),
                        ))
                        .child(labelled(
                            "Submitted",
                            form_fill_review(
                                FormFillReviewProps::default()
                                    .fields(vec![FilledField::new("merchant", "Merchant", "Northtrail Running")])
                                    .status(ReviewStatus::Submitted)
                                    .submitted_note(Some("Expense EX-2093 is with your manager.".to_owned())),
                            ),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Open a source and check a guess.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "form-fill-review-source-toggle")?;
    s.frame("source")?;
    click_named(s, "form-fill-review-check")?;
    s.frame("checked")?;
    Ok(())
}
