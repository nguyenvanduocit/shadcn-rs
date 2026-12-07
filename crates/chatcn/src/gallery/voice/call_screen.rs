//! Call screen gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{CallScreenProps, CallScreenStatus, call_screen};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Call screen",
        "",
        [
            example(
                "Call screen",
                call_screen(
                    CallScreenProps::default()
                        .status(CallScreenStatus::Active)
                        .output_level(0.5),
                ),
            ),
            example(
                "Incoming",
                call_screen(CallScreenProps::default().on_accept(|()| {}).on_decline(|()| {})),
            ),
            example(
                "Reconnect",
                call_screen(CallScreenProps::default().status(CallScreenStatus::Reconnecting)),
            ),
            example(
                "Failed",
                call_screen(
                    CallScreenProps::default()
                        .status(CallScreenStatus::Failed)
                        .on_redial(|()| {}),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures this page's interaction states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "call-screen-keypad")?;
    s.frame("keypad")?;
    Ok(())
}
