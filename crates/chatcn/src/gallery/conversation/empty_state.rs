//! Empty state: the greeting of a new chat, with a few suggestions and the composer.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use shadcn::textarea;

use super::stack;
use crate::conversation::{EmptyStateAlign, EmptyStateProps, Suggestion, empty_state};
use crate::gallery::{example, page_frame};

fn ideas() -> Vec<Suggestion> {
    vec![
        Suggestion::new("Plan a day trip along the coast"),
        Suggestion::new("Compare two train passes"),
        Suggestion::new("Write a packing list for a week"),
        Suggestion::new("Explain a bus timetable"),
        Suggestion::new("Find a quiet beach"),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Empty state",
            "A new chat: one heading, a line under it, at most four suggestions and the composer.",
            [
                example(
                    "Centred",
                    stack(12.0).height(420.0).child(empty_state(
                        EmptyStateProps::default().suggestions(ideas()),
                        textarea().placeholder("Ask anything"),
                    )),
                ),
                example(
                    "Top aligned",
                    stack(12.0).child(empty_state(
                        EmptyStateProps::default()
                            .align(EmptyStateAlign::Top)
                            .suggestions(ideas()),
                        textarea().placeholder("Ask anything"),
                    )),
                ),
            ],
        )
    })
    .into_element()
}

/// Both alignments.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(std::time::Duration::from_millis(400));
    s.frame("greeting")?;
    Ok(())
}
