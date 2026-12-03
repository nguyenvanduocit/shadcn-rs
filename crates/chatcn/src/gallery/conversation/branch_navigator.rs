//! Branch navigator: previous, `2 / 3`, next between the versions of a reply, with a spinner while one generates.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use super::stack;
use crate::conversation::branch_navigator;
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let pending = Signal::labeled("branch demo pending", true);
        page_frame(
            "Branch navigator",
            "Moves between the versions of an edited message or a regenerated reply; nothing below two versions.",
            [
                example("Three versions", stack(12.0).child(branch_navigator(3_usize))),
                example(
                    "Generating a new one",
                    stack(12.0).child(branch_navigator(2_usize).pending(move || pending.get())),
                ),
            ],
        )
    })
    .into_element()
}

/// The newest, then one back.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("newest")?;
    crate::gallery::click_named(s, "branch-navigator-previous")?;
    s.frame("one back")?;
    Ok(())
}
