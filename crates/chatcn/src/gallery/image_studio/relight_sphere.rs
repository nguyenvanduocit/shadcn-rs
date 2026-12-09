//! Relight sphere gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{RelightSphereProps, relight_sphere};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the relight sphere example.
pub fn render() -> Element {
    page_frame(
        "Relight sphere",
        "Set the light direction and temperature.",
        [example(
            "Relight sphere",
            relight_sphere(RelightSphereProps::default().temperature(Some(true))),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "relight-sphere-preset")?;
    s.frame("interaction")?;
    Ok(())
}
