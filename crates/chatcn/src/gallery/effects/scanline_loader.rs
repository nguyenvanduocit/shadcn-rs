//! Scanline loader examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Scanline loader",
        "Sweep a scan band through a reserved frame.",
        [
            example(
                "Preview",
                scanline_loader(
                    ScanlineLoaderProps::default()
                        .label("Rendering frame".into())
                        .delay_ms(0),
                ),
            ),
            example(
                "Alternate state",
                scanline_loader(
                    ScanlineLoaderProps::default()
                        .lines(false)
                        .still(true)
                        .direction(ScanDirection::Up)
                        .delay_ms(0)
                        .aspect_ratio(1.0),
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
