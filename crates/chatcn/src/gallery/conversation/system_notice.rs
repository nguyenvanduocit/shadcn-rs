//! System notice: a quiet centred line between turns for what changed around the conversation.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Icon, Scenario, ScenarioError};

use super::stack;
use crate::conversation::{SystemNoticeProps, system_notice};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let notices = stack(16.0)
            .width(620.0)
            .child(system_notice(SystemNoticeProps::new(
                "Model switched to Claude Opus 5.5".to_owned(),
            )))
            .child(system_notice(
                SystemNoticeProps::new("Odile joined the conversation".to_owned())
                    .icon(Some(Icon::Sparkles))
                    .time("14:02".to_owned()),
            ))
            .child(system_notice(
                SystemNoticeProps::new("You are offline. Messages send when you reconnect.".to_owned())
                    .action("Retry now".to_owned(), || {}),
            ));
        page_frame(
            "System notice",
            "What changed around the conversation, in one quiet line between turns.",
            [example("Notices", notices)],
        )
    })
    .into_element()
}

/// The notices.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("notices")?;
    Ok(())
}
