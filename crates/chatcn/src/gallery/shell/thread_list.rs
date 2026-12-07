//! Thread list gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{ThreadListProps, ThreadStatus, thread_list};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the thread list example.
pub fn render() -> Element {
    page_frame(
        "Thread list",
        "A conversation row with its activity and actions.",
        [example(
            "Thread list",
            thread_list(
                ThreadListProps::default()
                    .title("Shipping notes".to_owned())
                    .status(ThreadStatus::Streaming)
                    .on_rename(|_| {}),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "thread-list-menu")?;
    s.frame("interaction")?;
    Ok(())
}
