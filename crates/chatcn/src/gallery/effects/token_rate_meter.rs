//! Token rate meter examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Token rate meter",
        "Sample a token stream and report its final throughput.",
        [
            example(
                "Preview",
                token_rate_meter(TokenRateMeterProps::default().status(TokenRateStatus::Waiting)),
            ),
            example(
                "Alternate state",
                token_rate_meter(
                    TokenRateMeterProps::default()
                        .status(TokenRateStatus::Done)
                        .tokens(140)
                        .variant(TokenRateVariant::Inline),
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
