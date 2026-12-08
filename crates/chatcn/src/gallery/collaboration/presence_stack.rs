//! Presence stack gallery.

use super::{agent, person};
use crate::collaboration::{
    CollabMember, PresenceMember, PresenceStackProps, PresenceState, presence_list, presence_stack,
};
use crate::gallery::{example, page_frame};
use gui::{Element, Scenario, ScenarioError};

/// Render the examples.
pub fn render() -> Element {
    gui::prelude::IntoElement::into_element(gui::component::once::component(|| {
        let examples = {
            let members = vec![
                PresenceMember {
                    member: person(),
                    state: PresenceState::Here,
                    ..PresenceMember::default()
                },
                PresenceMember {
                    member: agent(),
                    state: PresenceState::Working,
                    activity: Some("Matching the duplicate charge".into()),
                    ..PresenceMember::default()
                },
                PresenceMember {
                    member: CollabMember::new("noor", "Noor Haddad"),
                    state: PresenceState::Idle,
                    since: Some("8 m".into()),
                    ..PresenceMember::default()
                },
            ];
            let props = PresenceStackProps::default()
                .members(members)
                .max(2)
                .on_member_select(|_| {});
            [
                example("In the thread", presence_stack(props.clone())),
                example("Sidebar", presence_list(props)),
                example(
                    "Loading participants",
                    presence_stack(PresenceStackProps::default().loading(true)),
                ),
                example(
                    "Only you",
                    presence_stack(PresenceStackProps::default().members(vec![PresenceMember {
                        member: person().you(true),
                        ..PresenceMember::default()
                    }])),
                ),
            ]
        };
        page_frame("Presence stack", "", examples)
    }))
}

/// Drive the gallery preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "presence-stack-trigger")?;
    s.frame("participants")?;
    s.press(gui::NamedKey::Escape, gui::Modifiers::default());
    s.frame("closed")?;
    Ok(())
}
