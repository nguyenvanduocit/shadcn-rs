//! Gallery for retry spin.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{RetrySpinProps, RetrySpinStatus, retry_spin};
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
                .tool_call("retry-spin")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Retry spin",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let status = gui::Signal::new(RetrySpinStatus::Error);
                            let attempts = gui::Signal::new(1_u32);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(12.0)
                                .child(retry_spin(move || {
                                    RetrySpinProps::default()
                                        .status(status.get())
                                        .attempt(attempts.get())
                                        .message("The server did not respond.".into())
                                        .on_retry(move || {
                                            status.set(RetrySpinStatus::Retrying);
                                            attempts.update(|n| *n = n.saturating_add(1));
                                        })
                                }))
                                .child(
                                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                        .named("retry-spin-demo-action")
                                        .child("Recover")
                                        .on_click(move |_| (move || status.set(RetrySpinStatus::Ok))()),
                                )
                        },
                    ),
                ),
                example(
                    "Attempt in progress",
                    retry_spin(RetrySpinProps::default().status(RetrySpinStatus::Retrying).attempt(2)),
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
    crate::gallery::click_named(s, "retry-spin-retry")?;
    s.wait(Duration::from_millis(850));
    s.frame("settled")?;
    Ok(())
}
