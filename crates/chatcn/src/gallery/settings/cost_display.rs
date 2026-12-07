//! Gallery for cost-display.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{CostDisplayProps, CostLine, cost_display};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    cost_display(CostDisplayProps::default().breakdown(vec![
            CostLine::default()
                .key("input".into())
                .label("Input".into())
                .cost(0.042)
                .tokens(Some(8420)),
        ]))
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Cost-display", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "cost-display-details")?;
    s.frame("changed")?;
    Ok(())
}
