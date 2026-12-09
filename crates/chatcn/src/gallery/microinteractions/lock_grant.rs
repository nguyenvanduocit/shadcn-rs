//! Gallery for lock grant.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{LockGrantProps, lock_grant};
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
                .tool_call("lock-grant")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Lock grant",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(12.0)
                                .child(lock_grant(LockGrantProps::default().label("Read your calendar".into())))
                        },
                    ),
                ),
                example(
                    "Enabled permission",
                    lock_grant(
                        LockGrantProps::default()
                            .label("Use the task list".into())
                            .detail("For this session".into())
                            .default_granted(true),
                    ),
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
    crate::gallery::click_named(s, "lock-grant")?;
    s.wait(Duration::from_millis(850));
    s.frame("settled")?;
    Ok(())
}
