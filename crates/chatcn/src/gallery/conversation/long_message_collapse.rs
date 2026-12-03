//! Long message collapse (Pro): long messages fold at a paragraph break with one faded line of the next.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use super::stack;
use crate::Role;
use crate::conversation::{LongMessageProps, MessageProps, MessageState, long_message_content, message};
use crate::gallery::{example, page_frame};

const NOTES: &str = "Notes from the walk through with Odile on Thursday.\n\nThe east stair has a crack above the second \
landing. It has been painted over twice and comes back every winter, so it is probably moving and needs a proper \
survey rather than filler.\n\nThe lift motor room is clean but the ventilation grille is blocked by stored chairs. \
Ask the caretaker to clear it this week.\n\nThe roof hatch latch is broken. Someone has tied it shut with wire, which \
is a fire exit problem, and it needs a new latch before the inspection.\n\nWater pressure on the top floor drops in \
the morning. The pump timer may be wrong after the power cut in March.\n\nTwo residents asked about bike storage in \
the basement. There is room by the meters if the old boiler is taken out.";

const ONE: &str = "The export failed again at 09:41 and I pulled the last lines of the job log. The worker restarts \
three times and then the queue gives up. I think it is the retry policy we changed on Monday, because the first \
attempt is fine and the second one times out at exactly 30 seconds every time, which is the new default and much \
shorter than the old one that ran for two minutes before giving up, and nobody adjusted the export step to match.";

fn user(props: LongMessageProps) -> gui::Div {
    stack(0.0)
        .width(420.0)
        .child(message(MessageProps::new(Role::User)).content(long_message_content(props)))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let streaming = Signal::labeled("long message streaming", true);
        let _done = gui::clock::after(std::time::Duration::from_millis(600), move || streaming.set(false));
        let states = stack(32.0)
            .child(user(LongMessageProps::new(
                "Can you check the load limit on the north parapet?".to_owned(),
            )))
            .child(user(LongMessageProps::new(NOTES.to_owned())))
            .child(user(LongMessageProps::new(ONE.to_owned()).max_height(96.0)))
            .child(
                stack(0.0)
                    .width(420.0)
                    .child(
                        message(MessageProps::new(Role::Assistant)).content(long_message_content(
                            LongMessageProps::new(NOTES.to_owned()).streaming(move || streaming.get()),
                        )),
                    ),
            )
            .child(stack(0.0).width(420.0).child(
                message(MessageProps::new(Role::User).state(MessageState::Error).on_retry(|| {})).content(
                    long_message_content(LongMessageProps::new(NOTES.to_owned()).max_height(72.0)),
                ),
            ))
            .child(user(LongMessageProps::new(ONE.to_owned()).collapsible(false)));
        page_frame(
            "Long message collapse",
            "Long messages fold at a paragraph break with one faded line of the next, and say how much is hidden.",
            [example("States", states)],
        )
    })
    .into_element()
}

/// Folded, then the first opened.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(std::time::Duration::from_millis(700));
    s.frame("states")?;
    crate::gallery::click_named(s, "long-message-toggle")?;
    s.frame("opened")?;
    Ok(())
}
