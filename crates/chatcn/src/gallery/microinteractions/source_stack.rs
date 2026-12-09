//! Gallery for source stack.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{SourceStackItem, SourceStackProps, source_stack};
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
                .tool_call("source-stack")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Source stack",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let located = gui::Signal::new(2_u64);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(10.0)
                            .child(source_stack(move || {
                                SourceStackProps::default()
                                    .sources(
                                        (0..located.get())
                                            .map(|n| {
                                                SourceStackItem::new(
                                                    format!("source-{n}"),
                                                    format!("Reference {}", n + 1),
                                                    "Research desk",
                                                )
                                            })
                                            .collect(),
                                    )
                                    .searching(true)
                            }))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("source-stack-demo-0")
                                    .child("Add source")
                                    .on_click(move |_| {
                                        (move || located.update(|n| *n = n.saturating_add(1).min(20)))()
                                    }),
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
    crate::gallery::click_named(s, "source-stack-demo-0")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
