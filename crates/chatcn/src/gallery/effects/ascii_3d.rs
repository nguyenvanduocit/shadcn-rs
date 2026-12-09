//! ASCII 3D examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "ASCII 3D",
        "Ray-march a lit solid into a live character grid.",
        [
            example(
                "Preview",
                ascii_3d(Ascii3dProps::default().shape(AsciiShape::Torus).columns(54)),
            ),
            example(
                "Alternate state",
                ascii_3d(
                    Ascii3dProps::default()
                        .shape(AsciiShape::Octahedron)
                        .paused(gui::Bind::default_value(true))
                        .columns(40)
                        .ramp(" .oO@".into()),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "ascii-3d-pause")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
