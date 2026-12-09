//! Gallery for model divider.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{ModelDividerProps, model_divider};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("model-divider")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Model divider",
            "",
            [
                example(
                    "Model divider",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            column()
                                .child(gui::text("Draft the release notes from these commits."))
                                .child(model_divider(
                                    ModelDividerProps::default()
                                        .from("Opus 5.5".into())
                                        .to("Haiku 5.5".into())
                                        .note("context kept".into()),
                                ))
                                .child(gui::text(
                                    "Grouped the changes into features, fixes and breaking changes.",
                                ))
                        },
                    ),
                ),
                example(
                    "History",
                    model_divider(
                        ModelDividerProps::default()
                            .from("Haiku 5.5".into())
                            .to("Opus 5.5".into())
                            .animate(false),
                    ),
                ),
            ],
        )
    })
    .into_element()
}
/// Capture the interaction at rest and after it has settled.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;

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
