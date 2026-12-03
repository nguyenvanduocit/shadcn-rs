//! Open in chat: hand a prompt to another assistant; the menu shows the prompt first.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::conversation::{OpenInChatProps, open_in_chat};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Open in chat",
            "Hand a question, a page or an answer to another assistant. The prompt shows first, so nothing leaves \
             unseen.",
            [example(
                "A docs page",
                stack(12.0).height(360.0).child(open_in_chat(OpenInChatProps::new(
                    "Explain how the coast bus timetable changes in March.".to_owned(),
                ))),
            )],
        )
    })
    .into_element()
}

/// The trigger, then the open menu.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("trigger")?;
    crate::gallery::click_named(s, "open-in-chat")?;
    s.wait(std::time::Duration::from_millis(250));
    s.frame("menu")?;
    Ok(())
}
