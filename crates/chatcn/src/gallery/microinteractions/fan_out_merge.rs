//! Gallery for fan out merge.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{FanOutLane, FanOutMergeProps, fan_out_merge};

use crate::microinteractions::RunCheckStatus;
use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("fan-out-merge")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Fan out merge",
            "",
            [example(
                "Fan out merge",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let active = gui::Signal::new(false);
                        column()
                            .child(button(
                                "fan-out-merge-demo",
                                || "Complete final lane".into(),
                                move || active.update(|value| *value = !*value),
                            ))
                            .child(fan_out_merge(move || {
                                FanOutMergeProps::default()
                                    .title("Search three sources".into())
                                    .lanes(vec![
                                        FanOutLane::new("docs", "Docs", RunCheckStatus::Done),
                                        FanOutLane::new(
                                            "issues",
                                            "Issues",
                                            if active.get() {
                                                RunCheckStatus::Done
                                            } else {
                                                RunCheckStatus::Running
                                            },
                                        ),
                                        FanOutLane::new("code", "Code", RunCheckStatus::Done),
                                    ])
                                    .result("Found the cause in auth/refresh.ts".into())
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
    crate::gallery::click_named(s, "fan-out-merge-demo")?;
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
