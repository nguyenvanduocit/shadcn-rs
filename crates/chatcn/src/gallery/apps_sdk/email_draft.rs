//! Email draft gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Email draft",
            "Edit, queue and undo a delivery.",
            [
                example(
                    "Interactive widget",
                    email_draft(
                        EmailDraftProps::default()
                            .from("Sam <sam@example.test>".to_owned())
                            .value(gui::Bind::default_value(EmailDraftValue {
                                to: vec![EmailRecipient {
                                    email: "lee@example.test".to_owned(),
                                    name: Some("Lee".to_owned()),
                                }],
                                subject: "Rehearsal time".to_owned(),
                                body: "Could we meet at 14:00 tomorrow?".to_owned(),
                                ..Default::default()
                            }))
                            .on_send(|(_, reply)| reply.done(None)),
                    ),
                ),
                example(
                    "Alternate state",
                    email_draft(EmailDraftProps::default().status(EmailDraftStatus::Drafting)),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "email-send")?;
    s.frame("changed")?;
    crate::gallery::click_named(s, "email-undo")?;
    s.frame("returned")?;
    Ok(())
}
