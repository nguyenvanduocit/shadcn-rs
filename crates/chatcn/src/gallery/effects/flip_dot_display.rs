//! Flip dot display examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Flip dot display",
        "Set text and signal levels on a mechanical dot board.",
        [
            example(
                "Preview",
                flip_dot_display(
                    FlipDotDisplayProps::default()
                        .text("BUILD READY".into())
                        .cols(Some(28))
                        .pitch(8.0),
                ),
            ),
            example(
                "Alternate state",
                flip_dot_display(
                    FlipDotDisplayProps::default()
                        .columns(vec![0.1, 0.3, 0.8, 1.0, 0.5, 0.2, 0.6])
                        .cols(Some(9))
                        .label("Input level".into())
                        .pitch(10.0),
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
