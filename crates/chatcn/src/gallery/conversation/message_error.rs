//! Message error: what failed, in words, and only the fixes that apply; a rate limit counts down to its retry.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::conversation::{MessageErrorKind, MessageErrorProps, message_error};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let retry_at = gui::clock::current_time().saturating_add(Duration::from_secs(12));
        let kinds = stack(16.0)
            .child(message_error(
                MessageErrorProps::new(MessageErrorKind::Network).on_retry(|| {}),
            ))
            .child(message_error(
                MessageErrorProps::new(MessageErrorKind::RateLimit)
                    .retry_at(retry_at)
                    .on_retry(|| {})
                    .on_switch_model(|| {}),
            ))
            .child(message_error(
                MessageErrorProps::new(MessageErrorKind::Context)
                    .on_new_chat(|| {})
                    .details(Some("context_length_exceeded: 212,804 tokens of 200,000".to_owned())),
            ))
            .child(message_error(
                MessageErrorProps::new(MessageErrorKind::Filtered).on_edit(|| {}),
            ));
        page_frame(
            "Message error",
            "A failed reply says what happened and offers only the fixes that apply.",
            [example("Kinds", kinds.width(620.0))],
        )
    })
    .into_element()
}

/// The kinds, then the countdown a few seconds on.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("kinds")?;
    s.wait(Duration::from_secs(3));
    s.frame("counting down")?;
    Ok(())
}
