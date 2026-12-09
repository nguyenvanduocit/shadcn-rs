//! Gallery for result flip grid.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{ResultFlipCase, ResultFlipGridProps, ResultFlipStatus, result_flip_grid};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("result-flip-grid")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Result flip grid",
            "",
            [example(
                "Result flip grid",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let active = gui::Signal::new(false);
                        column()
                            .child(button(
                                "result-flip-grid-demo",
                                || "Finish suite".into(),
                                move || active.update(|value| *value = !*value),
                            ))
                            .child(result_flip_grid(move || {
                                ResultFlipGridProps::default()
                                    .label("Support intents".into())
                                    .columns(6)
                                    .cases(
                                        (1..=24)
                                            .map(|i| {
                                                ResultFlipCase::new(
                                                    i.to_string(),
                                                    format!("Support case {i}"),
                                                    if !active.get() {
                                                        ResultFlipStatus::Pending
                                                    } else if i % 5 == 0 {
                                                        ResultFlipStatus::Fail
                                                    } else {
                                                        ResultFlipStatus::Pass
                                                    },
                                                )
                                            })
                                            .collect(),
                                    )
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
    crate::gallery::click_named(s, "result-flip-grid-demo")?;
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
