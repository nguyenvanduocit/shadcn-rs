//! A help article drafted with a model, the labels in three sizes, and who wrote what.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, div, text};

use super::{grid, labelled};
use crate::gallery::{click_named, example, page_frame};
use crate::safety::{
    AiAttributionProps, AiAuthor, AiDetails, AiKind, AiLabelProps, AiSegment, AiSize, ai_attribution, ai_label,
};

fn sizes(kind: AiKind) -> gui::Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .child(ai_label(AiLabelProps::new(kind).size(AiSize::Sm)))
        .child(ai_label(AiLabelProps::new(kind)))
        .child(ai_label(
            AiLabelProps::new(kind)
                .size(AiSize::Lg)
                .details(Some(AiDetails::new(Some("Claude Sonnet 5.5".to_owned())))),
        ))
}

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "AI label",
            "AI generated and AI assisted labels, and a who wrote what view.",
            [
                example(
                    "A help article",
                    div()
                        .max_width(Length::Px(580.0))
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .child(ai_label(
                            AiLabelProps::new(AiKind::Assisted).size(AiSize::Lg).details(Some(
                                AiDetails::new(Some("Claude Sonnet 5.5".to_owned()))
                                    .date(Some("2 November 2026".to_owned()))
                                    .edited_by(Some("Rosa Ibáñez".to_owned()))
                                    .edits(Some(14))
                                    .model_share(Some(0.62)),
                            )),
                        ))
                        .child(
                            ai_attribution(AiAttributionProps::new(vec![vec![
                                AiSegment::new("Send a photo of the damage within 14 days ", AiAuthor::Person),
                                AiSegment::new(
                                    "and we refund the item and the shipping, with no need to send it back.",
                                    AiAuthor::Model,
                                ),
                            ]]))
                            .default_show(false),
                        ),
                ),
                example(
                    "States",
                    grid()
                        .child(labelled("Generated", sizes(AiKind::Generated)))
                        .child(labelled("Assisted", sizes(AiKind::Assisted)))
                        .child(labelled(
                            "In a line of text",
                            text("Alt text for 48 product photos ")
                                .child(ai_label(AiLabelProps::new(AiKind::Generated).size(AiSize::Sm)))
                                .span(" was reviewed by the catalogue team."),
                        ))
                        .child(labelled(
                            "Who wrote what, bare",
                            ai_attribution(
                                AiAttributionProps::new(vec![vec![AiSegment::new(
                                    "Summary of 23 tickets: most ask about refunds on damaged furniture.",
                                    AiAuthor::Model,
                                )]])
                                .bare(true),
                            ),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Show who wrote what.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "ai-attribution-switch")?;
    s.frame("marked")?;
    Ok(())
}
