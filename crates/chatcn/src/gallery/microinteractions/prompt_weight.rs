//! Gallery for prompt weight.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{PromptWeightProps, prompt_weight, weighted_prompt};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::collections::BTreeMap;
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("prompt-weight")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Prompt weight",
            "",
            [example(
                "Prompt weight",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let weights = gui::Signal::new(BTreeMap::from([(1, 1.2), (4, 1.4), (8, 0.7)]));
                        let prompt = "a lighthouse on a misty cliff, oil painting at dawn";
                        column()
                            .child(prompt_weight(move || {
                                PromptWeightProps::default()
                                    .prompt(prompt.into())
                                    .weights(Some(weights.get()))
                                    .on_weights_change(move |next| weights.set(next))
                            }))
                            .child(gui::text_bound(move || weighted_prompt(prompt, &weights.get())))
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

    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.press(gui::NamedKey::ArrowUp, gui::Modifiers::default());
    s.frame("keyboard")?;
    Ok(())
}
fn column() -> gui::Div {
    use gui::prelude::*;
    gui::div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
}
