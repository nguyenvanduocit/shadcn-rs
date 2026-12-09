//! Iris reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Iris reveal",
        "Open or close a circular aperture around mounted content.",
        [
            example(
                "Preview",
                iris_reveal(
                    IrisRevealProps::default()
                        .open(true)
                        .progress(Some(0.58))
                        .content("Aperture at fifty-eight percent".into()),
                ),
            ),
            example(
                "Alternate state",
                iris_reveal(
                    IrisRevealProps::default()
                        .open(false)
                        .keep_mounted(true)
                        .content("Closed content".into()),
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
