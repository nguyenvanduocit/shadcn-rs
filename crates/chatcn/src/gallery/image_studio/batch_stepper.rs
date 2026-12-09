//! Batch stepper gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{BatchStepperProps, batch_stepper};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the batch stepper example.
pub fn render() -> Element {
    page_frame(
        "Batch stepper",
        "Change count and see the total credit cost.",
        [example(
            "Batch stepper",
            batch_stepper(BatchStepperProps::default().credits_per_image(3).balance(Some(9))),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "batch-stepper-plus")?;
    s.frame("interaction")?;
    Ok(())
}
