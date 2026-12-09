//! Gallery for summarize squeeze.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{SummarizeSqueezeMode, SummarizeSqueezeProps, summarize_squeeze};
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
                .tool_call("summarize-squeeze")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Summarize squeeze",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let mode = gui::Signal::new(SummarizeSqueezeMode::Full);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(10.0)
                            .child(summarize_squeeze(move || {
                                SummarizeSqueezeProps::default()
                                    .mode(mode.get())
                                    .paragraphs(vec![
                                        "The review is scheduled for Thursday at ten.".into(),
                                        "Please add feedback before the call.".into(),
                                    ])
                                    .summary(vec![
                                        "Review Thursday at 10".into(),
                                        "Feedback due before the call".into(),
                                    ])
                            }))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("summarize-squeeze-demo-0")
                                    .child("Summarize")
                                    .on_click(move |_| (move || mode.set(SummarizeSqueezeMode::Summary))()),
                            )
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("summarize-squeeze-demo-1")
                                    .child("Full text")
                                    .on_click(move |_| (move || mode.set(SummarizeSqueezeMode::Full))()),
                            )
                    },
                ),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "summarize-squeeze-demo-0")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
