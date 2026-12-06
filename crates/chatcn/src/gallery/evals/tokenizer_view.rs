//! Tokenizer view gallery: one support note through three tokenizers, then ids in gray on a log line and an empty
//! field.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{
    FixtureRules, TokenDisplay, TokenTone, Tokenizer, TokenizerViewProps, fixture_tokenizer, tokenizer_view,
};
use crate::gallery::{click_named, example, page_frame};

fn three() -> Vec<Tokenizer> {
    vec![
        fixture_tokenizer("large", "Large vocabulary", FixtureRules::new(12, 6, false, 200_000)),
        fixture_tokenizer("mid", "Mid vocabulary", FixtureRules::new(8, 4, false, 100_000)),
        fixture_tokenizer("small", "Small vocabulary", FixtureRules::new(5, 3, true, 32_000)),
    ]
}

const NOTE: &str =
    "Customer asked about order 48213: the parcel to Kyōto is delayed.\nOffered a refund of 42.50 or a replacement.";

/// The views.
pub fn render() -> Element {
    page_frame(
        "Tokenizer view",
        "Text split into tokens with every boundary drawn, and counts per tokenizer.",
        [
            example(
                "One support note through three tokenizers: the smallest vocabulary pays for every byte",
                tokenizer_view(TokenizerViewProps::new(three()).default_value(NOTE.into())),
            ),
            example(
                "Token ids in gray on a log line, and an empty field",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(20.0)
                    .child(tokenizer_view(
                        TokenizerViewProps::new(three())
                            .default_value("2026-12-05 09:14:03 WARN retry=3 upstream timeout".into())
                            .default_display(TokenDisplay::Ids)
                            .tone(TokenTone::Mono)
                            .editable(false),
                    ))
                    .child(tokenizer_view(TokenizerViewProps::new(three()))),
            ),
        ],
    )
    .into_element()
}

/// Pick the small tokenizer.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "tokenizer-view-ids")?;
    s.frame("ids")?;
    Ok(())
}
