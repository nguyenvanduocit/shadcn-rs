//! Follow mode gallery.

use super::agent;
use crate::collaboration::{FollowMember, FollowModeProps, PresenceState, follow_mode};
use crate::gallery::{example, page_frame};
use gui::div;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the examples.
pub fn render() -> Element {
    gui::prelude::IntoElement::into_element(gui::component::once::component(|| {
        let examples = {
            let document = div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .children(
                    ["Refund policy", "Duplicate charges", "Approval thresholds"]
                        .map(|heading| div().height(124.0).child(gui::text(heading))),
                );
            let props = FollowModeProps::default()
                .members(vec![FollowMember {
                    member: agent(),
                    presence: PresenceState::Working,
                    anchor: Some("duplicates".into()),
                    location: Some("Duplicate charges".into()),
                }])
                .anchors(std::collections::BTreeMap::from([("duplicates".into(), 124.0)]))
                .default_following(Some("ledger".into()))
                .height(150.0);
            [
                example("Following the refund policy", follow_mode(props, document.clone())),
                example(
                    "Nobody to follow",
                    follow_mode(FollowModeProps::default().height(100.0), document),
                ),
            ]
        };
        page_frame("Follow mode", "", examples)
    }))
}

/// Drive the gallery preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "follow-mode-stop")?;
    s.frame("stopped")?;
    Ok(())
}
