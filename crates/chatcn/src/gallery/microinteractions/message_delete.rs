//! Gallery for message delete.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{MessageDeleteProps, message_delete};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Samples from a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("message-delete")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Message delete",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let deleted = gui::Signal::new(false);
                            let gone = gui::Signal::new(false);
                            let body = MicrointeractionContent::new(gui::text(
                                "This message remains available during the undo window.",
                            ));
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(12.0)
                                .child(message_delete(move || {
                                    MessageDeleteProps::default()
                                        .deleted(deleted.get())
                                        .content(Some(body.clone()))
                                        .on_undo(move || deleted.set(false))
                                        .on_gone(move || gone.set(true))
                                }))
                                .child(
                                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                        .named("message-delete-demo-action")
                                        .child("Delete message")
                                        .on_click(move |_| {
                                            (move || {
                                                if !gone.get_untracked() {
                                                    deleted.set(true);
                                                }
                                            })()
                                        }),
                                )
                        },
                    ),
                ),
                example(
                    "During the undo window",
                    message_delete(MessageDeleteProps::default().deleted(true).on_undo(|| {})),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Record the start and final state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "message-delete-demo-action")?;
    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
