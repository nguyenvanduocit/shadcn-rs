//! Dither gradient examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Dither gradient",
        "Fill a decorative ramp using an ordered threshold field.",
        [
            example(
                "Preview",
                dither_gradient(
                    DitherGradientProps::default()
                        .caption("Reading area".into())
                        .from(0.0)
                        .to(0.8)
                        .smooth(true),
                ),
            ),
            example(
                "Alternate state",
                dither_gradient(
                    DitherGradientProps::default()
                        .kind(DitherGradientKind::Radial)
                        .center((0.74, 0.3))
                        .from(0.7)
                        .to(0.0),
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
