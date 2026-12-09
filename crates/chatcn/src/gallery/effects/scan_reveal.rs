//! Scan reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Scan reveal",
        "Reveal a native image behind a single crisp scan edge.",
        [
            example(
                "Preview",
                scan_reveal(
                    ScanRevealProps::default().reveal(
                        ImageReveal::decoded(
                            EffectRaster::grayscale(60, 40, |x, y| 0.5 + 0.4 * (x * 13.0 - y * 4.0).sin()),
                            "A frame halfway through scan",
                        )
                        .at(0.48),
                    ),
                ),
            ),
            example(
                "Alternate state",
                scan_reveal(ScanRevealProps::default().rtl(true).reveal(
                    ImageReveal::decoded(EffectRaster::grayscale(60, 40, |x, y| x * y), "Right-to-left scan").at(0.63),
                )),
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
