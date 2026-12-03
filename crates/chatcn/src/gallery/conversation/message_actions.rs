//! Message actions: a quiet toolbar under a reply, pinned on the latest and shown on hover or focus elsewhere.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Icon, Scenario, ScenarioError};

use super::stack;
use crate::Role;
use crate::conversation::{
    MessageMenuItem, MessageProps, message, message_action, message_action_copy, message_action_menu, message_actions,
    message_feedback,
};
use crate::gallery::{example, page_frame};

const REPLY: &str = "The ferry stops for the winter, so the 08:15 coast bus is the way to make the 11:00 boat tour.";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let bar = || {
            message_actions()
                .child(message_action_copy("Copy", || REPLY.to_owned()))
                .child(message_action("Retry", Icon::RotateCcw, || {}))
                .child(message_feedback())
                .child(message_action_menu(vec![
                    MessageMenuItem::new("Branch from here", || {}).icon(Some(Icon::GitBranch)),
                    MessageMenuItem::new("Share", || {}).icon(Some(Icon::Share)),
                ]))
        };
        let latest = message(MessageProps::new(Role::Assistant).latest(true))
            .text(REPLY.to_owned())
            .child(bar());
        let earlier = message(MessageProps::new(Role::Assistant))
            .text(REPLY.to_owned())
            .child(bar());
        page_frame(
            "Message actions",
            "Copy, retry, rate and more under a reply: always there on the latest, on hover or focus elsewhere.",
            [
                example("Latest reply", stack(12.0).child(latest)),
                example("Earlier reply (hover it)", stack(12.0).child(earlier)),
            ],
        )
    })
    .into_element()
}

/// The bars, then a copy.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("actions")?;
    crate::gallery::click_named(s, "message-action-copy")?;
    s.frame("copied")?;
    Ok(())
}
