//! Resolution picker gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{ResolutionPickerProps, resolution_picker};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the resolution picker example.
pub fn render() -> Element {
    page_frame(
        "Resolution picker",
        "Choose an output size that fits a plan.",
        [example(
            "Resolution picker",
            resolution_picker(
                ResolutionPickerProps::default()
                    .aspect_ratio("3:2".to_owned())
                    .max_megapixels(Some(4.0)),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "resolution-picker-size")?;
    s.frame("interaction")?;
    Ok(())
}
