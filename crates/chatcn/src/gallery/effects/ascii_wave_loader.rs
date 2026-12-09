//! ASCII wave loader examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "ASCII wave loader",
        "Render a fixed-size ASCII wave with a pausable clock.",
        [
            example(
                "Preview",
                ascii_wave_loader(
                    AsciiWaveLoaderProps::default()
                        .delay_ms(0)
                        .pattern(AsciiWavePattern::Ripple)
                        .label("Booting the sandbox".into())
                        .cols(54),
                ),
            ),
            example(
                "Alternate state",
                ascii_wave_loader(
                    AsciiWaveLoaderProps::default()
                        .delay_ms(0)
                        .pattern(AsciiWavePattern::Tide)
                        .paused(gui::Bind::default_value(true))
                        .rtl(true),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "ascii-wave-loader-pause")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
