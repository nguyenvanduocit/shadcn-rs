//! Message feedback: thumbs that stay pressed, a thank-you, and the reasons a thumbs down asks for.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::conversation::{ReasonMode, message_feedback};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Message feedback",
            "Thumbs up or down on a reply. Down asks why, with chips or a small form, and both say thanks.",
            [
                example("Reasons as chips", stack(12.0).child(message_feedback())),
                example(
                    "Reasons in a popover",
                    stack(12.0).child(message_feedback().reason_mode(ReasonMode::Popover)),
                ),
            ],
        )
    })
    .into_element()
}

/// A thumbs down that asks why.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("idle")?;
    crate::gallery::click_named(s, "message-feedback-down")?;
    s.frame("asks why")?;
    Ok(())
}
