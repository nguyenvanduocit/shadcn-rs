//! Gallery for usage-meter.
use crate::gallery::{example, page_frame};
use crate::settings::{UsageMeterItem, UsageMeterProps, usage_meter};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    usage_meter(UsageMeterProps::default().plan("Team".into()).items(
        vec![UsageMeterItem::default().label("Messages".into()).used(48.0).limit(50.0).unit(Some("messages".into()))],
    ))
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Usage-meter", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
