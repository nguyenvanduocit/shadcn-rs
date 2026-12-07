//! Gallery for usage-breakdown.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{UsageBreakdownProps, UsageRecord, usage_breakdown};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    usage_breakdown(UsageBreakdownProps::default().now(Some("2026-12-07".into())).records(
        vec![UsageRecord::default().day("2026-12-07".into()).member("Sam".into()).model("Atlas".into()).cost(16.0)],
    ))
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Usage-breakdown", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "usage-breakdown-row")?;
    s.frame("changed")?;
    Ok(())
}
