//! Mobile shell gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{MobileShellProps, mobile_shell};
use gui::{Element, IntoElement, Scenario, ScenarioError, text};

/// Render the mobile shell example.
pub fn render() -> Element {
    page_frame(
        "Mobile shell",
        "Open conversation history over the current screen.",
        [example(
            "Mobile shell",
            mobile_shell(
                MobileShellProps::default()
                    .sidebar(Some(text("Recent chats").into_element()))
                    .children(Some(text("Conversation").into_element())),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "mobile-shell-toggle")?;
    s.frame("interaction")?;
    Ok(())
}
