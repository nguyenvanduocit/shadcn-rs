//! Gallery for model-status.
use crate::gallery::{example, page_frame};
use crate::settings::{ModelHealth, ModelStatusProps, model_status};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    model_status(
        ModelStatusProps::default()
            .status(ModelHealth::Degraded)
            .model("Atlas".into())
            .message(Some("Responses may take longer.".into())),
    )
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Model-status", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
