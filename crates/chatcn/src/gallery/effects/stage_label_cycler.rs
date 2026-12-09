//! Stage label cycler examples.

use crate::effects::*;
use gui::component::once;
use std::time::Duration;

fn pipeline() -> Element {
    once::component(|| {
        let stream = crate::stream::ChatcnStream::play(
            crate::stream::script()
                .assistant()
                .text("Reading. ")
                .wait(Duration::from_millis(420))
                .text("Drafting. ")
                .wait(Duration::from_millis(420))
                .text("Checking.")
                .build(),
        );
        stage_label_cycler(move || {
            let streamed = stream.with_messages(|messages| messages.last().map(|msg| msg.text()).unwrap_or_default());
            let current = if streamed.contains("Checking") {
                2
            } else if streamed.contains("Drafting") {
                1
            } else {
                0
            };
            StageLabelCyclerProps::default()
                .stages(vec!["Reading".into(), "Drafting".into(), "Checking".into()])
                .current(current)
                .steps(StageSteps::Both)
        })
    })
    .into_element()
}
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Stage label cycler",
        "Roll through real pipeline stages and announce their outcomes.",
        [
            example("Scripted stages", pipeline()),
            example(
                "Alternate state",
                stage_label_cycler(
                    StageLabelCyclerProps::default()
                        .stages(vec!["Preparing".into(), "Exporting".into()])
                        .current(1)
                        .status(StageCyclerStatus::Error),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    s.wait(Duration::from_millis(540));
    s.frame("drafting")?;
    s.wait(Duration::from_millis(700));
    s.frame("settled").map(|_| ())
}
