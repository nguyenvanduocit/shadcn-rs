//! Team activity gallery.

use super::{agent, person};
use crate::collaboration::{TeamActivityEvent, TeamActivityKind, TeamActivityProps, TeamActivityStatus, team_activity};
use crate::gallery::{example, page_frame};
use gui::{Element, Scenario, ScenarioError};

/// Render the examples.
pub fn render() -> Element {
    gui::prelude::IntoElement::into_element(gui::component::once::component(|| {
        let examples = {
            let now = gui::clock::wall_time();
            let props = TeamActivityProps::default().now(Some(now)).events(vec![
                TeamActivityEvent {
                    id: "charge".into(),
                    actor: agent(),
                    kind: TeamActivityKind::Run,
                    verb: "checked".into(),
                    object: "Duplicate charge".into(),
                    at: now,
                    status: Some(TeamActivityStatus::Done),
                    ..TeamActivityEvent::default()
                },
                TeamActivityEvent {
                    id: "refund".into(),
                    actor: person(),
                    kind: TeamActivityKind::Approval,
                    verb: "requested".into(),
                    object: "Refund approval".into(),
                    at: now,
                    status: Some(TeamActivityStatus::Waiting),
                    waiting_on: Some("Noor".into()),
                    ..TeamActivityEvent::default()
                },
            ]);
            [
                example("Recent activity", team_activity(props)),
                example("Empty feed", team_activity(TeamActivityProps::default())),
                example("Loading", team_activity(TeamActivityProps::default().loading(true))),
                example(
                    "Feed unavailable",
                    team_activity(
                        TeamActivityProps::default()
                            .error(Some("Activity could not be loaded".into()))
                            .on_retry(Some(gui::Callback::new(|()| {}))),
                    ),
                ),
            ]
        };
        page_frame("Team activity", "", examples)
    }))
}

/// Drive the gallery preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.frame("today")?;
    Ok(())
}
