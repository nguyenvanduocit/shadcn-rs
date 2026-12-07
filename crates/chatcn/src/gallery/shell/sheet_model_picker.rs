//! Sheet model picker gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{SheetModel, SheetModelPickerProps, sheet_model_picker};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the sheet model picker example.
pub fn render() -> Element {
    page_frame(
        "Sheet model picker",
        "Select the model from a mobile sheet.",
        [example(
            "Sheet model picker",
            sheet_model_picker(SheetModelPickerProps::default().models(vec![SheetModel {
                id: "swift".into(),
                label: "Swift".into(),
                provider: "Studio".into(),
                recommended: true,
                ..Default::default()
            }])),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "sheet-model-picker-trigger")?;
    s.frame("interaction")?;
    Ok(())
}
