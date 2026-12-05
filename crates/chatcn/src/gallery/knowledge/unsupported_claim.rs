//! Unsupported claim gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, text};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{UnsupportedClaimProps, unsupported_claim};

/// A paragraph with one flagged claim, and one with a custom title.
pub fn render() -> Element {
    page_frame(
        "Unsupported claim",
        "Flag a claim no source backs, say why, and offer the next step.",
        [
            example(
                "A claim no source backs",
                text("Revenue grew 18% year over year in Q3, mostly from the usage based plan. ")
                    .text_size(15.0)
                    .line_height(28.0)
                    .max_width(512.0)
                    .child(
                        unsupported_claim(
                            UnsupportedClaimProps::new(
                                "The sales team doubled in the same quarter",
                                "None of the four sources mention sales headcount, and the HR search failed.",
                            )
                            .action(Some("Search again".into())),
                        )
                        .on_action(|| {}),
                    )
                    .span(", and gross margin held at 71%."),
            ),
            example(
                "A custom title",
                text("The new depot opens in spring, ")
                    .text_size(15.0)
                    .line_height(28.0)
                    .max_width(512.0)
                    .child(unsupported_claim(
                        UnsupportedClaimProps::new(
                            "with room for forty more buses",
                            "The planning notes give a range, not a figure.",
                        )
                        .title("Needs a figure".into()),
                    ))
                    .span("."),
            ),
        ],
    )
    .into_element()
}

/// Open the first claim's note.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "unsupported-claim")?;
    s.frame("open")?;
    Ok(())
}
