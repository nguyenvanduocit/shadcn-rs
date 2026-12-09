//! Gallery for swipe reply.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{SwipeReplyProps, swipe_reply};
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
                .tool_call("swipe-reply")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Swipe reply",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let replied = gui::Signal::new(false);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(12.0)
                            .child(swipe_reply(
                                SwipeReplyProps::default()
                                    .label("We can meet at the station".into())
                                    .on_reply(move || replied.set(true)),
                            ))
                            .child(gui::text_bound(move || {
                                if replied.get() {
                                    "Replying to this message".into()
                                } else {
                                    String::new()
                                }
                            }))
                    },
                ),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Record the start and final state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());

    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
