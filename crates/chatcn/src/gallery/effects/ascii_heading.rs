//! ASCII heading examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "ASCII heading",
        "Set a real heading underneath a responsive terminal face.",
        [
            example(
                "Preview",
                ascii_heading(
                    AsciiHeadingProps::default()
                        .text("READY".into())
                        .font(AsciiHeadingFont::Shadow)
                        .width(Some(440.0)),
                ),
            ),
            example(
                "Alternate state",
                ascii_heading(
                    AsciiHeadingProps::default()
                        .text("A narrow heading".into())
                        .width(Some(130.0))
                        .fallback(AsciiHeadingFallback::Text),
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
