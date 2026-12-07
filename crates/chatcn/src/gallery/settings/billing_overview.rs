//! Gallery for billing-overview.
use crate::gallery::{example, page_frame};
use crate::settings::{BillingOverviewProps, BillingPlan, BillingPlanStatus, billing_overview};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    billing_overview(
        BillingOverviewProps::default().plan(
            BillingPlan::default()
                .name("Team".into())
                .price("$30".into())
                .per("per seat".into())
                .status(BillingPlanStatus::PastDue),
        ),
    )
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Billing-overview", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
