//! Highlight sweep examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Highlight sweep",
        "Mark the boxes of a supported phrase in reading order.",
        [
            example(
                "Preview",
                highlight_sweep(
                    HighlightSweepProps::default()
                        .text("The heat pump extracts heat from cooler air.".into())
                        .active(true),
                ),
            ),
            example(
                "Alternate state",
                highlight_sweep(
                    HighlightSweepProps::default()
                        .text("A citation in a right-to-left layout".into())
                        .active(true)
                        .rtl(true)
                        .tone(HighlightTone::Amber)
                        .variant(HighlightVariant::Underline),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
