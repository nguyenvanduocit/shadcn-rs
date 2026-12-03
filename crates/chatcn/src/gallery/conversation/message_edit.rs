//! Message edit: a sent message edited in place, saying what the edit replaces.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::conversation::{MessageEditProps, message_edit};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Message edit",
            "Edit a sent message where it stands. Enter saves, Escape cancels, and it says which replies it replaces.",
            [example(
                "Editing",
                stack(12.0).width(560.0).child(message_edit(
                    MessageEditProps::default()
                        .default_value("Book two seats on the 08:15 coast bus.".to_owned())
                        .replies(3_usize),
                )),
            )],
        )
    })
    .into_element()
}

/// The open editor.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("editing")?;
    Ok(())
}
