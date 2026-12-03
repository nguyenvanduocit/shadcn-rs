//! Message: the user in a bubble at the end, the assistant flat at the start, and the states a turn can be in.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::Role;
use crate::conversation::{MessageAvatar, MessageMeta, MessageProps, MessageState, message};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let turns = stack(24.0)
            .child(message(MessageProps::new(Role::User)).text("Is the coast bus still running in March?".to_owned()))
            .child(
                message(MessageProps::new(Role::Assistant))
                    .avatar(MessageAvatar::Mark)
                    .text(
                        "Yes. The ferry stops for the winter, so the 08:15 coast bus is the way to make the 11:00 boat \
                         tour."
                            .to_owned(),
                    )
                    .meta(
                        MessageMeta::default()
                            .time(Some("09:41".to_owned()))
                            .model(Some("Claude Sonnet 5.5".to_owned())),
                    ),
            )
            .child(message(MessageProps::new(Role::User).grouped(true)).text("And on Sundays?".to_owned()));
        let states = stack(24.0)
            .child(
                message(MessageProps::new(Role::Assistant).state(MessageState::Streaming))
                    .text("The Sunday timetable starts".to_owned()),
            )
            .child(
                message(MessageProps::new(Role::User).state(MessageState::Error).on_retry(|| {}))
                    .text("Book two seats on the 08:15.".to_owned()),
            )
            .child(
                message(
                    MessageProps::new(Role::Assistant)
                        .state(MessageState::Stopped)
                        .on_continue(|| {}),
                )
                .text("The fare is".to_owned()),
            )
            .child(
                message(MessageProps::new(Role::User).state(MessageState::Queued))
                    .text("Also check the return.".to_owned()),
            )
            .child(
                message(MessageProps::new(Role::User).state(MessageState::Edited))
                    .text("Book three seats on the 08:15.".to_owned()),
            );
        page_frame(
            "Message",
            "One turn: who said it, what was said, and whether it is still arriving, failed, stopped or waiting.",
            [example("A thread", turns), example("States", states)],
        )
    })
    .into_element()
}

/// The thread and the states, still.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("messages")?;
    Ok(())
}
