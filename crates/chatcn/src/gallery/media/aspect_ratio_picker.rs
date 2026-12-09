//! Aspect ratio picker examples.
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::media::{AspectRatioLayout, AspectRatioOption, AspectRatioPickerProps, aspect_ratio_picker};

/// Build the example and states.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Aspect ratio picker",
            "Choose a preset shape or set exact dimensions with a proportion lock.",
            [
                example("Inline", aspect_ratio_picker(AspectRatioPickerProps::default())),
                example(
                    "Popover",
                    aspect_ratio_picker(AspectRatioPickerProps::default().layout(AspectRatioLayout::Popover)),
                ),
                example(
                    "Restricted model",
                    aspect_ratio_picker(AspectRatioPickerProps::default().allow_custom(false).options(vec![
                        AspectRatioOption::from("1:1"),
                        AspectRatioOption {
                            disabled: true,
                            ..AspectRatioOption::from("16:9")
                        },
                    ])),
                ),
            ],
        )
    })
    .into_element()
}

/// Exercise the preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "aspect-ratio-custom")?;
    s.frame("custom")?;
    click_named(s, "aspect-ratio-lock")?;
    s.frame("locked")?;
    Ok(())
}
