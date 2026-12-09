//! Gallery for thinking handoff.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{ThinkingHandoffProps, thinking_handoff};

use crate::microinteractions::MicrointeractionContent;
use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("thinking-handoff")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Thinking handoff",
            "",
            [example(
                "Thinking handoff",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let active = gui::Signal::new(false);
                        let answer =
                            MicrointeractionContent::new(gui::text("The session read now waits for the cookie write."));
                        column()
                            .child(button(
                                "thinking-handoff-demo",
                                || "Start the answer".into(),
                                move || active.update(|value| *value = !*value),
                            ))
                            .child(thinking_handoff(move || {
                                ThinkingHandoffProps::default()
                                    .thinking(!active.get())
                                    .thoughts(vec![
                                        "Checking where the session awaits the cookie write".into(),
                                        "The race only shows on cold starts".into(),
                                        "Move the read after the write".into(),
                                    ])
                                    .children(Some(answer.clone()))
                            }))
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the interaction at rest and after it has settled.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "thinking-handoff-demo")?;
    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;
    crate::gallery::click_named(s, "thinking-handoff-steps")?;
    s.frame("reasoning")?;
    Ok(())
}
fn column() -> gui::Div {
    use gui::prelude::*;
    gui::div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
}

fn button(name: &'static str, label: impl Fn() -> String + 'static, action: impl Fn() + 'static) -> gui::Div {
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .child(gui::text_bound(label))
        .on_click(move |_| action())
        .into_div()
}
