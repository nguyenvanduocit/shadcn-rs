//! ASCII reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "ASCII reveal",
        "Replace character cells with matching image tiles.",
        [
            example(
                "Preview",
                ascii_reveal(
                    AsciiRevealProps::default().reveal(
                        ImageReveal::decoded(
                            EffectRaster::grayscale(64, 44, |x, y| 0.5 + 0.48 * (x * 11.0 + y * 11.0).sin()),
                            "ASCII landscape",
                        )
                        .at(0.23),
                    ),
                ),
            ),
            example(
                "Alternate state",
                ascii_reveal(
                    AsciiRevealProps::default()
                        .mode(AsciiRevealMode::Luminance)
                        .columns(32)
                        .order(DissolveOrder::Rows)
                        .reveal(
                            ImageReveal::decoded(EffectRaster::grayscale(48, 32, |x, y| x * y), "ASCII rows").at(0.5),
                        ),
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
