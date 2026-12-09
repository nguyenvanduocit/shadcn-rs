//! Gallery for context pour.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{ContextPourProps, context_pour};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Show the response in its native states.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("context-pour")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Context pour",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let used = gui::Signal::new(2800_u64);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(10.0)
                                .child(context_pour(move || {
                                    ContextPourProps::default().used(used.get()).limit(8000)
                                }))
                                .child(
                                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                        .named("context-pour-demo-0")
                                        .child("Add reference")
                                        .on_click(move |_| (move || used.update(|n| *n = n.saturating_add(1600)))()),
                                )
                        },
                    ),
                ),
                example(
                    "At capacity",
                    context_pour(ContextPourProps::default().used(9100).limit(8000)),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "context-pour-demo-0")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
