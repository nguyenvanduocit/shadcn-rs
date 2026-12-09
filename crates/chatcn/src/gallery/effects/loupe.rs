//! Loupe examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Loupe",
        "Inspect a decoded image with a pointer, touch or keyboard lens.",
        [
            example(
                "Preview",
                loupe(
                    LoupeProps::default()
                        .alt("Detail in a hill print".into())
                        .image(EffectRaster::grayscale(90, 64, |x, y| {
                            0.5 + 0.42 * (x * 22.0 - y * 12.0).sin()
                        })),
                ),
            ),
            example(
                "Alternate state",
                loupe(
                    LoupeProps::default()
                        .alt("Square lens".into())
                        .shape(LoupeShape::Square)
                        .zoom(gui::Bind::default_value(8.0))
                        .image(EffectRaster::grayscale(80, 50, |x, y| x * y)),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.frame("inspection")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
