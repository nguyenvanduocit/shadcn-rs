//! Progress ring ETA examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Progress ring ETA",
        "Show a progress ring with a measured or provider-supplied estimate.",
        [
            example(
                "Preview",
                progress_ring_eta(
                    ProgressRingEtaProps::default()
                        .label("Making the cover".into())
                        .value(Some(0.42))
                        .eta(Some(WaitEstimate::Range(20_000, 40_000))),
                ),
            ),
            example(
                "Alternate state",
                progress_ring_eta(
                    ProgressRingEtaProps::default()
                        .label("Render paused".into())
                        .value(Some(0.64))
                        .status(ProgressRingStatus::Paused)
                        .size(ProgressRingSize::Lg),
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
