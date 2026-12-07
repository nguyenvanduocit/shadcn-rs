//! Gallery for safety-notice.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{SafetyNoticeKind, SafetyNoticeProps, safety_notice};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    safety_notice(
        SafetyNoticeProps::default()
            .kind(SafetyNoticeKind::Sensitive)
            .title("Sensitive content".into())
            .content("The archived note is visible.".into()),
    )
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Safety-notice", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "safety-notice-reveal")?;
    s.frame("changed")?;
    Ok(())
}
