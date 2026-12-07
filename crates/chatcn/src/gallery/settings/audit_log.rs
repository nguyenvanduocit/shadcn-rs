//! Gallery for audit-log.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{AuditActor, AuditChange, AuditEvent, AuditLogProps, audit_log};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    audit_log(AuditLogProps::default().events(vec![
            AuditEvent::default()
                .id("e1".into())
                .at("2026-12-07".into())
                .actor(AuditActor::default().name("Sam".into()))
                .summary("changed a model default".into())
                .changes(vec![
                    AuditChange::default()
                        .field("Chat default".into())
                        .from("Atlas".into())
                        .to("Atlas Mini".into()),
                ]),
        ]))
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Audit-log", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "audit-log-event")?;
    s.frame("changed")?;
    Ok(())
}
