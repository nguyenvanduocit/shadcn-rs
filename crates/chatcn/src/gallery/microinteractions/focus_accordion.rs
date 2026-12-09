//! Gallery for focus accordion.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{FocusAccordionItem, FocusAccordionProps, focus_accordion};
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
                .tool_call("focus-accordion")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Focus accordion",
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
                                .align_items(Align::Start)
                                .gap(12.0)
                                .child(focus_accordion(FocusAccordionProps::default().items(vec![
                                    FocusAccordionItem::new(
                                        "a",
                                        "How do retries work?",
                                        vec!["Retry only after the operation fails.".into()],
                                    ),
                                ])))
                        },
                    ),
                ),
                example(
                    "Open by default",
                    focus_accordion(
                        FocusAccordionProps::default()
                            .items(vec![FocusAccordionItem::new(
                                "limits",
                                "Can I set a limit?",
                                vec![
                                    "Use a per-run limit.".into(),
                                    "You can review it before starting.".into(),
                                ],
                            )])
                            .default_value(Some("limits".into())),
                    ),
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
    crate::gallery::click_named(s, "focus-accordion-question")?;
    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
