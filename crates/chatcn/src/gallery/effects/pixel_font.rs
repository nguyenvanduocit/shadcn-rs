//! Pixel font examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Pixel font",
        "Set selectable text over a crisp matrix face.",
        [
            example(
                "Preview",
                pixel_font(
                    PixelFontProps::default()
                        .text("QUEUE  12\nETA    0:42".into())
                        .font(PixelFace::Screen)
                        .size(3)
                        .dot(PixelDot::Round)
                        .unlit(true),
                ),
            ),
            example(
                "Alternate state",
                pixel_font(PixelFontProps::default().text("BETA  ♥".into()).size(2)),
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
