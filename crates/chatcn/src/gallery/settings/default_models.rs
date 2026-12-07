//! Gallery for default-models.
use crate::gallery::{example, page_frame};
use crate::settings::{DefaultModelsProps, ModelTask, default_models};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    default_models(
        DefaultModelsProps::default()
            .tasks(vec![
                ModelTask::default()
                    .id("chat".into())
                    .label("Chat".into())
                    .description("New conversations".into()),
            ])
            .models(vec![crate::composer::ModelOption::new("atlas", "Atlas", "local")])
            .allowed(Some(Vec::new()))
            .value(std::collections::BTreeMap::from([("chat".into(), "atlas".into())])),
    )
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Default-models", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
