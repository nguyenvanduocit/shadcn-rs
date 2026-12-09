//! Gallery for reconnect strip.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{ReconnectStripProps, ReconnectStripStatus, reconnect_strip};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Build the live example and alternate states.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("reconnect-strip")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Reconnect strip",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let status = gui::Signal::new(ReconnectStripStatus::Offline);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(12.0)
                                .child(reconnect_strip(move || {
                                    ReconnectStripProps::default()
                                        .status(status.get())
                                        .retry_in(5)
                                        .on_retry_now(move || status.set(ReconnectStripStatus::Connecting))
                                        .on_settled(move || status.set(ReconnectStripStatus::Online))
                                }))
                                .child(
                                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                        .named("reconnect-strip-demo-action")
                                        .child("Restore connection")
                                        .on_click(move |_| (move || status.set(ReconnectStripStatus::Restored))()),
                                )
                        },
                    ),
                ),
                example(
                    "Connecting",
                    reconnect_strip(ReconnectStripProps::default().status(ReconnectStripStatus::Connecting)),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Record the initial and settled interaction.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "reconnect-strip-retry")?;
    s.wait(Duration::from_millis(850));
    s.frame("settled")?;
    Ok(())
}
