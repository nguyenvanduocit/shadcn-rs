//! Dither reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Dither reveal",
        "Resolve an ordered print into a decoded photograph.",
        [
            example(
                "Preview",
                dither_reveal(
                    DitherRevealProps::default().reveal(
                        ImageReveal::decoded(
                            EffectRaster::grayscale(72, 48, |x, y| 0.5 + 0.47 * (x * 12.0 + y * 7.0).cos()),
                            "Night through blinds",
                        )
                        .at(0.42),
                    ),
                ),
            ),
            example(
                "Alternate state",
                dither_reveal(DitherRevealProps::default().reveal(ImageReveal {
                    alt: "Failed print".into(),
                    status: EffectImageStatus::Error,
                    ..Default::default()
                })),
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
