//! Canvas chat gallery states and fit interaction.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use super::{answer, branch_nodes, failing, stream_of};
use crate::chat_layouts::canvas_chat;
use crate::gallery::{click_named, example, page_frame};

/// Render the gallery examples.
pub fn render() -> Element {
    once::component(|| {
        let run = stream_of(
            answer(
                "Could we batch taxes first?",
                "Group lookups by jurisdiction and send one request for each group.",
            ),
            true,
        );
        let failed = stream_of(
            failing(
                "Does the provider already batch?",
                "The request timed out before the provider replied.",
            ),
            true,
        );
        page_frame(
            "Canvas chat",
            "Arrange questions and answers on a canvas and continue from any branch.",
            [
                example(
                    "Branching conversation",
                    div().height(520.0).child(
                        canvas_chat()
                            .nodes(move || branch_nodes(run))
                            .status(move || run.status())
                            .on_stop(move || run.stop())
                            .on_send(move |_| run.start()),
                    ),
                ),
                example("Empty", div().height(260.0).child(canvas_chat())),
                example(
                    "Read only",
                    div()
                        .height(400.0)
                        .child(canvas_chat().composer(false).nodes(move || branch_nodes(failed))),
                ),
            ],
        )
    })
    .into_element()
}

/// Capture the starting canvas and the view after fitting.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "canvas-chat-fit")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("fit")?;
    Ok(())
}
