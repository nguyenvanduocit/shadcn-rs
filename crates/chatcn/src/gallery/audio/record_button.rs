//! Record button example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{RecordButtonProps, record_button};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    record_button(
        RecordButtonProps::default()
            .on_start(|()| {})
            .on_stop(|()| {})
            .count_in(3),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Record button",
        "Count in, record a take, and review it.",
        [
            example("Record button", preview()),
            example(
                "Blocked microphone",
                record_button(
                    RecordButtonProps::default().error(Some("Microphone blocked. Enable access and try again.".into())),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "record-button-main")?;
    s.frame("interaction").map(|_| ())
}
