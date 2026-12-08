//! Handoff to teammate gallery.

use super::{agent, person};
use crate::collaboration::{HandoffCandidate, HandoffStatus, HandoffTeammateProps, handoff_teammate};
use crate::gallery::{example, page_frame};
use gui::{Element, Scenario, ScenarioError};

/// Render the examples.
pub fn render() -> Element {
    gui::prelude::IntoElement::into_element(gui::component::once::component(|| {
        let examples = {
            let props = HandoffTeammateProps::default()
                .from(person())
                .teammates(vec![HandoffCandidate {
                    member: agent(),
                    load: Some("2 open threads".into()),
                    ..HandoffCandidate::default()
                }])
                .default_value(Some("ledger".into()))
                .default_summary("The second charge is a duplicate.")
                .summary_by(Some(agent()))
                .history_count(14)
                .on_undo(Some(gui::Callback::new(|()| {})));
            [
                example("Ready to transfer", handoff_teammate(props.clone())),
                example(
                    "Accepted",
                    handoff_teammate(
                        props
                            .clone()
                            .status(Some(HandoffStatus::Accepted))
                            .accepted_at(Some("10:40".into())),
                    ),
                ),
                example(
                    "Declined",
                    handoff_teammate(
                        props
                            .clone()
                            .status(Some(HandoffStatus::Declined))
                            .decline_reason(Some("Billing queue is full.".into())),
                    ),
                ),
                example("Summary in progress", handoff_teammate(props.summarizing(true))),
            ]
        };
        page_frame("Handoff to teammate", "", examples)
    }))
}

/// Drive the gallery preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "handoff-teammate-send")?;
    s.frame("sent")?;
    crate::gallery::click_named(s, "handoff-teammate-undo")?;
    s.frame("undone")?;
    Ok(())
}
