//! Tree chat gallery states and path navigation.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use super::{answer, branch_nodes, failing, stream_of};
use crate::chat_layouts::{TreeMapPosition, tree_chat};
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
            "Tree chat",
            "Open a path in the map to read its conversation.",
            [
                example(
                    "Branching conversation",
                    div().height(500.0).child(
                        tree_chat()
                            .nodes(move || branch_nodes(run))
                            .status(move || run.status())
                            .on_stop(move || run.stop())
                            .on_send(move |_| run.start()),
                    ),
                ),
                example(
                    "Empty with the map above",
                    div()
                        .height(250.0)
                        .child(tree_chat().map_position(TreeMapPosition::Top)),
                ),
                example(
                    "Read only",
                    div()
                        .height(360.0)
                        .child(tree_chat().composer(false).nodes(move || branch_nodes(failed))),
                ),
                example("Loading", div().height(165.0).child(tree_chat().loading(true))),
            ],
        )
    })
    .into_element()
}

/// Capture the transcript and open a node from the map.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "tree-chat-node")?;
    s.frame("branch")?;
    Ok(())
}
