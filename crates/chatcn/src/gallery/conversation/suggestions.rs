//! Suggestions: follow-ups or starters as chips, rows or cards; picking one hands over its prompt.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Icon, Scenario, ScenarioError};

use super::stack;
use crate::conversation::{Suggestion, SuggestionsVariant, suggestions};
use crate::gallery::{example, page_frame};

fn follow_ups() -> Vec<Suggestion> {
    vec![
        Suggestion::new("What about Sundays?"),
        Suggestion::new("How long is the walk to the harbour?"),
        Suggestion::new("Is there a later bus?"),
    ]
}

fn starters() -> Vec<Suggestion> {
    vec![
        Suggestion::new("Plan a day trip")
            .description(Some("Buses, boats and a lunch stop".to_owned()))
            .icon(Some(Icon::Map)),
        Suggestion::new("Compare passes")
            .description(Some("Which pass pays off for a week".to_owned()))
            .icon(Some(Icon::Sparkles)),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Suggestions",
            "Follow-ups under a reply or starters in an empty chat. Picking one hands over its prompt.",
            [
                example(
                    "Chips",
                    stack(12.0).child(suggestions(follow_ups()).label("Follow-ups")),
                ),
                example(
                    "Rows",
                    stack(12.0)
                        .width(520.0)
                        .child(suggestions(follow_ups()).variant(SuggestionsVariant::Rows)),
                ),
                example(
                    "Cards",
                    stack(12.0)
                        .width(620.0)
                        .child(suggestions(starters()).variant(SuggestionsVariant::Cards)),
                ),
            ],
        )
    })
    .into_element()
}

/// The variants once they have risen in.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(std::time::Duration::from_millis(500));
    s.frame("variants")?;
    Ok(())
}
