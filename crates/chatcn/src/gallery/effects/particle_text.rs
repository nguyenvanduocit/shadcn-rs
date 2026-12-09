//! Particle text examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Particle text",
        "Gather dots into words and let the pointer displace them.",
        [
            example(
                "Preview",
                particle_text(
                    ParticleTextProps::default()
                        .text("ASK ANYTHING".into())
                        .density(5.5)
                        .dot(3.1),
                ),
            ),
            example(
                "Alternate state",
                particle_text(
                    ParticleTextProps::default()
                        .text("IN PLACE".into())
                        .intro(false)
                        .density(4.0),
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
