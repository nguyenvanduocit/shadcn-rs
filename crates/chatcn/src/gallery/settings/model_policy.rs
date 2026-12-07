//! Gallery for model-policy.
use crate::gallery::{example, page_frame};
use crate::settings::{ModelPolicyProps, PolicyProvider, model_policy};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    model_policy(
        ModelPolicyProps::default()
            .providers(vec![
                PolicyProvider::default()
                    .id("local".into())
                    .name("Local provider".into())
                    .retention(Some("Zero data retention".into())),
            ])
            .models(vec![crate::composer::ModelOption::new("atlas", "Atlas", "local")]),
    )
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Model-policy", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
