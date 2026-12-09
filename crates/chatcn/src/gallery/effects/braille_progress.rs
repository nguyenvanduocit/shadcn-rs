//! Braille progress examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Braille progress",
        "Advance a progress bar one braille dot at a time.",
        [
            example(
                "Preview",
                braille_progress(
                    BrailleProgressProps::default()
                        .label("Exporting report".into())
                        .value(Some(71.0))
                        .status(Some(ProgressDisplayStatus::Failed)),
                ),
            ),
            example(
                "Alternate state",
                braille_progress(
                    BrailleProgressProps::default()
                        .value(None)
                        .width(14)
                        .track(BrailleTrack::Line),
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
