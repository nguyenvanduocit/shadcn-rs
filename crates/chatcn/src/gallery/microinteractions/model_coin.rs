//! Gallery for model coin.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{ModelCoinModel, ModelCoinProps, ModelCoinTone, model_coin};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Build the live example and alternate states.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("model-coin")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Model coin",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let next = gui::Signal::new(false);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(12.0)
                                .child(model_coin(move || {
                                    ModelCoinProps::default()
                                        .model(if next.get() {
                                            ModelCoinModel::new("reasoner", "Reasoner 4")
                                                .tone(Some(ModelCoinTone::Purple))
                                                .mark(Some(gui::Icon::Brain))
                                        } else {
                                            ModelCoinModel::new("swift", "Swift 3")
                                        })
                                        .trailing(Some(gui::Icon::ChevronDown))
                                        .on_open(move || next.set(!next.get_untracked()))
                                }))
                        },
                    ),
                ),
                example(
                    "Amber model",
                    model_coin(
                        ModelCoinProps::default()
                            .model(ModelCoinModel::new("ember", "Ember").tone(Some(ModelCoinTone::Amber))),
                    ),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Record the initial and settled interaction.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "model-coin")?;
    s.wait(Duration::from_millis(140));
    s.frame("in motion")?;
    s.wait(Duration::from_millis(710));
    s.frame("settled")?;
    Ok(())
}
