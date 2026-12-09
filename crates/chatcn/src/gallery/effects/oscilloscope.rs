//! Oscilloscope examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Oscilloscope",
        "Display a waveform or an XY trace with phosphor persistence.",
        [
            example(
                "Preview",
                oscilloscope(OscilloscopeProps::default().persistence(0.82).gain(1.1)),
            ),
            example(
                "Alternate state",
                oscilloscope(
                    OscilloscopeProps::default()
                        .mode(ScopeMode::Xy)
                        .graticule(false)
                        .samples((0_u8..120).map(|i| (f32::from(i) * 0.12).sin()).collect())
                        .paused(gui::Bind::default_value(true)),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "oscilloscope-pause")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
