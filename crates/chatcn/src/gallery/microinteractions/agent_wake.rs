//! Gallery for agent wake.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{AgentWakeProps, agent_wake};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("agent-wake")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Agent wake",
            "",
            [example(
                "Agent wake",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let active = gui::Signal::new(false);
                        column()
                            .child(button(
                                "agent-wake-demo",
                                || "Wake the agent".into(),
                                move || active.update(|value| *value = !*value),
                            ))
                            .child(agent_wake(move || {
                                AgentWakeProps::default()
                                    .name("Morning digest".into())
                                    .schedule("Weekdays at 7:00".into())
                                    .next_run("Mon 7:00".into())
                                    .awake(active.get())
                                    .activity("Reading your inbox".into())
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
    crate::gallery::click_named(s, "agent-wake-demo")?;
    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;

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
