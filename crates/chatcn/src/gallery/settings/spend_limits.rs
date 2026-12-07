//! Gallery for spend-limits.
use crate::gallery::{example, page_frame};
use crate::settings::{SpendLimit, SpendLimitsProps, spend_limits};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    spend_limits(SpendLimitsProps::default().budget(Some(100.0)).limits(vec![
            SpendLimit::default()
                .id("teal".into())
                .name("Teal".into())
                .spent(112.0)
                .cap(Some(120.0)),
        ]))
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Spend-limits", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
