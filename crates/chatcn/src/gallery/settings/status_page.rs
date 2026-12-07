//! Gallery for status-page.
use crate::gallery::{example, page_frame};
use crate::settings::{StatusComponent, StatusPageProps, status_page};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    status_page(StatusPageProps::default().components(vec![
            StatusComponent::default()
                .id("api".into())
                .name("API".into())
                .status(crate::settings::ModelHealth::Degraded),
        ]))
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Status-page", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
