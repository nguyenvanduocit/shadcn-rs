//! Scroll to bottom: a pill over the thread once the reader is away from the latest turn, counting what landed.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use super::conversation::{thread, turn};
use super::stack;
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let messages = Signal::labeled("scroll demo", (0..16).map(turn).collect::<Vec<_>>());
        page_frame(
            "Scroll to bottom",
            "Shows once the reader is away from the latest turn, says how many messages landed below, and takes them \
             back.",
            [example(
                "Opened at the top",
                stack(12.0).child(thread(messages, false, 360.0)),
            )],
        )
    })
    .into_element()
}

/// The pill, then back at the latest.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(std::time::Duration::from_millis(300));
    s.frame("away from the latest")?;
    crate::gallery::click_named(s, "scroll-to-bottom")?;
    s.wait(std::time::Duration::from_millis(600));
    s.frame("back at the latest")?;
    Ok(())
}
